//! `importThread` over the real router (contract `docs/api/thread-import-v1.md`): a person's own export file
//! becomes a new thread that is `done`, whose log holds one `thread_imported` and no message of a person or an agent.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, AgentEntry, App, AppConfig, Policy, RoleGrant};
use orch_core::{AgentId, MAX_IMPORT_BYTES, ThreadId, UserId};
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{
    AgentEndpoint, FixedRegistry, NoArtifacts, NoModel, PortSet, Ports, Principal, Role,
    SystemClock, ThreadStore,
};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

const ALICE: &str = "alice@example.com";
const BOB: &str = "bob@example.com";
const GUEST: &str = "guest@example.com";

type Stack = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    NoModel,
    FixedRegistry,
    MemoryAuth,
    NoArtifacts,
    orch_ports::NoUserTools,
    orch_ports::memory::MemoryPersonFiles,
>;

struct Harness {
    base: String,
    client: orch_rpc::testing::Client,
    app: Arc<App<Stack>>,
    server: JoinHandle<()>,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn principal(email: &str, roles: &[&str]) -> Principal {
    Principal {
        subject: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new(email))
    }
}

impl Harness {
    async fn start() -> Self {
        let directory = AgentDirectory::new(vec![AgentEntry {
            endpoint: AgentEndpoint::a2a(
                AgentId::new("plain"),
                "https://plain.example.com/.well-known/agent-card.json",
                None,
            ),
            name: "plain".to_owned(),
        }]);
        let auth = MemoryAuth::new();
        auth.allow("alice", principal(ALICE, &["user"]));
        auth.allow("bob", principal(BOB, &["user"]));
        auth.allow("guest", principal(GUEST, &["nofiles"]));
        let app = Arc::new(
            App::new(
                PortSet {
                    artifacts: NoArtifacts,
                    store: MemoryStore::new(),
                    wakeup: MemoryWakeup::new(),
                    agents: ScriptedAgent::new(),
                    clock: SystemClock,
                    ids: SeqIds::default(),
                    model: NoModel,
                    auth,
                    registry: directory.fixed_registry(),
                    user_tools: orch_ports::NoUserTools::off(),
                    files: orch_ports::memory::MemoryPersonFiles::new(),
                },
                directory,
                AppConfig {
                    stream_poll: Duration::from_millis(100),
                    policy: Policy::new(
                        BTreeMap::from([
                            (Role::new("user"), RoleGrant::user()),
                            (Role::new("nofiles"), RoleGrant::none()),
                        ]),
                        Some(Role::new("user")),
                    )
                    .unwrap(),
                    ..AppConfig::default()
                },
            )
            .unwrap(),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let router =
            orch_api::router_with_surfaces(Arc::clone(&app), ApiConfig::default(), Vec::new());
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        Harness {
            base: format!("http://{addr}"),
            client: orch_rpc::testing::Client::without_redirects(),
            app,
            server,
        }
    }

    async fn import(&self, token: Option<&str>, agent: &str, file: Vec<u8>) -> (u16, Value) {
        let mut req = self
            .client
            .post(format!("{}/api/thread-imports?agentId={agent}", self.base))
            .body(file);
        if let Some(token) = token {
            req = req.bearer_auth(token);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        let body = resp.bytes().await.unwrap();
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    async fn kinds(&self, thread: &str) -> Vec<String> {
        let id = ThreadId(thread.parse().unwrap());
        self.app
            .ports()
            .store()
            .list_events(id, 0, 100)
            .await
            .unwrap()
            .iter()
            .map(|e| e.kind().as_str().to_owned())
            .collect()
    }
}

fn export() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "format": "another-agentic-system/thread-export", "version": 1,
        "thread": {"id": "old", "title": "Old chat"},
        "events": [
            {"seq": 1, "kind": "user_message", "at": "2026-12-14T10:00:00Z",
             "actor": {"type": "user", "name": "x"}, "data": {"text": "fix <b>it</b>"}},
            {"seq": 2, "kind": "agent_message", "actor": {"type": "agent", "name": "coder"},
             "data": {"text": "done", "isFinal": true, "messageId": "m1"}},
            {"seq": 3, "kind": "tools_attached", "data": {"servers": ["x"]}}
        ]
    }))
    .unwrap()
}

#[tokio::test]
async fn an_export_becomes_a_done_thread_whose_log_has_no_message() {
    let h = Harness::start().await;
    let (status, body) = h.import(Some("alice"), "plain", export()).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["turns"], 2);
    assert_eq!(body["omitted"], 0);
    let id = body["threadId"].as_str().unwrap();
    assert_eq!(h.kinds(id).await, ["thread_imported"]);
    let thread = h
        .app
        .ports()
        .store()
        .get_thread(None, ThreadId(id.parse().unwrap()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(thread.title, "Old chat");
    assert_eq!(thread.owner, UserId::new(ALICE));
    assert_eq!(thread.state, orch_core::ThreadState::Done);
}

#[tokio::test]
async fn what_is_not_an_export_or_is_too_large_is_refused_and_nothing_is_made() {
    let h = Harness::start().await;
    for file in [
        b"not json".to_vec(),
        b"{}".to_vec(),
        serde_json::to_vec(&json!({"format": "another-agentic-system/thread-export", "version": 1, "thread": {}, "events": []})).unwrap(),
        vec![b' '; MAX_IMPORT_BYTES + 1],
    ] {
        let (status, _) = h.import(Some("alice"), "plain", file).await;
        assert_eq!(status, 400);
    }
    let listed = h
        .app
        .list_threads(
            &UserId::new(ALICE),
            orch_ports::ThreadListing::recent(None, 10, true),
        )
        .await
        .unwrap();
    assert!(listed.is_empty());
}

#[tokio::test]
async fn an_unknown_agent_is_refused_no_identity_is_unauthorized_and_a_role_without_write_is_forbidden()
 {
    let h = Harness::start().await;
    assert_eq!(h.import(Some("alice"), "nobody", export()).await.0, 400);
    assert_eq!(h.import(None, "plain", export()).await.0, 401);
    assert_eq!(h.import(Some("guest"), "plain", export()).await.0, 403);
}
