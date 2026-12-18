//! `addTeamMember`, `removeTeamMember` and `Thread.team` over real HTTP against the in-memory stack
//! (ADR 0074 decision 14): only the thread's owner changes the team, the codes a client acts on, a
//! roster that a thread opened cold says, and no role in a problem.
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
    async fn call(&self, verb: &str, token: &str, path: &str, body: Option<&Value>) -> Resp {
        let mut request = self
            .client
            .request(verb.parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(token);
        if let Some(body) = body {
            request = request.json(body);
        }
        let resp = request.send().await.unwrap();
        let status = resp.status().as_u16();
        let bytes = resp.bytes().await.unwrap();
        Resp {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    async fn thread(&self, members: &[&str]) -> ThreadId {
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
        if !members.is_empty() {
            self.app
                .apply(
                    thread,
                    Input::TeamDecided {
                        user: alice,
                        events: vec![TeamEvent::Formed {
                            lead: name(members[0]),
                            members: members.iter().map(|m| member(m)).collect(),
                        }],
                    },
                    None,
                    None,
                    None,
                )
                .await
                .unwrap();
        }
        thread
    }
}

fn members(thread: ThreadId) -> String {
    format!("/api/threads/{thread}/members")
}

fn joining(name: &str) -> Value {
    json!({"name": name, "target": {"agentId": "coder"}, "role": "reviews the diff"})
}

fn names(roster: &Value) -> Vec<String> {
    roster["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn the_owner_adds_and_removes_a_member_and_is_told_the_roster() {
    let api = start().await;
    let thread = api.thread(&["lead", "a"]).await;
    let added = api
        .call(
            "POST",
            "alice",
            &members(thread),
            Some(&joining("reviewer")),
        )
        .await;
    assert_eq!(added.status, 200, "{}", added.body);
    assert_eq!(added.body["lead"], "lead");
    assert_eq!(names(&added.body), ["lead", "a", "reviewer"]);
    assert_eq!(
        added.body["members"][2],
        json!({"name": "reviewer", "agent": "coder", "role": "reviews the diff"})
    );

    let removed = api
        .call("DELETE", "alice", &format!("{}/a", members(thread)), None)
        .await;
    assert_eq!(removed.status, 200, "{}", removed.body);
    assert_eq!(names(&removed.body), ["lead", "reviewer"]);
}

#[tokio::test]
async fn a_thread_opened_cold_says_its_roster_and_a_plain_thread_says_none() {
    let api = start().await;
    let team = api.thread(&["lead", "a"]).await;
    let added = api
        .call("POST", "alice", &members(team), Some(&joining("reviewer")))
        .await;
    assert_eq!(added.status, 200, "{}", added.body);
    let read = api
        .call("GET", "alice", &format!("/api/threads/{team}"), None)
        .await;
    assert_eq!(read.status, 200, "{}", read.body);
    assert_eq!(read.body["team"]["lead"], "lead");
    assert_eq!(names(&read.body["team"]), ["lead", "a", "reviewer"]);

    let plain = api.thread(&[]).await;
    let read = api
        .call("GET", "alice", &format!("/api/threads/{plain}"), None)
        .await;
    assert_eq!(read.status, 200);
    assert!(read.body.get("team").is_none(), "{}", read.body);
}

#[tokio::test]
async fn a_stranger_gets_the_answer_of_a_thread_that_is_not_there() {
    let api = start().await;
    let thread = api.thread(&["lead", "a"]).await;
    let theirs = api
        .call("POST", "bob", &members(thread), Some(&joining("x")))
        .await;
    let nowhere = api
        .call(
            "POST",
            "bob",
            &members(ThreadId(uuid::Uuid::from_u128(9))),
            Some(&joining("x")),
        )
        .await;
    assert_eq!((theirs.status, nowhere.status), (404, 404));
    assert_eq!(theirs.body, nowhere.body);
    let removal = api
        .call("DELETE", "bob", &format!("{}/a", members(thread)), None)
        .await;
    assert_eq!(removal.status, 404);
    // nothing changed
    let read = api
        .call("GET", "alice", &format!("/api/threads/{thread}"), None)
        .await;
    assert_eq!(names(&read.body["team"]), ["lead", "a"]);
}

#[tokio::test]
async fn the_codes_a_client_acts_on() {
    let api = start().await;
    let plain = api.thread(&[]).await;
    let none = api
        .call("POST", "alice", &members(plain), Some(&joining("x")))
        .await;
    assert_eq!((none.status, none.code()), (422, Some("not_team_thread")));

    let thread = api.thread(&["lead", "a"]).await;
    let taken = api
        .call("POST", "alice", &members(thread), Some(&joining("a")))
        .await;
    assert_eq!((taken.status, taken.code()), (409, Some("member_taken")));

    let gone = api
        .call("DELETE", "alice", &format!("{}/zed", members(thread)), None)
        .await;
    assert_eq!((gone.status, gone.code()), (409, Some("no_such_member")));
    let lead = api
        .call(
            "DELETE",
            "alice",
            &format!("{}/lead", members(thread)),
            None,
        )
        .await;
    assert_eq!((lead.status, lead.code()), (409, Some("lead_member")));
    // two members are the least a team keeps
    let small = api
        .call("DELETE", "alice", &format!("{}/a", members(thread)), None)
        .await;
    assert_eq!((small.status, small.code()), (409, Some("team_too_small")));

    let bad = api
        .call(
            "POST",
            "alice",
            &members(thread),
            Some(&json!({"name": "Not A Name", "target": {"agentId": "coder"}, "role": "r"})),
        )
        .await;
    assert_eq!(bad.status, 400, "{}", bad.body);
    let refused = api
        .call(
            "POST",
            "alice",
            &members(thread),
            Some(&json!({"name": "ok", "target": {"agentId": "nobody"}, "role": "r"})),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (422, Some("member_agent_refused"))
    );
}

#[tokio::test]
async fn a_team_of_eight_is_full() {
    let api = start().await;
    let thread = api
        .thread(&["lead", "m1", "m2", "m3", "m4", "m5", "m6", "m7"])
        .await;
    let full = api
        .call("POST", "alice", &members(thread), Some(&joining("m8")))
        .await;
    assert_eq!((full.status, full.code()), (409, Some("team_full")));
}

#[tokio::test]
async fn no_role_is_echoed_in_a_problem() {
    let api = start().await;
    let thread = api.thread(&["lead", "a"]).await;
    let secret = "SECRET-role-text";
    let bad = api
        .call(
            "POST",
            "alice",
            &members(thread),
            Some(&json!({"name": "Bad Name", "target": {"agentId": "coder"}, "role": secret})),
        )
        .await;
    assert_eq!(bad.status, 400);
    assert!(!bad.body.to_string().contains(secret), "{}", bad.body);
    let junk = api
        .call(
            "POST",
            "alice",
            &members(thread),
            Some(&json!({"role": secret})),
        )
        .await;
    assert_eq!(junk.status, 400);
    assert!(!junk.body.to_string().contains(secret));
}
