//! `decideHandoff` over real HTTP against the in-memory stack (ADR 0074 decision 10, amended
//! 2026-12-12): only the thread's owner answers, the codes a client acts on, and no note in an answer
//! or a problem.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, AgentEntry, App, AppConfig, NewThread};
use orch_core::{AgentId, AgentTarget, Input, Member, MemberName, TeamEvent, ThreadId, UserId};
use orch_ports::memory::{
    MemoryAuth, MemoryRegistry, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    AgentEndpoint, CompositeRegistry, FixedRegistry, NoModel, PortSet, Principal, Role, SystemClock,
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
    CompositeRegistry<FixedRegistry, MemoryRegistry>,
    MemoryAuth,
>;

fn principal(email: &str) -> Principal {
    Principal {
        subject: None,
        roles: [Role::new("user")].into_iter().collect(),
        ..Principal::of(UserId::new(email))
    }
}

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(raw, AgentId::new("coder"), format!("the {raw}")).unwrap()
}

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    app: Arc<App<Stack>>,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

struct Resp {
    status: u16,
    body: Value,
}

impl Resp {
    fn code(&self) -> Option<&str> {
        self.body["code"].as_str()
    }
}

async fn start() -> Api {
    let directory = AgentDirectory::new(vec![AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new("coder"),
            "https://coder.example.com/.well-known/agent-card.json",
            None,
        ),
        name: "Coder".to_owned(),
    }]);
    let auth = MemoryAuth::new();
    auth.allow("alice", principal("alice@example.com"));
    auth.allow("bob", principal("bob@example.com"));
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
                registry: CompositeRegistry::new(directory.fixed_registry(), MemoryRegistry::new()),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig::default(),
        )
        .expect("a valid gate"),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = orch_api::router_with_surfaces(app.clone(), ApiConfig::default(), Vec::new());
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Api {
        base,
        client: orch_rpc::testing::Client::new(),
        app,
        server,
    }
}

