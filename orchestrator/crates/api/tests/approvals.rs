//! Approvals over the client API (`answerApproval`, `listPendingApprovals`; `approvals/v1`, ADR 0135) over real HTTP
//! against the in-memory stack: allow and refuse reach the agent typed by call id, a refusal's reason travels with it,
//! another person's answer is a 404, the second press is a 409 naming who answered, and the pending read.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig, Permission, Policy, RoleGrant};
use orch_core::{
    Actor, AgentId, AgentTarget, EventBody, Job, ThreadId, ThreadState, ToolApprovalAsked,
    ToolApprovalDecision, UserId, UserMessageData,
};
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{
    Commit, FixedRegistry, NewEvent, NewThreadRecord, NoModel, OutboxPayload, PortSet, Principal,
    Role, SystemClock, ThreadStore,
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
    let directory = AgentDirectory::new(vec![]);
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

    async fn answer(&self, token: &str, thread: ThreadId, call: &str, body: Value) -> Resp {
        self.call(
            token,
            "POST",
            &format!("/api/threads/{}/approvals/{call}", thread.0),
            Some(&body),
        )
        .await
    }

    async fn pending(&self, token: &str, thread: ThreadId) -> Resp {
        self.call(
            token,
            "GET",
            &format!("/api/threads/{}/approvals", thread.0),
            None,
        )
        .await
    }

    /// A thread of `owner` whose agent holds `call-1` and waits, as the dispatcher leaves it.
    async fn waiting(&self, owner: &str) -> ThreadId {
        let at: jiff::Timestamp = "2026-12-14T12:00:00Z".parse().unwrap();
        let owner = UserId::new(owner);
        let id = ThreadId(uuid::Uuid::now_v7());
        let mut job = Job::default();
        job.approval.open = Some("call-1".to_owned());
        let asked = ToolApprovalAsked::new(
            "call-1",
            "effect",
            "may I write the file?",
            serde_json::json!({"path": "notes.md"}).as_object().cloned(),
            false,
        )
        .unwrap();
        let new_event = |body| NewEvent {
            at,
            actor: Actor::user(&owner),
            body,
            idempotency_key: None,
        };
        self.store
            .create_thread(
                NewThreadRecord {
                    id,
                    owner: owner.clone(),
                    title: "t".into(),
                    description: None,
                    target: AgentTarget {
                        agent_id: AgentId::new("coder"),
                        release: None,
                    },
                    context_id: None,
                    rail_parent: None,
                    child_of: None,
                    temporary: false,
                    main: false,
                    hook: None,
                    now: at,
                },
                Commit {
                    new_state: ThreadState::Blocked,
                    job: Some(job),
                    events: vec![
                        new_event(EventBody::UserMessage(UserMessageData::new("hi"))),
                        new_event(EventBody::ToolApprovalAsked(asked)),
                    ],
                    outbox: Vec::new(),
                    binding: None,
                    now: at,
                    lease: None,
                    watches: Vec::new(),
                    timers: Vec::new(),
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
        id
    }

    async fn delivered(&self, thread: ThreadId) -> Vec<(String, ToolApprovalDecision)> {
        self.store
            .list_open_outbox(thread)
            .await
            .unwrap()
            .into_iter()
            .filter_map(|r| match r.payload {
                OutboxPayload::Approval {
                    call_id, decision, ..
                } => Some((call_id, decision)),
                _ => None,
            })
            .collect()
    }
}

#[tokio::test]
async fn the_owner_reads_the_waiting_call_and_allows_it_once() {
    let api = start().await;
    let thread = api.waiting("ana@example.com").await;

    let read = api.pending("ana", thread).await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert!(read.no_store);
    let list = read.body.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["callId"], "call-1");
    assert_eq!(list[0]["tool"], "effect");
    assert_eq!(list[0]["question"], "may I write the file?");
    assert_eq!(list[0]["arguments"], json!({"path": "notes.md"}));
    assert_eq!(list[0]["argumentsCut"], false);

    let done = api
        .answer("ana", thread, "call-1", json!({"decision": "allow"}))
        .await;
    assert_eq!(done.status, 200, "{}", done.text);
    assert!(done.no_store);
    assert_eq!(done.body["callId"], "call-1");
    assert_eq!(done.body["decision"], "allow");
    assert!(done.body["seq"].as_i64().unwrap() > 2);
    // the decision goes to the agent typed, by call id, once
    assert_eq!(
        api.delivered(thread).await,
        [("call-1".to_owned(), ToolApprovalDecision::Allow)]
    );

    // nothing waits now, and the second press is a 409 naming who answered
    assert_eq!(api.pending("ana", thread).await.body, json!([]));
    let again = api
        .answer("ana", thread, "call-1", json!({"decision": "allow"}))
        .await;
    assert_eq!(again.status, 409, "{}", again.text);
    assert_eq!(again.body["code"], "approval_answered");
    assert_eq!(api.delivered(thread).await.len(), 1);
}

#[tokio::test]
async fn a_refusal_carries_its_reason_to_the_agent() {
    let api = start().await;
    let thread = api.waiting("ana@example.com").await;
    let done = api
        .answer(
            "ana",
            thread,
            "call-1",
            json!({"decision": "refuse", "reason": "not this file"}),
        )
        .await;
    assert_eq!(done.status, 200, "{}", done.text);
    assert_eq!(done.body["decision"], "refuse");
    assert_eq!(
        api.delivered(thread).await,
        [(
            "call-1".to_owned(),
            ToolApprovalDecision::Refuse {
                reason: Some("not this file".to_owned())
            }
        )]
    );
}

#[tokio::test]
async fn another_persons_answer_is_refused_and_nothing_is_delivered() {
    let api = start().await;
    let thread = api.waiting("ana@example.com").await;
    let other = api
        .answer("bob", thread, "call-1", json!({"decision": "allow"}))
        .await;
    assert_eq!(other.status, 404, "{}", other.text);
    assert_eq!(api.pending("bob", thread).await.status, 404);
    assert!(api.delivered(thread).await.is_empty());
    // the owner still can
    let done = api
        .answer("ana", thread, "call-1", json!({"decision": "allow"}))
        .await;
    assert_eq!(done.status, 200, "{}", done.text);
}

#[tokio::test]
async fn a_bad_answer_is_refused_before_anything_is_written() {
    let api = start().await;
    let thread = api.waiting("ana@example.com").await;
    for body in [
        json!({"decision": "maybe"}),
        json!({"decision": "allow", "reason": "yes"}),
        json!({"decision": "refuse", "reason": "x".repeat(501)}),
    ] {
        let r = api.answer("ana", thread, "call-1", body).await;
        assert_eq!(r.status, 400, "{}", r.text);
    }
    let unknown = api
        .answer("ana", thread, "call-9", json!({"decision": "allow"}))
        .await;
    assert_eq!(unknown.status, 409, "{}", unknown.text);
    assert_eq!(unknown.body["code"], "approval_not_waiting");
    assert!(api.delivered(thread).await.is_empty());
}
