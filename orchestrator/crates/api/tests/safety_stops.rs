//! The records of the runs a safety check stopped, over real HTTP (`listSafetyStops`): who may read them, what a record
//! says, and that nothing is cached.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, AgentEntry, App, AppConfig, Permission, Policy, RoleGrant};
use orch_core::{AgentId, SafetyCheck, ThreadId, UserId};
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{AgentEndpoint, FixedRegistry, NoModel, PortSet, Principal, Role, SystemClock};
use orch_ports::{SafetyStop, ThreadStore as _};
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

/// `olga` is an operator (`admin`), `sam` holds `person.block` only, `ana` is a plain user.
async fn start() -> Api {
    let auth = MemoryAuth::new();
    auth.allow("olga", principal("olga@example.com", &["operator"]));
    auth.allow("ana", principal("ana@example.com", &["user"]));
    auth.allow("sam", principal("sam@example.com", &["support"]));
    let policy = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("operator"),
                RoleGrant {
                    permissions: [Permission::Admin, Permission::ThreadRead]
                        .into_iter()
                        .collect(),
                    ..RoleGrant::none()
                },
            ),
            (
                Role::new("support"),
                RoleGrant {
                    permissions: [Permission::PersonBlock].into_iter().collect(),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let store = MemoryStore::new();
    let directory = AgentDirectory::new(vec![AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new("plain"),
            "https://plain.example.com/.well-known/agent-card.json",
            None,
        ),
        name: "Plain".to_owned(),
    }]);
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
    let router = orch_api::router_with_surfaces(Arc::clone(&app), ApiConfig::default(), Vec::new());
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

fn stop(n: u128, at: &str) -> SafetyStop {
    SafetyStop {
        id: uuid::Uuid::from_u128(n),
        owner: UserId::new("ana@example.com"),
        thread_id: ThreadId(uuid::Uuid::from_u128(7)),
        agent: AgentId::new("plain"),
        check: SafetyCheck::CpuGuard,
        stopped_at: at.parse().unwrap(),
        delete_after: "2027-06-01T00:00:00Z".parse().unwrap(),
    }
}

const PATH: &str = "/api/admin/safety-stops";

#[tokio::test]
async fn an_operator_reads_who_which_thread_and_when_newest_first() {
    let api = start().await;
    let none = api.call("olga", "GET", PATH, None).await;
    assert_eq!((none.status, none.body), (200, json!({"stops": []})));
    for (n, at) in [(1, "2026-12-24T10:00:00Z"), (2, "2026-12-24T11:00:00Z")] {
        assert!(api.store.record_safety_stop(&stop(n, at)).await.unwrap());
    }
    let resp = api.call("olga", "GET", PATH, None).await;
    assert_eq!(resp.status, 200);
    assert!(resp.no_store);
    let stops = resp.body["stops"].as_array().unwrap();
    assert_eq!(stops.len(), 2);
    assert_eq!(
        stops[0],
        json!({
            "id": uuid::Uuid::from_u128(2).to_string(),
            "person": "ana@example.com",
            "threadId": uuid::Uuid::from_u128(7).to_string(),
            "agent": "plain",
            "check": "cpu_guard",
            "stoppedAt": "2026-12-24T11:00:00Z",
        })
    );
}

#[tokio::test]
async fn who_may_block_a_person_reads_them_without_admin() {
    let api = start().await;
    let kept = stop(1, "2026-12-24T10:00:00Z");
    assert!(api.store.record_safety_stop(&kept).await.unwrap());
    let resp = api.call("sam", "GET", PATH, None).await;
    assert_eq!(resp.status, 200, "{}", resp.text);
    assert_eq!(resp.body["stops"][0]["check"], "cpu_guard");
}

#[tokio::test]
async fn a_person_who_is_no_operator_reads_none() {
    let api = start().await;
    let kept = stop(1, "2026-12-24T10:00:00Z");
    assert!(api.store.record_safety_stop(&kept).await.unwrap());
    let resp = api.call("ana", "GET", PATH, None).await;
    assert_eq!(resp.status, 403);
    assert!(!resp.text.contains("cpu_guard"), "{}", resp.text);
}

#[tokio::test]
async fn the_metric_lists_the_check_at_zero_and_names_nobody() {
    let api = start().await;
    let resp = api.call("olga", "GET", "/metrics", None).await;
    assert!(
        resp.text
            .contains("orch_safety_stops_total{check=\"cpu_guard\"} 0\n"),
        "{}",
        resp.text
    );
}