impl Api {
    async fn post(&self, token: &str, path: &str, body: &Value) -> Resp {
        let resp = self
            .client
            .request("POST".parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(token)
            .json(body)
            .send()
            .await
            .unwrap();
        let status = resp.status().as_u16();
        let bytes = resp.bytes().await.unwrap();
        Resp {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    /// A thread of alice's, a lead and two coders, and the lead's hand-off to both that waits.
    async fn waiting(&self) -> ThreadId {
        let alice = UserId::new("alice@example.com");
        let thread = self
            .app
            .create_thread(
                &alice,
                NewThread {
                    title: None,
                    target: AgentTarget {
                        agent_id: AgentId::new("coder"),
                        release: None,
                    },
                    text: "build it".to_owned(),
                },
            )
            .await
            .unwrap()
            .id;
        self.app
            .apply(
                thread,
                Input::TeamDecided {
                    user: alice,
                    events: vec![
                        TeamEvent::Formed {
                            lead: name("lead"),
                            members: vec![member("lead"), member("a"), member("b")],
                        },
                        TeamEvent::TurnStarted {
                            member: name("lead"),
                        },
                        TeamEvent::HandoffProposed {
                            from: name("lead"),
                            to: vec![name("a"), name("b")],
                        },
                    ],
                },
                None,
                None,
                None,
            )
            .await
            .unwrap();
        thread
    }
}

fn path(thread: ThreadId, n: u32) -> String {
    format!("/api/threads/{thread}/handoffs/{n}")
}

#[tokio::test]
async fn the_owner_answers_each_way_and_is_told_what_was_written() {
    let api = start().await;
    let thread = api.waiting().await;
    let said = api
        .post(
            "alice",
            &path(thread, 1),
            &json!({"decision": "redirect", "to": ["b"]}),
        )
        .await;
    assert_eq!(said.status, 200, "{}", said.body);
    assert_eq!(
        said.body,
        json!({"proposal": 1, "decision": "redirect", "to": ["b"], "capped": false})
    );

    let other = api.waiting().await;
    let note = "only the parser, <script>alert(1)</script>";
    let said = api
        .post(
            "alice",
            &path(other, 1),
            &json!({"decision": "edit", "note": note}),
        )
        .await;
    assert_eq!(said.status, 200, "{}", said.body);
    assert_eq!(said.body["to"], json!(["a", "b"]));
    assert!(
        !said.body.to_string().contains("script"),
        "no note is echoed"
    );

    let third = api.waiting().await;
    let said = api
        .post("alice", &path(third, 1), &json!({"decision": "stop"}))
        .await;
    assert_eq!(said.body["to"], json!([]));
}

#[tokio::test]
async fn a_stranger_gets_the_answer_of_a_thread_that_is_not_there() {
    let api = start().await;
    let thread = api.waiting().await;
    let theirs = api
        .post("bob", &path(thread, 1), &json!({"decision": "approve"}))
        .await;
    let nowhere = api
        .post(
            "bob",
            &path(ThreadId(uuid::Uuid::from_u128(9)), 1),
            &json!({"decision": "approve"}),
        )
        .await;
    assert_eq!((theirs.status, nowhere.status), (404, 404));
    assert_eq!(theirs.body, nowhere.body);
    // Nothing was decided: the owner still answers it.
    let mine = api
        .post("alice", &path(thread, 1), &json!({"decision": "approve"}))
        .await;
    assert_eq!(mine.status, 200, "{}", mine.body);
}

#[tokio::test]
async fn the_codes_a_client_acts_on() {
    let api = start().await;
    let thread = api.waiting().await;
    let approve = json!({"decision": "approve"});

    let stale = api.post("alice", &path(thread, 2), &approve).await;
    assert_eq!((stale.status, stale.code()), (409, Some("stale_handoff")));

    let ok = api.post("alice", &path(thread, 1), &approve).await;
    assert_eq!(ok.status, 200);
    let again = api.post("alice", &path(thread, 1), &approve).await;
    assert_eq!(
        (again.status, again.code()),
        (409, Some("no_pending_handoff"))
    );

    let plain = api
        .app
        .create_thread(
            &UserId::new("alice@example.com"),
            NewThread {
                title: None,
                target: AgentTarget {
                    agent_id: AgentId::new("coder"),
                    release: None,
                },
                text: "hi".to_owned(),
            },
        )
        .await
        .unwrap()
        .id;
    let none = api.post("alice", &path(plain, 1), &approve).await;
    assert_eq!((none.status, none.code()), (422, Some("not_team_thread")));

    let waiting = api.waiting().await;
    for to in [
        json!([]),
        json!(["lead"]),
        json!(["ghost"]),
        json!(["a", "a"]),
    ] {
        let bad = api
            .post(
                "alice",
                &path(waiting, 1),
                &json!({"decision": "redirect", "to": to}),
            )
            .await;
        assert_eq!(
            (bad.status, bad.code()),
            (422, Some("bad_redirect")),
            "{to}"
        );
    }
}

#[tokio::test]
async fn an_answer_a_person_cannot_give_is_a_400_that_quotes_nothing() {
    let api = start().await;
    let thread = api.waiting().await;
    let secret = "SECRET-NOTE-WORDS";
    for body in [
        json!({"decision": "auto"}),
        json!({"decision": "expired"}),
        json!({"decision": "approve", "note": secret}),
        json!({"decision": "stop", "to": ["a"]}),
        json!({"decision": "edit"}),
        json!({"decision": "edit", "note": "  "}),
        json!({"decision": "edit", "note": "x".repeat(8 * 1024 + 1)}),
        json!({"decision": "redirect"}),
        json!({"note": secret}),
    ] {
        let bad = api.post("alice", &path(thread, 1), &body).await;
        assert_eq!(bad.status, 400, "{body}: {}", bad.body);
        assert!(!bad.body.to_string().contains(secret));
    }
    let nan = api
        .post(
            "alice",
            &format!("/api/threads/{thread}/handoffs/x"),
            &json!({"decision": "stop"}),
        )
        .await;
    assert_eq!(nan.status, 400);
    // none of them wrote anything: the hand-off still waits
    let ok = api
        .post("alice", &path(thread, 1), &json!({"decision": "stop"}))
        .await;
    assert_eq!(ok.status, 200, "{}", ok.body);
}

#[tokio::test]
async fn a_member_the_contract_does_not_have_is_dropped_before_the_handler_and_raises_no_tier() {
    // A hand-off never carries a tier (decision 11): the procedure layer reads only the members of
    // `HandoffAnswer`, so a `tier` is not an input of anything.
    let api = start().await;
    let thread = api.waiting().await;
    let said = api
        .post(
            "alice",
            &path(thread, 1),
            &json!({"decision": "approve", "tier": "admin"}),
        )
        .await;
    assert_eq!(said.status, 200, "{}", said.body);
    assert_eq!(
        said.body,
        json!({"proposal": 1, "decision": "approve", "to": ["a", "b"], "capped": false})
    );
}
