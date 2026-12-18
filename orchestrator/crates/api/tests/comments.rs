//! Comments and pins over real HTTP against the in-memory stack: only the thread's owner (and the agents
//! it runs) comment, the codes a client acts on, the limits, the event that says a change and holds no text,
//! and no text in a problem.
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

    /// A thread of alice's whose first message is `evt-1`; a team of two when `team` is set.
    async fn thread(&self, team: bool) -> ThreadId {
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
        if team {
            self.app
                .apply(
                    thread,
                    Input::TeamDecided {
                        user: alice,
                        events: vec![TeamEvent::Formed {
                            lead: name("lead"),
                            members: vec![member("lead"), member("reviewer")],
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

fn comments(thread: ThreadId) -> String {
    format!("/api/threads/{thread}/comments")
}

fn new_comment(text: &str) -> Value {
    json!({"anchor": {"messageId": "evt-1"}, "text": text})
}

fn reply(root: &str, text: &str) -> Value {
    json!({"anchor": {"messageId": "evt-1"}, "text": text, "parentId": root})
}

#[tokio::test]
async fn the_owner_writes_replies_resolves_and_deletes() {
    let api = start().await;
    let t = api.thread(false).await;
    let root = api
        .call(
            "POST",
            "alice",
            &comments(t),
            Some(&new_comment("why this?")),
        )
        .await;
    assert!(matches!(root.status, 200 | 201), "{}", root.body);
    assert_eq!(root.body["author"], "alice@example.com");
    assert_eq!(root.body["authorKind"], "person");
    assert_eq!(root.body["resolved"], false);
    let root_id = root.body["id"].as_str().unwrap().to_owned();
    let answer = api
        .call(
            "POST",
            "alice",
            &comments(t),
            Some(&reply(&root_id, "because")),
        )
        .await;
    assert!(matches!(answer.status, 200 | 201), "{}", answer.body);
    assert_eq!(answer.body["parentId"], root_id.as_str());

    let listed = api.call("GET", "alice", &comments(t), None).await;
    assert_eq!(listed.status, 200);
    let texts: Vec<&str> = listed.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["why this?", "because"]);

    let closed = api
        .call(
            "POST",
            "alice",
            &format!("{}/{root_id}/resolve", comments(t)),
            Some(&json!({"resolved": true})),
        )
        .await;
    assert_eq!(closed.status, 200, "{}", closed.body);
    assert_eq!(closed.body["id"], root_id.as_str());
    assert_eq!(closed.body["resolved"], true);
    let open = api
        .call("GET", "alice", &format!("{}?state=open", comments(t)), None)
        .await;
    assert_eq!(open.body["items"].as_array().unwrap().len(), 0);
    let shut = api
        .call(
            "GET",
            "alice",
            &format!("{}?state=resolved", comments(t)),
            None,
        )
        .await;
    assert_eq!(shut.body["items"].as_array().unwrap().len(), 2);
    // a reply opens it again
    api.call(
        "POST",
        "alice",
        &comments(t),
        Some(&reply(&root_id, "one more")),
    )
    .await;
    let open = api
        .call("GET", "alice", &format!("{}?state=open", comments(t)), None)
        .await;
    assert_eq!(open.body["items"].as_array().unwrap().len(), 3);

    let gone = api
        .call(
            "DELETE",
            "alice",
            &format!("{}/{root_id}", comments(t)),
            None,
        )
        .await;
    assert!(matches!(gone.status, 200 | 204));
    let none = api.call("GET", "alice", &comments(t), None).await;
    assert_eq!(none.body["items"].as_array().unwrap().len(), 0);
    let again = api
        .call(
            "DELETE",
            "alice",
            &format!("{}/{root_id}", comments(t)),
            None,
        )
        .await;
    assert_eq!(again.status, 404);
}

#[tokio::test]
async fn a_listing_is_paged_by_a_cursor() {
    let api = start().await;
    let t = api.thread(false).await;
    for i in 0..101 {
        let made = api
            .call(
                "POST",
                "alice",
                &comments(t),
                Some(&new_comment(&format!("n{i}"))),
            )
            .await;
        assert!(matches!(made.status, 200 | 201));
    }
    let first = api.call("GET", "alice", &comments(t), None).await;
    assert_eq!(first.body["items"].as_array().unwrap().len(), 100);
    let cursor = first.body["nextCursor"].as_str().unwrap().to_owned();
    let second = api
        .call(
            "GET",
            "alice",
            &format!("{}?cursor={cursor}", comments(t)),
            None,
        )
        .await;
    assert_eq!(second.body["items"].as_array().unwrap().len(), 1);
    assert!(second.body.get("nextCursor").is_none());
    assert_eq!(second.body["items"][0]["text"], "n100");
    let junk = api
        .call("GET", "alice", &format!("{}?cursor=zzz", comments(t)), None)
        .await;
    assert_eq!(junk.status, 400, "{}", junk.body);
}

#[tokio::test]
async fn the_codes_a_client_acts_on() {
    let api = start().await;
    let t = api.thread(false).await;
    // a message the thread does not hold, and a file it does not hold
    let nowhere = api
        .call(
            "POST",
            "alice",
            &comments(t),
            Some(&json!({"anchor": {"messageId": "m-404"}, "text": "x"})),
        )
        .await;
    assert_eq!(nowhere.status, 404);
    let no_file = api
        .call(
            "POST",
            "alice",
            &comments(t),
            Some(&json!({"anchor": {"messageId": "evt-1", "file": "ab".repeat(32)}, "text": "x"})),
        )
        .await;
    assert_eq!(no_file.status, 404);
    // the anchor's own rules
    for anchor in [
        json!({"messageId": "evt-1", "start": 5}),
        json!({"messageId": "evt-1", "start": 5, "end": 2}),
        json!({"messageId": "evt-1", "file": "NOT-A-SHA"}),
        json!({"messageId": "evt-1", "place": {"x": 1}}),
    ] {
        let bad = api
            .call(
                "POST",
                "alice",
                &comments(t),
                Some(&json!({"anchor": anchor, "text": "x"})),
            )
            .await;
        assert_eq!(
            (bad.status, bad.code()),
            (422, Some("bad_anchor")),
            "{}",
            bad.body
        );
    }
    // the text
    for text in ["", "   ", &"x".repeat(16 * 1024 + 1)] {
        let bad = api
            .call("POST", "alice", &comments(t), Some(&new_comment(text)))
            .await;
        assert_eq!(bad.status, 422, "{}", bad.body);
    }
    // a reply to nothing, to a reply
    let ghost = api
        .call(
            "POST",
            "alice",
            &comments(t),
            Some(&reply(&uuid::Uuid::from_u128(5).to_string(), "x")),
        )
        .await;
    assert_eq!((ghost.status, ghost.code()), (422, Some("bad_anchor")));
    let root = api
        .call("POST", "alice", &comments(t), Some(&new_comment("r")))
        .await;
    let root_id = root.body["id"].as_str().unwrap().to_owned();
    let first = api
        .call("POST", "alice", &comments(t), Some(&reply(&root_id, "a")))
        .await;
    let first_id = first.body["id"].as_str().unwrap().to_owned();
    let deeper = api
        .call("POST", "alice", &comments(t), Some(&reply(&first_id, "b")))
        .await;
    assert_eq!((deeper.status, deeper.code()), (422, Some("bad_anchor")));
    // a body that is not a comment
    let junk = api
        .call("POST", "alice", &comments(t), Some(&json!({"text": 5})))
        .await;
    assert_eq!(junk.status, 400);
    // an id that is no comment
    let gone = api
        .call(
            "POST",
            "alice",
            &format!("{}/not-an-id/resolve", comments(t)),
            Some(&json!({"resolved": true})),
        )
        .await;
    assert_eq!(gone.status, 404);
}

#[tokio::test]
async fn a_stranger_gets_the_answer_of_a_thread_that_is_not_there() {
    let api = start().await;
    let t = api.thread(false).await;
    let made = api
        .call("POST", "alice", &comments(t), Some(&new_comment("mine")))
        .await;
    let id = made.body["id"].as_str().unwrap().to_owned();
    let nowhere = ThreadId(uuid::Uuid::from_u128(9));
    for (verb, path, body) in [
        ("POST", comments(t), Some(new_comment("x"))),
        ("GET", comments(t), None),
        (
            "POST",
            format!("{}/{id}/resolve", comments(t)),
            Some(json!({"resolved": true})),
        ),
        ("DELETE", format!("{}/{id}", comments(t)), None),
        (
            "POST",
            format!("/api/threads/{t}/pins/evt-1"),
            Some(json!({"pinned": true})),
        ),
        ("GET", format!("/api/threads/{t}/pins"), None),
    ] {
        let theirs = api.call(verb, "bob", &path, body.as_ref()).await;
        let none_path = path.replace(&t.to_string(), &nowhere.to_string());
        let none = api.call(verb, "bob", &none_path, body.as_ref()).await;
        assert_eq!((theirs.status, none.status), (404, 404), "{verb} {path}");
        assert_eq!(theirs.body, none.body, "{verb} {path}");
    }
    // nothing of hers changed
    let listed = api.call("GET", "alice", &comments(t), None).await;
    assert_eq!(listed.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(listed.body["items"][0]["resolved"], false);
}

#[tokio::test]
async fn pins_are_for_messages_and_comments_and_at_most_twenty() {
    let api = start().await;
    let t = api.thread(false).await;
    let pins = format!("/api/threads/{t}/pins");
    let pinned = api
        .call(
            "POST",
            "alice",
            &format!("{pins}/evt-1"),
            Some(&json!({"pinned": true})),
        )
        .await;
    assert_eq!(pinned.status, 200, "{}", pinned.body);
    assert_eq!(
        pinned.body,
        json!({"kind": "message", "target": "evt-1", "pinned": true})
    );
    let twice = api
        .call(
            "POST",
            "alice",
            &format!("{pins}/evt-1"),
            Some(&json!({"pinned": true})),
        )
        .await;
    assert_eq!(twice.status, 200);
    let missing = api
        .call(
            "POST",
            "alice",
            &format!("{pins}/m-404"),
            Some(&json!({"pinned": true})),
        )
        .await;
    assert_eq!(missing.status, 404);
    let mut ids = Vec::new();
    for i in 0..20 {
        let made = api
            .call(
                "POST",
                "alice",
                &comments(t),
                Some(&new_comment(&format!("c{i}"))),
            )
            .await;
        ids.push(made.body["id"].as_str().unwrap().to_owned());
    }
    // 1 message pin + 19 comment pins fill the thread
    for id in &ids[..19] {
        let done = api
            .call(
                "POST",
                "alice",
                &format!("{pins}/{id}"),
                Some(&json!({"pinned": true, "kind": "comment"})),
            )
            .await;
        assert_eq!(done.status, 200, "{}", done.body);
    }
    let over = api
        .call(
            "POST",
            "alice",
            &format!("{pins}/{}", ids[19]),
            Some(&json!({"pinned": true, "kind": "comment"})),
        )
        .await;
    assert_eq!((over.status, over.code()), (409, Some("pin_limit")));
    let listed = api.call("GET", "alice", &pins, None).await;
    let list = listed.body.as_array().unwrap();
    assert_eq!(list.len(), 20);
    assert_eq!(list[0]["kind"], "message");
    assert_eq!(list[1]["target"], ids[0].as_str());
    let off = api
        .call(
            "POST",
            "alice",
            &format!("{pins}/{}", ids[0]),
            Some(&json!({"pinned": false, "kind": "comment"})),
        )
        .await;
    assert_eq!(off.body["pinned"], false);
    let again = api
        .call(
            "POST",
            "alice",
            &format!("{pins}/{}", ids[19]),
            Some(&json!({"pinned": true, "kind": "comment"})),
        )
        .await;
    assert_eq!(again.status, 200);
    // a comment that is not there
    let ghost = api
        .call(
            "POST",
            "alice",
            &format!("{pins}/{}", uuid::Uuid::from_u128(7)),
            Some(&json!({"pinned": true, "kind": "comment"})),
        )
        .await;
    assert_eq!(ghost.status, 404);
}

#[tokio::test]
async fn each_change_is_one_event_with_ids_and_no_text() {
    let api = start().await;
    let t = api.thread(false).await;
    let secret = "SECRET-comment-words";
    let made = api
        .call("POST", "alice", &comments(t), Some(&new_comment(secret)))
        .await;
    let id = made.body["id"].as_str().unwrap().to_owned();
    api.call("POST", "alice", &comments(t), Some(&reply(&id, "a reply")))
        .await;
    api.call(
        "POST",
        "alice",
        &format!("{}/{id}/resolve", comments(t)),
        Some(&json!({"resolved": true})),
    )
    .await;
    api.call("DELETE", "alice", &format!("{}/{id}", comments(t)), None)
        .await;
    let events = orch_ports::ThreadStore::list_events_of_kind(
        &api.app.ports().store,
        t,
        orch_core::EventKind::CommentChanged,
        0,
        50,
    )
    .await
    .unwrap();
    let words: Vec<String> = events
        .iter()
        .map(|e| match &e.body {
            orch_core::EventBody::CommentChanged(d) => d.change.as_str().to_owned(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(words, ["created", "created", "resolved", "deleted"]);
    let log = serde_json::to_string(&events).unwrap();
    assert!(!log.contains(secret) && !log.contains("a reply"), "{log}");
    assert!(log.contains(&id));
    assert_eq!(events[0].actor.name, "alice@example.com");
}

#[tokio::test]
async fn no_text_is_echoed_in_a_problem() {
    let api = start().await;
    let t = api.thread(false).await;
    let secret = "SECRET-comment-words";
    let bad = api
        .call(
            "POST",
            "alice",
            &comments(t),
            Some(&json!({"anchor": {"messageId": "evt-1", "start": 4}, "text": secret})),
        )
        .await;
    assert_eq!(bad.status, 422);
    assert!(!bad.body.to_string().contains(secret), "{}", bad.body);
    let junk = api
        .call(
            "POST",
            "alice",
            &comments(t),
            Some(&json!({"text": secret, "anchor": 3})),
        )
        .await;
    assert_eq!(junk.status, 400);
    assert!(!junk.body.to_string().contains(secret), "{}", junk.body);
}

#[tokio::test]
async fn the_agents_a_thread_runs_comment_on_the_same_rows_and_nobody_else() {
    let api = start().await;
    let plain = api.thread(false).await;
    let note = |text: &str, parent| orch_app::NewComment {
        anchor: orch_core::CommentAnchor {
            message_id: "evt-1".to_owned(),
            start: None,
            end: None,
            file: None,
            place: None,
        },
        text: text.to_owned(),
        parent_id: parent,
    };
    // the agent the thread targets
    let theirs = api
        .app
        .agent_create_comment(plain, "coder", note("looks fine", None))
        .await
        .unwrap();
    assert_eq!(
        theirs.author,
        orch_core::Commenter::Agent("coder".to_owned())
    );
    assert!(
        api.app
            .agent_create_comment(plain, "intruder", note("hi", None))
            .await
            .is_err()
    );
    let listed = api.call("GET", "alice", &comments(plain), None).await;
    assert_eq!(listed.body["items"][0]["authorKind"], "agent");
    assert_eq!(listed.body["items"][0]["author"], "coder");
    // the agent answers in the person's thread of comments and may close it
    let mine = api
        .call(
            "POST",
            "alice",
            &comments(plain),
            Some(&new_comment("mine")),
        )
        .await;
    let mine_id: uuid::Uuid = mine.body["id"].as_str().unwrap().parse().unwrap();
    api.app
        .agent_create_comment(plain, "coder", note("done", Some(mine_id)))
        .await
        .unwrap();
    let closed = api
        .app
        .agent_resolve_comment(plain, "coder", mine_id, true)
        .await
        .unwrap();
    assert!(closed.resolved);
    let read = api
        .app
        .agent_list_comments(
            plain,
            "coder",
            None,
            Some(orch_ports::CommentState::Resolved),
        )
        .await
        .unwrap();
    assert_eq!(read.items.len(), 2);
    // the owner deletes an agent's comment
    let gone = api
        .call(
            "DELETE",
            "alice",
            &format!("{}/{}", comments(plain), theirs.id),
            None,
        )
        .await;
    assert!(matches!(gone.status, 200 | 204));
    // a team thread: its members by name, and not the agent it was started with
    let team = api.thread(true).await;
    api.app
        .agent_create_comment(team, "reviewer", note("seen", None))
        .await
        .unwrap();
    assert!(
        api.app
            .agent_create_comment(team, "coder", note("no", None))
            .await
            .is_err()
    );
}
