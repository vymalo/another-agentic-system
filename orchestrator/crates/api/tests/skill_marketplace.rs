//! The skills catalogue procedures over real HTTP against the in-memory stack, through the routes the
//! procedures forward to: off by default, the list and its filter and pages, an item found and not found,
//! and that any signed-in person reads and nobody else.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig, Policy, RoleGrant, SkillMarketplace};
use orch_core::{CloudAgentSkill, UserId};
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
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

fn skill(name: &str, description: &str) -> CloudAgentSkill {
    CloudAgentSkill {
        name: name.to_owned(),
        description: description.to_owned(),
        text: format!("# {name}\n\nDo the work.\n"),
        files: BTreeMap::from([("references/guide.md".to_owned(), "More.".to_owned())]),
    }
}

fn catalogue() -> SkillMarketplace {
    SkillMarketplace::new([
        (
            "sql-review".to_owned(),
            skill("sql-review", "Review a SQL migration for locks"),
        ),
        (
            "pdf-notes".to_owned(),
            skill("pdf-notes", "Summarise a PDF into notes"),
        ),
        (
            "release-checklist".to_owned(),
            skill("release-checklist", "Walk a release"),
        ),
    ])
    .unwrap()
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
                skill_marketplace: on.then(catalogue),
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
    async fn get(&self, token: Option<&str>, path: &str) -> Resp {
        let mut request = self.client.get(format!("{}{path}", self.base));
        if let Some(token) = token {
            request = request.bearer_auth(token);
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
}

fn ids(resp: &Resp) -> Vec<String> {
    resp.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_no_catalogue_both_procedures_are_skill_marketplace_off() {
    let api = start(false).await;
    for path in ["/api/skill-marketplace", "/api/skill-marketplace/pdf-notes"] {
        let resp = api.get(Some("ana"), path).await;
        assert_eq!(resp.status, 404, "{path}");
        assert_eq!(resp.body["code"], "skill_marketplace_off", "{path}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_list_gives_id_name_description_and_size_in_the_order_of_the_ids() {
    let api = start(true).await;
    let resp = api.get(Some("ana"), "/api/skill-marketplace").await;
    assert_eq!(resp.status, 200, "{:?}", resp.body);
    assert!(resp.no_store());
    assert_eq!(ids(&resp), ["pdf-notes", "release-checklist", "sql-review"]);
    assert_eq!(resp.body["total"], 3);
    assert!(resp.body["nextOffset"].is_null());
    let first = &resp.body["items"][0];
    assert_eq!(first["name"], "pdf-notes");
    assert_eq!(first["description"], "Summarise a PDF into notes");
    let size =
        "Summarise a PDF into notes".len() + "# pdf-notes\n\nDo the work.\n".len() + "More.".len();
    assert_eq!(first["size"], size);
    // the list never carries a body
    assert!(first.get("text").is_none() && first.get("files").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_query_filters_by_id_name_or_description_without_regard_to_case() {
    let api = start(true).await;
    let by_description = api
        .get(Some("ana"), "/api/skill-marketplace?query=PDF")
        .await;
    assert_eq!(ids(&by_description), ["pdf-notes"]);
    let by_name = api
        .get(Some("ana"), "/api/skill-marketplace?query=release")
        .await;
    assert_eq!(ids(&by_name), ["release-checklist"]);
    let none = api
        .get(Some("ana"), "/api/skill-marketplace?query=zzz")
        .await;
    assert_eq!(none.status, 200);
    assert_eq!(ids(&none), Vec::<String>::new());
    assert_eq!(none.body["total"], 0);
    // a blank query is no filter
    let blank = api.get(Some("ana"), "/api/skill-marketplace?query=").await;
    assert_eq!(blank.body["total"], 3);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_list_is_paged_by_limit_and_offset_as_the_memory_list_is() {
    let api = start(true).await;
    let one = api.get(Some("ana"), "/api/skill-marketplace?limit=1").await;
    assert_eq!(ids(&one), ["pdf-notes"]);
    assert_eq!(one.body["total"], 3);
    assert_eq!(one.body["nextOffset"], 1);
    let next = api
        .get(Some("ana"), "/api/skill-marketplace?limit=2&offset=1")
        .await;
    assert_eq!(ids(&next), ["release-checklist", "sql-review"]);
    assert!(next.body["nextOffset"].is_null());
    // the total is of the filter, not of the page
    let filtered = api
        .get(Some("ana"), "/api/skill-marketplace?query=e&limit=1")
        .await;
    assert_eq!(filtered.body["total"], 3);
    let bad = api.get(Some("ana"), "/api/skill-marketplace?limit=x").await;
    assert_eq!(bad.status, 400);
    let bad = api.get(Some("ana"), "/api/skill-marketplace?other=1").await;
    assert_eq!(bad.status, 400);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_item_is_the_skill_a_kombi_holds_and_an_unknown_id_is_not_found() {
    let api = start(true).await;
    let resp = api
        .get(Some("ben"), "/api/skill-marketplace/sql-review")
        .await;
    assert_eq!(resp.status, 200, "{:?}", resp.body);
    assert!(resp.no_store());
    assert_eq!(
        resp.body,
        json!({
            "name": "sql-review",
            "description": "Review a SQL migration for locks",
            "text": "# sql-review\n\nDo the work.\n",
            "files": {"references/guide.md": "More."},
        })
    );
    let missing = api.get(Some("ben"), "/api/skill-marketplace/nope").await;
    assert_eq!(missing.status, 404);
    assert_eq!(missing.body["code"], "skill_marketplace_item_not_found");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn any_signed_in_person_reads_and_nobody_else_does() {
    let api = start(true).await;
    for token in ["ana", "ben"] {
        assert_eq!(
            api.get(Some(token), "/api/skill-marketplace").await.status,
            200
        );
        assert_eq!(
            api.get(Some(token), "/api/skill-marketplace/pdf-notes")
                .await
                .status,
            200
        );
    }
    for path in ["/api/skill-marketplace", "/api/skill-marketplace/pdf-notes"] {
        assert_eq!(
            api.get(None, path).await.status,
            401,
            "{path} with no token"
        );
        assert_eq!(
            api.get(Some("stranger"), path).await.status,
            401,
            "{path} with a token nobody holds"
        );
    }
}
