//! The cloud-agent procedures over real HTTP against the in-memory stack (ADR 0131), through the routes
//! the procedures forward to: off by default, what each answer says and its code, that a person reaches
//! their own agents alone, and that no answer is cached.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, App, AppConfig, CloudAgentService, CloudAgentSettings, Policy, RoleGrant,
};
use orch_core::{CloudAgentKind, CloudAgentOffer, Tier, TierLimits, UserId};
use orch_ports::memory::{
    FixedTier, MemoryAuth, MemoryCloudAgentStore, MemoryCloudAgents, MemoryStore, MemoryWakeup,
    ScriptedAgent, SeqIds,
};
use orch_ports::{FixedRegistry, NoModel, PortSet, Principal, Role, SystemClock};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

type Stack = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    NoModel,
    FixedRegistry,
    MemoryAuth,
>;

fn principal(user: &str) -> Principal {
    Principal {
        roles: [Role::new("user")].into_iter().collect(),
        ..Principal::of(UserId::new(user))
    }
}

struct Resp {
    status: u16,
    headers: reqwest::header::HeaderMap,
    body: Value,
}

impl Resp {
    fn no_store(&self) -> bool {
        self.headers
            .get("cache-control")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("no-store"))
    }

    fn message(&self) -> String {
        self.body["detail"].as_str().unwrap_or_default().to_owned()
    }
}

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    server: JoinHandle<()>,
    platform: MemoryCloudAgents,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn offer() -> CloudAgentOffer {
    CloudAgentOffer {
        kinds: BTreeSet::from([CloudAgentKind::Folder]),
        models: BTreeSet::from(["m1".to_owned()]),
        tool_servers: BTreeSet::from(["websearch".to_owned()]),
        skills: orch_core::SkillLimits::default(),
    }
}

async fn start(on: bool, limit: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("ana", principal("ana-sub"));
    auth.allow("ben", principal("ben-sub"));
    let policy = Policy::new(
        BTreeMap::from([(Role::new("user"), RoleGrant::user())]),
        Some(Role::new("user")),
    )
    .unwrap();
    let platform = MemoryCloudAgents::new();
    let cloud_agents = on.then(|| {
        let limits = limit.then(|| {
            TierLimits::new(BTreeMap::from([(Tier::parse("none").unwrap(), 1)]), 1).unwrap()
        });
        let mut settings = CloudAgentSettings::new(offer(), limits);
        settings
            .model_labels
            .insert("m1".to_owned(), "Model one".to_owned());
        settings
            .tool_server_names
            .insert("websearch".to_owned(), "Web search".to_owned());
        CloudAgentService::new(
            MemoryCloudAgentStore::new(),
            platform.clone(),
            FixedTier(None),
            settings,
        )
    });
    let directory = AgentDirectory::new(vec![]);
    let app: Arc<App<Stack>> = Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: MemoryStore::new(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: NoModel,
                auth,
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig {
                policy,
                cloud_agents,
                ..AppConfig::default()
            },
        )
        .expect("a valid gate"),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = orch_api::router_with_surfaces(app, ApiConfig::default(), Vec::new());
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Api {
        base,
        client: orch_rpc::testing::Client::new(),
        server,
        platform,
    }
}

