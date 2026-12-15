//! `listThreadArtifacts` over the real router (contract `docs/api/artifact-versions-v1.md`): the files a
//! thread's log names, by name, with their versions, for the thread's owner and nobody else.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, AgentEntry, App, AppConfig, NewThread, Policy, RoleGrant};
use orch_core::{Actor, AgentId, AgentTarget, ArtifactData, EventBody, FileRef, ThreadId, UserId};
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{
    AgentEndpoint, Commit, FixedRegistry, NewEvent, NoArtifacts, NoModel, PortSet, Ports,
    Principal, Role, SystemClock, ThreadStore,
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

    async fn thread(&self, owner: &str) -> ThreadId {
        self.app
            .create_thread(
                &UserId::new(owner),
                NewThread {
                    title: None,
                    target: AgentTarget {
                        agent_id: AgentId::new("plain"),
                        release: None,
                    },
                    text: "hi".to_owned(),
                },
            )
            .await
            .unwrap()
            .id
    }

    /// The agent hands over `name` with the content whose hash is `sha` (one letter, repeated).
    async fn hand_over(&self, thread: ThreadId, name: &str, sha: char, size: u64) {
        let store = self.app.ports().store();
        let record = store.get_thread(None, thread).await.unwrap().unwrap();
        store
            .commit(
                thread,
                record.version,
                Commit {
                    new_state: record.state,
                    job: None,
                    events: vec![NewEvent {
                        at: jiff::Timestamp::now(),
                        actor: Actor::agent(&AgentId::new("plain"), None),
                        body: EventBody::Artifact(ArtifactData {
                            name: name.into(),
                            mime_type: Some("text/markdown".into()),
                            uri: None,
                            text: None,
                            file: Some(FileRef {
                                sha256: sha.to_string().repeat(64),
                                size,
                                filename: Some(name.into()),
                            }),
                        }),
                        idempotency_key: None,
                    }],
                    outbox: vec![],
                    binding: None,
                    now: jiff::Timestamp::now(),
                    lease: None,
                    watches: vec![],
                    timers: vec![],
                    inbox: None,
                    finishes_outbox: None,
                    title: None,
                    description: None,
                    sharing: None,
                    skip_unsent_delegates: false,
                },
            )
            .await
            .unwrap();
    }

    async fn list(&self, thread: ThreadId, token: Option<&str>) -> (u16, Value) {
        let mut req = self
            .client
            .get(format!("{}/api/threads/{thread}/artifacts", self.base));
        if let Some(token) = token {
            req = req.bearer_auth(token);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        let body = resp.bytes().await.unwrap();
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }
}

#[tokio::test]
async fn a_file_handed_over_again_is_listed_as_versions_the_newest_artifact_first() {
    let h = Harness::start().await;
    let thread = h.thread(ALICE).await;
    h.hand_over(thread, "plan.md", 'a', 10).await;
    h.hand_over(thread, "notes.md", 'b', 20).await;
    h.hand_over(thread, "plan.md", 'a', 10).await;
    h.hand_over(thread, "plan.md", 'c', 30).await;
    let (status, body) = h.list(thread, Some("alice")).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["truncated"], false);
    assert_eq!(body["filesErased"], false);
    let names: Vec<_> = body["artifacts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["plan.md", "notes.md"]);
    let plan = &body["artifacts"][0]["versions"];
    assert_eq!(
        plan.as_array().unwrap().len(),
        2,
        "the repeat is no version"
    );
    assert_eq!(plan[0]["version"], 1);
    assert_eq!(plan[0]["sha256"], "a".repeat(64));
    assert_eq!(plan[1]["version"], 2);
    assert_eq!(plan[1]["sha256"], "c".repeat(64));
    assert_eq!(plan[1]["size"], 30);
    assert_eq!(plan[1]["mediaType"], "text/markdown");
    assert_eq!(plan[1]["filename"], "plan.md");
    assert!(plan[1]["seq"].as_i64().unwrap() > plan[0]["seq"].as_i64().unwrap());
    assert!(plan[1].get("url").is_none(), "no answer holds a URL");
}

#[tokio::test]
async fn a_thread_with_no_file_lists_nothing() {
    let h = Harness::start().await;
    let thread = h.thread(ALICE).await;
    let (status, body) = h.list(thread, Some("alice")).await;
    assert_eq!(status, 200);
    assert_eq!(
        body,
        json!({"artifacts": [], "truncated": false, "filesErased": false})
    );
}

#[tokio::test]
async fn another_persons_thread_is_not_found_and_no_identity_is_unauthorized() {
    let h = Harness::start().await;
    let thread = h.thread(ALICE).await;
    h.hand_over(thread, "plan.md", 'a', 10).await;
    assert_eq!(h.list(thread, Some("bob")).await.0, 404);
    assert_eq!(h.list(thread, None).await.0, 401);
    let unknown = ThreadId(uuid::Uuid::from_u128(0xdead));
    assert_eq!(h.list(unknown, Some("alice")).await.0, 404);
}

#[tokio::test]
async fn a_role_without_artifact_read_is_forbidden() {
    let h = Harness::start().await;
    let thread = h.thread(GUEST).await;
    assert_eq!(h.list(thread, Some("guest")).await.0, 403);
}
