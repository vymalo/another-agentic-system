//! The main thread of a Kombi over the client API (`openMainThread`; the app's ADR 0025) over real HTTP against the
//! in-memory stack: the first call makes the person's own thread flagged `main` (201), a second answers it (200),
//! each person and each agent has one, the thread read and the list carry the flag, and an agent the person may not
//! invoke, or may not see, is refused before anything is written.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, AgentEntry, App, AppConfig, Permission, Policy, RoleGrant};
use orch_core::{AgentId, UserId};
use orch_ports::AgentEndpoint;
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

fn principal(email: &str, roles: &[&str]) -> Principal {
    Principal {
        subject: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new(email))
    }
}

struct Resp {
    status: u16,
    no_store: bool,
    body: Value,
    text: String,
}

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    store: MemoryStore,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `ana` and `bob` read threads; `eve` holds no permission to read one.
async fn start() -> Api {
    let auth = MemoryAuth::new();
    auth.allow("ana", principal("ana@example.com", &["user"]));
    auth.allow("bob", principal("bob@example.com", &["user"]));
    auth.allow("eve", principal("eve@example.com", &["nobody"]));
    let policy = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("nobody"),
                RoleGrant {
                    permissions: [Permission::AgentRead].into_iter().collect(),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let store = MemoryStore::new();
    let agent = |id: &str| AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new(id),
            &format!("https://{id}.example.com/.well-known/agent-card.json"),
            None,
        ),
        name: id.to_owned(),
    };
    let directory = AgentDirectory::new(vec![agent("coder"), agent("writer")]);
    let app: Arc<App<Stack>> = Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: store.clone(),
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
        store,
        server,
    }
}

impl Api {
    async fn call(&self, token: &str, method: &str, path: &str, body: Option<&Value>) -> Resp {
        let mut req = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(token);
        if let Some(body) = body {
            req = req.json(body);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        let no_store = resp
            .headers()
            .get("cache-control")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("no-store"));
        let bytes = resp.bytes().await.unwrap();
        Resp {
            status,
            no_store,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }
}

impl Api {
    async fn open(&self, token: &str, agent: &str) -> Resp {
        self.call(
            token,
            "POST",
            &format!("/api/agents/{agent}/main-thread"),
            None,
        )
        .await
    }
}

#[tokio::test]
async fn the_first_open_makes_the_main_thread_and_the_second_answers_it() {
    let api = start().await;
    let first = api.open("ana", "coder").await;
    // the procedure transport answers a success 200; the handler itself says 201 for the thread it made
    assert!(matches!(first.status, 200 | 201), "{}", first.text);
    assert_eq!(first.body["main"], json!(true));
    assert_eq!(first.body["owner"], json!("ana@example.com"));
    assert_eq!(first.body["target"]["agentId"], json!("coder"));
    assert_eq!(first.body["state"], json!("done"));
    assert_eq!(first.body["lastSeq"], json!(0));
    assert!(first.body.get("nestedUnder").is_none());
    let second = api.open("ana", "coder").await;
    assert!(matches!(second.status, 200 | 201), "{}", second.text);
    assert_eq!(second.body["id"], first.body["id"]);
    // the thread read and the list carry the flag
    let id = first.body["id"].as_str().unwrap();
    let read = api
        .call("ana", "GET", &format!("/api/threads/{id}"), None)
        .await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(read.body["main"], json!(true));
    let list = api.call("ana", "GET", "/api/threads", None).await;
    let mains = list
        .body
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["main"] == json!(true))
        .count();
    assert_eq!(mains, 1, "{}", list.text);
}

#[tokio::test]
async fn each_person_and_each_agent_has_their_own() {
    let api = start().await;
    let ana = api.open("ana", "coder").await;
    let bob = api.open("bob", "coder").await;
    let writer = api.open("ana", "writer").await;
    assert!(
        [ana.status, bob.status, writer.status]
            .iter()
            .all(|s| matches!(s, 200 | 201))
    );
    let ids = [&ana, &bob, &writer].map(|r| r.body["id"].as_str().unwrap().to_owned());
    assert_eq!(
        ids.iter().collect::<std::collections::BTreeSet<_>>().len(),
        3
    );
    assert_eq!(bob.body["owner"], json!("bob@example.com"));
    // another person's main thread is a 404 to the rest
    let read = api
        .call("bob", "GET", &format!("/api/threads/{}", ids[0]), None)
        .await;
    assert_eq!(read.status, 404, "{}", read.text);
}

#[tokio::test]
async fn an_agent_that_is_not_there_or_not_allowed_makes_nothing() {
    let api = start().await;
    let missing = api.open("ana", "nobody-home").await;
    assert_eq!(missing.status, 400, "{}", missing.text);
    let forbidden = api.open("eve", "coder").await;
    assert!(
        matches!(forbidden.status, 403 | 404),
        "{} {}",
        forbidden.status,
        forbidden.text
    );
    let list = api.call("ana", "GET", "/api/threads", None).await;
    assert_eq!(list.body.as_array().unwrap().len(), 0, "{}", list.text);
}