impl Api {
    async fn call(&self, token: &str, method: &str, path: &str, body: Option<Value>) -> Resp {
        let mut request = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(token);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let resp = request.send().await.unwrap();
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let bytes = resp.bytes().await.unwrap();
        Resp {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    async fn create(&self, token: &str, form: Value) -> Resp {
        self.call(token, "POST", "/api/cloud-agents", Some(form))
            .await
    }
}

fn form(title: &str) -> Value {
    json!({
        "kind": "folder",
        "title": title,
        "description": "One line",
        "instructions": "You help.\n",
        "model": "m1",
        "toolServers": ["websearch"],
        "skills": [],
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_no_section_every_procedure_is_cloud_agents_off() {
    let api = start(false, false).await;
    for (method, path, body) in [
        ("GET", "/api/cloud-agents", None),
        ("GET", "/api/cloud-agents/offer", None),
        ("POST", "/api/cloud-agents", Some(form("x"))),
        (
            "PUT",
            "/api/cloud-agents/k-000000000000000000000000-aaaaaa",
            Some(form("x")),
        ),
        (
            "DELETE",
            "/api/cloud-agents/k-000000000000000000000000-aaaaaa",
            None,
        ),
    ] {
        let resp = api.call("ana", method, path, body).await;
        assert_eq!(resp.status, 404, "{method} {path}");
        assert_eq!(resp.body["code"], "cloud_agents_off", "{method} {path}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_person_makes_lists_edits_and_deletes_their_own_agent() {
    let api = start(true, false).await;
    let made = api.create("ana", form("One")).await;
    assert_eq!(made.status, 200, "{:?}", made.body);
    assert!(made.no_store());
    assert_eq!(made.body["state"], "starting");
    assert_eq!(made.body["kind"], "folder");
    assert_eq!(made.body["title"], "One");
    assert_eq!(made.body["toolServers"], json!(["websearch"]));
    let id = made.body["id"].as_str().unwrap().to_owned();
    assert_eq!(id.len(), 33);

    assert_eq!(made.body["instructions"], "You help.\n");
    assert_eq!(made.body["model"], "m1");
    let list = api.call("ana", "GET", "/api/cloud-agents", None).await;
    assert_eq!(list.status, 200);
    assert!(list.no_store());
    assert_eq!(list.body[0]["instructions"], "You help.\n");
    assert_eq!(list.body[0]["model"], "m1");
    assert_eq!(list.body.as_array().unwrap().len(), 1);
    assert_eq!(list.body[0]["id"], id.as_str());
    // nobody else's
    let other = api.call("ben", "GET", "/api/cloud-agents", None).await;
    assert_eq!(other.body, json!([]));

    let mut changed = form("Renamed");
    changed["toolServers"] = json!([]);
    let updated = api
        .call(
            "ana",
            "PUT",
            &format!("/api/cloud-agents/{id}"),
            Some(changed),
        )
        .await;
    assert_eq!(updated.status, 200, "{:?}", updated.body);
    assert_eq!(updated.body["id"], id.as_str());
    assert_eq!(updated.body["title"], "Renamed");
    let list = api.call("ana", "GET", "/api/cloud-agents", None).await;
    assert_eq!(list.body[0]["instructions"], "You help.\n");

    let gone = api
        .call("ana", "DELETE", &format!("/api/cloud-agents/{id}"), None)
        .await;
    assert_eq!(gone.status, 200, "{:?}", gone.body);
    let list = api.call("ana", "GET", "/api/cloud-agents", None).await;
    assert_eq!(list.body, json!([]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_says_its_role_and_a_body_without_it_gets_the_default_and_the_removed_github_call_is_ignored()
 {
    let api = start(true, false).await;
    // a body of a client that predates the field
    let plain = api.create("ana", form("Plain")).await;
    assert_eq!(plain.status, 200, "{:?}", plain.body);
    assert_eq!(plain.body["role"], "agent");
    assert!(plain.body.get("githubCall").is_none(), "{:?}", plain.body);

    // a client of release 0.52.0 still sends the setting that was removed: it is ignored, never answered
    let mut body = form("Helper");
    body["role"] = json!("assistant");
    body["githubCall"] = json!("chat");
    let made = api.create("ana", body).await;
    assert_eq!(made.status, 200, "{:?}", made.body);
    assert_eq!(made.body["role"], "assistant");
    assert!(made.body.get("githubCall").is_none(), "{:?}", made.body);
    let id = made.body["id"].as_str().unwrap().to_owned();

    // an edit that names no role keeps it, and one that names it changes it
    let kept = api
        .call(
            "ana",
            "PUT",
            &format!("/api/cloud-agents/{id}"),
            Some(form("Renamed")),
        )
        .await;
    assert_eq!(kept.status, 200, "{:?}", kept.body);
    assert_eq!(kept.body["role"], "assistant");
    let mut edit = form("Renamed");
    edit["role"] = json!("agent");
    let changed = api
        .call("ana", "PUT", &format!("/api/cloud-agents/{id}"), Some(edit))
        .await;
    assert_eq!(changed.body["role"], "agent");
    assert!(changed.body.get("githubCall").is_none());
    let list = api.call("ana", "GET", "/api/cloud-agents", None).await;
    let entries = list.body.as_array().unwrap();
    assert!(entries.iter().all(|a| a.get("githubCall").is_none()));
    let roles: Vec<_> = entries
        .iter()
        .map(|a| a["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, ["agent", "agent"]);

    // a word that is not one is a body that is not the form
    let mut bad = form("Bad");
    bad["role"] = json!("coach");
    let refused = api.create("ana", bad).await;
    assert_eq!(refused.status, 400, "{:?}", refused.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_persons_id_is_not_found_on_update_and_delete() {
    let api = start(true, false).await;
    let id = api.create("ana", form("One")).await.body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    for (method, body) in [("PUT", Some(form("Taken"))), ("DELETE", None)] {
        let resp = api
            .call("ben", method, &format!("/api/cloud-agents/{id}"), body)
            .await;
        assert_eq!(resp.status, 404, "{method}");
        assert_eq!(resp.body["code"], "cloud_agent_not_found");
    }
    let list = api.call("ana", "GET", "/api/cloud-agents", None).await;
    assert_eq!(list.body[0]["title"], "One");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_invalid_form_is_422_with_its_field_and_rule() {
    let api = start(true, false).await;
    let mut bad = form("");
    bad["model"] = json!("nope");
    let resp = api.create("ana", bad).await;
    assert_eq!(resp.status, 422);
    assert_eq!(resp.body["code"], "cloud_agent_invalid");
    assert_eq!(resp.body["field"], "title");
    assert_eq!(resp.body["rule"], "empty");
    // a form that is not the form is a 400, in fixed words
    let resp = api
        .call("ana", "POST", "/api/cloud-agents", Some(json!({"nope": 1})))
        .await;
    assert_eq!(resp.status, 400);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn instructions_that_open_a_frontmatter_block_are_422_frontmatter() {
    let api = start(true, false).await;
    let mut bad = form("One");
    bad["instructions"] = json!("---\ntools: [x]\n---\nhi");
    let resp = api.create("ana", bad).await;
    assert_eq!(resp.status, 422);
    assert_eq!(resp.body["code"], "cloud_agent_invalid");
    assert_eq!(resp.body["field"], "instructions");
    assert_eq!(resp.body["rule"], "frontmatter");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_limit_is_409_with_the_number_and_what_is_in_use() {
    let api = start(true, true).await;
    assert_eq!(api.create("ana", form("One")).await.status, 200);
    let resp = api.create("ana", form("Two")).await;
    assert_eq!(resp.status, 409, "{:?}", resp.body);
    assert_eq!(resp.body["code"], "cloud_agent_limit");
    assert_eq!(resp.body["limit"], 1);
    assert_eq!(resp.body["inUse"], 1);
    // the limit sent to the platform was the one of the unknown tier
    assert_eq!(api.platform.limits_sent(), vec![Some(1), Some(1)]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_offer_is_a_read_of_the_configuration() {
    let api = start(true, false).await;
    api.platform.set_unavailable(true);
    let resp = api
        .call("ana", "GET", "/api/cloud-agents/offer", None)
        .await;
    assert_eq!(resp.status, 200, "{:?}", resp.body);
    assert!(resp.no_store());
    assert_eq!(resp.body["kinds"], json!(["folder"]));
    assert_eq!(
        resp.body["models"],
        json!([{"id": "m1", "label": "Model one"}])
    );
    assert_eq!(
        resp.body["toolServers"],
        json!([{"id": "websearch", "name": "Web search"}])
    );
    // the limits of a form's skills
    assert_eq!(
        resp.body["skills"],
        json!({"maxSkills": 1000, "maxSkillBytes": 262_144, "maxTotalBytes": 8_388_608})
    );
}

fn skill(name: &str, text: &str) -> Value {
    json!({"name": name, "description": format!("Use for {name}."), "text": text})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_form_with_skills_is_kept_and_only_its_owner_reads_their_text() {
    let api = start(true, false).await;
    let mut f = form("One");
    // two skills of 200 KiB each: a body well over the old 256 KiB bound
    let mut big = skill("big", &"x".repeat(200 * 1024));
    big["files"] = json!({"references/a.md": "Reference.\n"});
    f["skills"] = json!([big, skill("small", &"y".repeat(200 * 1024))]);
    let made = api.create("ana", f.clone()).await;
    assert_eq!(made.status, 200, "{:?}", made.body.to_string().len());
    assert_eq!(made.body["skills"][0]["name"], "big");
    assert_eq!(
        made.body["skills"][0]["files"]["references/a.md"],
        "Reference.\n"
    );
    let id = made.body["id"].as_str().unwrap().to_owned();
    let list = api.call("ana", "GET", "/api/cloud-agents", None).await;
    assert_eq!(list.body[0]["skills"][1]["text"], "y".repeat(200 * 1024));
    // another person reads none of it
    let other = api.call("ben", "GET", "/api/cloud-agents", None).await;
    assert_eq!(other.body, json!([]));
    // an update replaces the skills; a form that names none removes them
    f["skills"] = json!([skill("only", "Just this.")]);
    let updated = api
        .call(
            "ana",
            "PUT",
            &format!("/api/cloud-agents/{id}"),
            Some(f.clone()),
        )
        .await;
    assert_eq!(updated.status, 200, "{:?}", updated.body);
    assert_eq!(updated.body["skills"].as_array().unwrap().len(), 1);
    let none = api
        .call(
            "ana",
            "PUT",
            &format!("/api/cloud-agents/{id}"),
            Some(form("One")),
        )
        .await;
    assert_eq!(none.body["skills"], json!([]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bad_skill_is_422_with_its_field_and_rule() {
    let api = start(true, false).await;
    for (skills, field, rule) in [
        (
            json!([skill("a", "---\nallowed-tools: Bash\n---\nhi")]),
            "skills[0].text",
            "frontmatter",
        ),
        (
            json!([skill("a", "x"), skill("a", "y")]),
            "skills[1].name",
            "duplicate",
        ),
        (json!([skill("A_b", "x")]), "skills[0].name", "format"),
        (
            json!([skill("a", &"x".repeat(262_145))]),
            "skills[0]",
            "too_long",
        ),
    ] {
        let mut f = form("One");
        f["skills"] = skills;
        let resp = api.create("ana", f).await;
        assert_eq!(resp.status, 422, "{field}");
        assert_eq!(resp.body["code"], "cloud_agent_invalid");
        assert_eq!(resp.body["field"], field);
        assert_eq!(resp.body["rule"], rule);
    }
    // a key of a skill that the form does not have (`tools`, `model`) is not read: the schema's type
    // drops it, so the agent keeps its form's tools and model and the skill carries neither
    let mut f = form("One");
    let mut s = skill("a", "x");
    s["tools"] = json!(["Bash"]);
    s["model"] = json!("m1");
    s["allowed-tools"] = json!("Bash");
    f["skills"] = json!([s]);
    let made = api.create("ana", f).await;
    assert_eq!(made.status, 200, "{:?}", made.body);
    let kept = made.body["skills"][0].as_object().unwrap();
    assert_eq!(
        kept.keys()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>(),
        ["description", "name", "text"].into()
    );
    assert_eq!(made.body["toolServers"], json!(["websearch"]));
    assert_eq!(made.body["model"], "m1");
    let many: Vec<Value> = (0..1001).map(|i| skill(&format!("s{i}"), "t")).collect();
    let mut f = form("One");
    f["skills"] = json!(many);
    let resp = api.create("ana", f).await;
    assert_eq!(
        (resp.status, resp.body["field"].clone()),
        (422, json!("skills"))
    );
    assert_eq!(resp.body["rule"], "too_many");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_platform_that_is_down_is_503() {
    let api = start(true, false).await;
    api.platform.set_unavailable(true);
    let resp = api.create("ana", form("One")).await;
    assert_eq!(resp.status, 503);
}
