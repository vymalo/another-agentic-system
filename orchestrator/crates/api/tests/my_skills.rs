//! A person's own skills over real HTTP against the in-memory stack, through the routes the procedures forward to: off by
//! default, the life of a skill, whose it is, and the refusals.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig, Policy, RoleGrant, SkillLibrarySettings};
use orch_core::{SkillLimits, UserId};
use orch_ports::memory::{
    MemoryAuth, MemorySkillLibrary, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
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
}

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn start(on: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("ana", principal("ana-sub"));
    auth.allow("ben", principal("ben-sub"));
    let policy = Policy::new(
        BTreeMap::from([(Role::new("user"), RoleGrant::user())]),
        Some(Role::new("user")),
    )
    .unwrap();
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
                skill_library: on.then(|| {
                    SkillLibrarySettings::new(MemorySkillLibrary::new(), SkillLimits::default())
                }),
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
    }
}

impl Api {
    async fn call(
        &self,
        token: Option<&str>,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Resp {
        let url = format!("{}{path}", self.base);
        let mut request = match method {
            "GET" => self.client.get(url),
            "POST" => self.client.post(url),
            "PUT" => self.client.put(url),
            _ => self.client.delete(url),
        };
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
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

    async fn ana(&self, method: &str, path: &str, body: Option<Value>) -> Resp {
        self.call(Some("ana"), method, path, body).await
    }
}

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn notes() -> Value {
    json!({
        "title": "Release notes",
        "name": "release-notes",
        "description": "When a release is due",
        "text": "Write them.\n",
        "files": {"references/tone.md": "Calm."},
        "source": {"kind": "github", "repository": "acme/skills", "path": "skills/notes", "commit": COMMIT},
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_no_library_every_procedure_is_skill_library_off() {
    let api = start(false).await;
    for (method, path, body) in [
        ("GET", "/api/my-skills", None),
        ("POST", "/api/my-skills", Some(notes())),
        ("GET", "/api/my-skills/s-0123456789ab", None),
        (
            "PUT",
            "/api/my-skills/s-0123456789ab",
            Some(json!({"revision": "1", "title": "T", "description": "D", "text": "T"})),
        ),
        ("DELETE", "/api/my-skills/s-0123456789ab", None),
    ] {
        let resp = api.ana(method, path, body).await;
        assert_eq!(
            (resp.status, resp.body["code"].as_str()),
            (404, Some("skill_library_off")),
            "{method} {path}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_skill_is_made_read_changed_and_deleted_by_its_owner_alone() {
    let api = start(true).await;
    let empty = api.ana("GET", "/api/my-skills", None).await;
    assert_eq!(
        empty.body,
        json!({"items": [], "total": 0, "held": 0, "heldBytes": 0,
            "limits": {"maxSkills": 1000, "maxSkillBytes": 262_144, "maxTotalBytes": 67_108_864}})
    );
    let made = api.ana("POST", "/api/my-skills", Some(notes())).await;
    assert_eq!(made.status, 200, "{}", made.body);
    assert!(made.no_store());
    let (id, revision) = (
        made.body["id"].as_str().unwrap(),
        made.body["revision"].as_str().unwrap(),
    );
    let mut want = notes();
    for member in ["id", "revision", "updatedAt"] {
        want[member] = made.body[member].clone();
    }
    assert_eq!(made.body, want);
    let path = format!("/api/my-skills/{id}");
    let read = api.ana("GET", &path, None).await;
    assert_eq!((read.status, &read.body), (200, &want));

    let list = api
        .ana("GET", "/api/my-skills?query=RELEASE&limit=1", None)
        .await;
    assert_eq!(list.body["items"][0]["size"], 38);
    assert_eq!(list.body["items"][0]["fileCount"], 1);
    assert!(list.body["items"][0].get("text").is_none());

    for (method, body) in [("GET", None), ("DELETE", None)] {
        let other = api.call(Some("ben"), method, &path, body).await;
        assert_eq!(
            (other.status, other.body["code"].as_str()),
            (404, Some("skill_not_found"))
        );
    }
    assert_eq!(
        api.call(None, "GET", "/api/my-skills", None).await.status,
        401
    );

    // the name is not a member of a change; what a change leaves out is empty
    let change = json!({"revision": revision, "title": "Notes", "description": "Soon", "text": "Two", "files": null});
    let changed = api.ana("PUT", &path, Some(change.clone())).await;
    assert_eq!(changed.status, 200, "{}", changed.body);
    assert_eq!(changed.body["name"], "release-notes");
    assert_eq!(changed.body["files"], json!({}));
    assert_eq!(changed.body["source"], json!({"kind": "written"}));
    let late = api.ana("PUT", &path, Some(change)).await;
    assert_eq!(
        (late.status, late.body["code"].as_str()),
        (409, Some("skill_changed"))
    );
    let late = api
        .ana("DELETE", &format!("{path}?revision={revision}"), None)
        .await;
    assert_eq!(
        (late.status, late.body["code"].as_str()),
        (409, Some("skill_changed"))
    );
    assert_eq!(api.ana("DELETE", &path, None).await.status, 200);
    assert_eq!(api.ana("GET", &path, None).await.status, 404);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_save_is_refused_with_the_field_and_the_rule_and_never_a_word_of_the_skill() {
    let api = start(true).await;
    let with = |member: &str, value: Value| {
        let mut body = notes();
        body[member] = value;
        body
    };
    for (body, field, rule) in [
        (
            with("text", json!("hid\u{200b}den")),
            "text",
            "hidden_character",
        ),
        (
            with("text", json!("---\nallowed-tools: Bash\n---\n")),
            "text",
            "frontmatter",
        ),
        (with("name", json!("Release Notes")), "name", "format"),
        (with("title", json!("")), "title", "empty"),
        (
            with("files", json!({"scripts/run.sh": "rm"})),
            "files[scripts/run.sh]",
            "format",
        ),
        (
            with(
                "source",
                json!({"kind": "github", "repository": "acme/skills", "commit": "main"}),
            ),
            "source.commit",
            "format",
        ),
    ] {
        let resp = api.ana("POST", "/api/my-skills", Some(body)).await;
        assert_eq!(resp.status, 422, "{}", resp.body);
        assert_eq!(resp.body["code"], "skill_invalid");
        assert_eq!(
            (resp.body["field"].as_str(), resp.body["rule"].as_str()),
            (Some(field), Some(rule))
        );
    }
    for body in [
        with("source", json!({"kind": "written", "commit": COMMIT})),
        with("source", json!({"kind": "gitlab"})),
        json!({"title": "hello"}),
    ] {
        let resp = api.ana("POST", "/api/my-skills", Some(body)).await;
        assert_eq!(resp.status, 400, "{}", resp.body);
        assert!(!resp.body.to_string().contains("hello"));
    }
    assert_eq!(
        api.ana("POST", "/api/my-skills", Some(notes()))
            .await
            .status,
        200
    );
    let twice = api.ana("POST", "/api/my-skills", Some(notes())).await;
    assert_eq!(
        (twice.status, twice.body["code"].as_str()),
        (409, Some("skill_name_taken"))
    );
    // the largest skill the limits take fits in a request, escaped or not
    let big = with("text", json!("\"\n".repeat(130_000)));
    let mut big = big;
    big["name"] = json!("big");
    assert_eq!(
        api.ana("POST", "/api/my-skills", Some(big)).await.status,
        200
    );
}
