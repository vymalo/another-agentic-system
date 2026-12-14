//! The limit profiles (issue #282) over real HTTP against the in-memory stack, through the procedures that serve
//! them (`assignProfile`, `unassignProfile`, `listProfileAssignments`). What is tested here is who may call, the
//! record, the problems and their codes, that a rule reaches a person over HTTP and a store that is down fails
//! closed, and that nothing is cached.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, AgentEntry, App, AppConfig, LimitsSettings, NewThread, Permission, Policy,
    RoleGrant,
};
use orch_core::{AgentId, AgentTarget, ThreadId, UserId};
use orch_ports::ProfileAssignments as _;
use orch_ports::memory::{
    MemoryAuth, MemoryProfileAssignments, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    AgentEndpoint, Applies, FixedRegistry, LimitResource, LimitRule, LimitTable, LimitWindow,
    NoModel, OnExceed, PortSet, Principal, Role, SystemClock,
};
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
    profiles: MemoryProfileAssignments,
    app: Arc<App<Stack>>,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `olga` and `omar` are operators (`admin`); `ana`, `ben` and `bob` are plain users.
async fn start(on: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("olga", principal("olga@example.com", &["operator"]));
    auth.allow("omar", principal("omar@example.com", &["operator"]));
    auth.allow("ana", principal("ana@example.com", &["user"]));
    auth.allow("ben", principal("ben@example.com", &["user"]));
    auth.allow("bob", principal("bob@example.com", &["user"]));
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
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let store = MemoryStore::new();
    let profiles = MemoryProfileAssignments::new();
    let table = LimitTable::new(
        vec![LimitRule {
            resource: LimitResource::Messages,
            window: Some(LimitWindow::Minute),
            max: 1,
            applies_to: Applies::Default,
            on_exceed: OnExceed::Refuse,
            wait: None,
        }],
        BTreeMap::from([(
            "big".to_owned(),
            vec![LimitRule {
                resource: LimitResource::Messages,
                window: Some(LimitWindow::Minute),
                max: 3,
                applies_to: Applies::Default,
                on_exceed: OnExceed::Refuse,
                wait: None,
            }],
        )]),
        BTreeMap::new(),
    )
    .unwrap();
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
                limits: on.then(|| LimitsSettings::new(table, profiles.clone())),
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
        profiles,
        app,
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

fn assign(person: &str, profile: &str) -> Value {
    json!({"person": person, "profile": profile})
}

impl Api {
    /// A thread of `ana`, started now: her one message of the minute.
    async fn ana_starts(&self) -> Result<ThreadId, orch_app::AppError> {
        self.app
            .create_thread(
                &principal("ana@example.com", &["user"]),
                NewThread {
                    title: None,
                    target: AgentTarget {
                        agent_id: AgentId::new("plain"),
                        release: None,
                    },
                    text: "hello".into(),
                },
            )
            .await
            .map(|t| t.id)
    }
}

#[tokio::test]
async fn a_deployment_with_no_limits_says_so() {
    let api = start(false).await;
    for (method, path, body) in [
        ("GET", "/api/admin/limit-profiles", None),
        (
            "POST",
            "/api/admin/limit-profiles/assign",
            Some(assign("ana@example.com", "big")),
        ),
        (
            "POST",
            "/api/admin/limit-profiles/unassign",
            Some(json!({"person": "ana@example.com"})),
        ),
    ] {
        let resp = api.call("olga", method, path, body.as_ref()).await;
        assert_eq!(resp.status, 404, "{method} {path}");
        assert_eq!(resp.body["code"], "limits_disabled", "{method} {path}");
    }
}

#[tokio::test]
async fn a_profile_is_assigned_listed_changes_what_a_person_may_do_and_is_taken_away() {
    let api = start(true).await;
    // the default rule is one message a minute
    assert!(api.ana_starts().await.is_ok());
    assert!(matches!(
        api.ana_starts().await,
        Err(orch_app::AppError::LimitReached { .. })
    ));
    let made = api
        .call(
            "olga",
            "POST",
            "/api/admin/limit-profiles/assign",
            Some(&assign(" Ana@Example.com ", "big")),
        )
        .await;
    assert!(matches!(made.status, 200 | 204), "{}", made.text);
    assert!(made.no_store);
    let listed = api
        .call("omar", "GET", "/api/admin/limit-profiles", None)
        .await;
    assert_eq!(listed.status, 200);
    assert!(listed.no_store);
    assert_eq!(listed.body["profiles"], json!(["big"]));
    let all = listed.body["assignments"].as_array().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["person"], "ana@example.com");
    assert_eq!(all[0]["profile"], "big");
    assert_eq!(all[0]["assignedBy"], "olga@example.com");
    assert!(all[0]["assignedAt"].is_string());
    // three a minute now: ana has made one, two more pass and the next is refused
    assert!(api.ana_starts().await.is_ok());
    assert!(api.ana_starts().await.is_ok());
    assert!(matches!(
        api.ana_starts().await,
        Err(orch_app::AppError::LimitReached { .. })
    ));
    let gone = api
        .call(
            "olga",
            "POST",
            "/api/admin/limit-profiles/unassign",
            Some(&json!({"person": "ana@example.com"})),
        )
        .await;
    assert!(matches!(gone.status, 200 | 204), "{}", gone.text);
    let again = api
        .call(
            "olga",
            "POST",
            "/api/admin/limit-profiles/unassign",
            Some(&json!({"person": "ana@example.com"})),
        )
        .await;
    assert_eq!(again.status, 404);
}

#[tokio::test]
async fn only_an_operator_assigns_and_a_bad_body_is_a_fixed_sentence() {
    let api = start(true).await;
    for (method, path, body) in [
        ("GET", "/api/admin/limit-profiles", None),
        (
            "POST",
            "/api/admin/limit-profiles/assign",
            Some(assign("ben@example.com", "big")),
        ),
        (
            "POST",
            "/api/admin/limit-profiles/unassign",
            Some(json!({"person": "ben@example.com"})),
        ),
    ] {
        let resp = api.call("ana", method, path, body.as_ref()).await;
        assert_eq!(resp.status, 403, "{method} {path}: {}", resp.text);
    }
    for bad in [
        json!({"person": "ben@example.com"}),
        json!({"profile": "big"}),
        json!({"person": 1, "profile": "big"}),
        assign("ben@example.com", "not-defined"),
        assign("", "big"),
    ] {
        let resp = api
            .call(
                "olga",
                "POST",
                "/api/admin/limit-profiles/assign",
                Some(&bad),
            )
            .await;
        assert_eq!(resp.status, 400, "{bad}: {}", resp.text);
        assert!(!resp.text.contains("not-defined") || bad["profile"] == "not-defined");
    }
    assert!(api.profiles.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_store_that_is_down_is_a_503_with_a_retry_after() {
    let api = start(true).await;
    api.profiles.set_down(true);
    let resp = api
        .call("olga", "GET", "/api/admin/limit-profiles", None)
        .await;
    assert_eq!(resp.status, 503);
    assert_eq!(resp.body["code"], "limits_unavailable");
    assert!(matches!(
        api.ana_starts().await,
        Err(orch_app::AppError::Limits(
            orch_app::LimitsRefusal::Unavailable
        ))
    ));
}
