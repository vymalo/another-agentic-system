//! `memory/v1` against an agent over real HTTP: `forgetAll` for a deleted project (ADR 0139,
//! `docs/api/shared-projects-v1/memory.md`), and what it learned (`docs/api/memory-v1/lessons.md`). What the card must
//! offer, what the message says, and what counts as an answer.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Json, Router};
use jiff::Timestamp;
use orch_agent_a2a::{A2aAgentClient, A2aConfig};
use orch_cell::Cell;
use orch_core::{
    AgentId, IDENTITY_EXTENSION, IdentityGrant, MEMORY_EXTENSION, ProjectClaim, ProjectId,
    ProjectRole, ThreadId, UserId,
};
use orch_identity::{
    Expect, IdentityIssuer, IdentityKeys, PublicKeys, SigningKey, SubjectKey, verify,
};
use orch_ports::{
    AgentClient, AgentEndpoint, AgentError, AgentTransport, LessonAnswer, LessonCall, LessonPlace,
    LessonTier, PersonStamp, Wire,
};
use secrecy::SecretString;
use serde_json::{Value, json};

const ISSUER: &str = "http://orchestrator:8080";

struct Agent {
    extensions: Value,
    answer: Value,
    seen: Cell<Vec<(HeaderMap, Value)>>,
    base: Cell<String>,
}

async fn card(State(agent): State<Arc<Agent>>) -> Json<Value> {
    Json(json!({
        "name": "a", "description": "an agent", "version": "1.0.0",
        "supportedInterfaces": [{"url": agent.base.get(), "protocolBinding": "JSONRPC", "protocolVersion": "1.0"}],
        "capabilities": {"streaming": true, "extensions": agent.extensions},
        "defaultInputModes": ["text/plain"], "defaultOutputModes": ["text/plain"], "skills": []
    }))
}

async fn rpc(
    State(agent): State<Arc<Agent>>,
    headers: HeaderMap,
    Json(call): Json<Value>,
) -> Json<Value> {
    let id = call["id"].clone();
    agent.seen.with(|all| all.push((headers, call)));
    Json(json!({"jsonrpc": "2.0", "id": id, "result": {"task": agent.answer}}))
}

/// An agent on standard A2A.
fn a2a(card_url: String) -> AgentEndpoint {
    AgentEndpoint {
        id: AgentId::new("coder"),
        transport: AgentTransport::A2a {
            card_url,
            bearer: None,
            rpc_pin: None,
            wire: Wire::A2a,
        },
    }
}

/// An agent whose card lists `extensions` and which answers every message with `answer`.
async fn agent(extensions: Value, answer: Value) -> (Arc<Agent>, AgentEndpoint) {
    let agent = Arc::new(Agent {
        extensions,
        answer,
        seen: Cell::new(Vec::new()),
        base: Cell::new(String::new()),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    agent.base.with(|b| b.clone_from(&base));
    let app = Router::new()
        .route("/.well-known/agent-card.json", get(card))
        .route("/", post(rpc))
        .with_state(Arc::clone(&agent));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let endpoint = a2a(format!("{base}/.well-known/agent-card.json"));
    (agent, endpoint)
}

fn task(state: &str, data: Value) -> Value {
    json!({
        "id": "t", "contextId": "c", "status": {"state": state},
        "artifacts": [{"artifactId": "memory", "name": "memory", "parts": [{"data": data}]}]
    })
}

fn extensions(ops: Value, project: bool) -> Value {
    json!([
        {"uri": IDENTITY_EXTENSION, "params": {"project": project}},
        {"uri": MEMORY_EXTENSION, "params": {"ops": ops}},
    ])
}

fn issuer() -> Arc<IdentityIssuer> {
    Arc::new(
        IdentityIssuer::new(
            IdentityKeys::new(SigningKey::from_seed("k1", &[5; 32]).unwrap(), Vec::new()).unwrap(),
            SubjectKey::new(SecretString::from("test-only-subject-key-0123456789abcdef")).unwrap(),
            ISSUER,
            Duration::from_secs(300),
        )
        .unwrap(),
    )
}

async fn forget(
    issuer: Option<Arc<IdentityIssuer>>,
    ep: &AgentEndpoint,
) -> Result<Option<u64>, AgentError> {
    let client = client(issuer);
    client.forget_project(ep, &person(), &grant()).await
}

fn client(issuer: Option<Arc<IdentityIssuer>>) -> A2aAgentClient {
    A2aAgentClient::new(A2aConfig {
        use_system_proxy: false,
        identity: issuer,
        ..A2aConfig::default()
    })
    .unwrap()
}

fn person() -> PersonStamp {
    PersonStamp {
        thread: thread(),
        sub: "ada@example.test".to_owned(),
        device: None,
        kind: None,
    }
}

fn thread() -> ThreadId {
    ThreadId(uuid::Uuid::from_u128(9))
}

fn project() -> ProjectId {
    ProjectId(uuid::Uuid::from_u128(7))
}

fn grant() -> IdentityGrant {
    IdentityGrant::main(
        thread(),
        1,
        AgentId::new("coder"),
        UserId::new("ada@example.test"),
    )
    .with_project(Some(ProjectClaim {
        id: project(),
        role: ProjectRole::Owner,
        memory: None,
    }))
}

#[tokio::test]
async fn the_owner_has_an_agent_forget_a_project() {
    let (agent, ep) = agent(
        extensions(json!(["list", "forgetAll"]), true),
        task("TASK_STATE_COMPLETED", json!({"forgotten": 3})),
    )
    .await;
    assert_eq!(forget(Some(issuer()), &ep).await.unwrap(), Some(3));
    let seen = agent.seen.get();
    let [(headers, call)] = seen.as_slice() else {
        panic!("one call: {}", seen.len());
    };
    let activated: Vec<_> = headers
        .get_all("a2a-extensions")
        .iter()
        .flat_map(|header| header.to_str().unwrap().split(','))
        .map(str::trim)
        .collect();
    assert_eq!(activated, [MEMORY_EXTENSION, IDENTITY_EXTENSION]);
    let message = &call["params"]["message"];
    assert_eq!(
        message["metadata"][MEMORY_EXTENSION],
        json!({"op": "forgetAll", "place": {"kind": "project", "id": project()}})
    );
    // the agent learns who asks from the statement alone, made for this message
    let keys = PublicKeys::from_jwks(&issuer().jwks_json()).unwrap();
    let AgentTransport::A2a { card_url, .. } = &ep.transport else {
        panic!("not an A2A endpoint");
    };
    let claims = verify(
        &keys,
        message["metadata"][IDENTITY_EXTENSION]["assertion"]
            .as_str()
            .unwrap(),
        Expect {
            issuer: ISSUER,
            audience: card_url,
        },
        Timestamp::now(),
    )
    .unwrap();
    assert_eq!(claims.jti, message["messageId"].as_str().unwrap());
    let said = claims.project.unwrap();
    assert_eq!((said.id, said.role), (project(), ProjectRole::Owner));
    assert!(!call.to_string().contains("ada@example.test"));
}

#[tokio::test]
async fn an_agent_that_holds_nothing_of_a_project_is_sent_nothing() {
    let done = || task("TASK_STATE_COMPLETED", json!({"forgotten": 3}));
    for listed in [
        json!([]),
        // it never learned which project a message was for
        extensions(json!(["forgetAll"]), false),
        // it does not offer to forget
        extensions(json!(["list"]), true),
        extensions(Value::Null, true),
    ] {
        let (agent, ep) = agent(listed.clone(), done()).await;
        assert_eq!(forget(Some(issuer()), &ep).await.unwrap(), None, "{listed}");
        assert!(agent.seen.get().is_empty(), "{listed}");
    }
    // a deployment that signs no assertion never told an agent of a project
    let (agent, ep) = agent(extensions(json!(["forgetAll"]), true), done()).await;
    assert_eq!(forget(None, &ep).await.unwrap(), None);
    assert!(agent.seen.get().is_empty());
}

#[tokio::test]
async fn only_an_agent_that_says_how_much_it_forgot_has_forgotten() {
    for answer in [
        task("TASK_STATE_FAILED", json!({"forgotten": 3})),
        task("TASK_STATE_COMPLETED", json!({"forgotten": "all"})),
        task("TASK_STATE_COMPLETED", json!({"forgotten": -1})),
        task("TASK_STATE_COMPLETED", json!({"forgotten": 1.5})),
        task("TASK_STATE_COMPLETED", json!({})),
    ] {
        let (_agent, ep) = agent(extensions(json!(["forgetAll"]), true), answer.clone()).await;
        assert!(forget(Some(issuer()), &ep).await.is_err(), "{answer}");
    }
    // and one whose card cannot be read may hold some
    let gone = a2a("http://127.0.0.1:1/.well-known/agent-card.json".to_owned());
    assert!(forget(Some(issuer()), &gone).await.is_err());
}

const ALL: [&str; 4] = ["places", "list", "forget", "forgetAll"];

/// The card of an agent that calls itself `coder-1`.
fn learns(project: bool) -> Value {
    let mut listed = extensions(json!(ALL), project);
    listed[1]["params"]["agent"] = json!("coder-1");
    listed
}

/// What the agent of `card` that answers `data` says to `call`, and the request it was sent.
async fn asks(
    card: Value,
    call: LessonCall,
    data: Value,
) -> (Result<Option<LessonAnswer>, AgentError>, Option<Value>) {
    let grant = match call.place() {
        Some(LessonPlace::Project(_)) => grant(),
        _ => grant().with_project(None),
    };
    let (agent, ep) = agent(card, task("TASK_STATE_COMPLETED", data)).await;
    let answer = client(Some(issuer()))
        .lesson_call(&ep, &person(), &grant, call)
        .await;
    let sent = agent.seen.get();
    assert!(sent.len() <= 1, "one message");
    let request = sent
        .first()
        .map(|(_, call)| call["params"]["message"]["metadata"][MEMORY_EXTENSION].clone());
    (answer, request)
}

fn list(place: LessonPlace) -> LessonCall {
    LessonCall::List {
        place,
        search: None,
        cursor: None,
    }
}

fn entry() -> Value {
    json!({
        "id": "l-1", "tier": "shared", "rootCause": "helm waits", "remedy": "set a timeout",
        "rationale": "twice", "conversations": 2.0,
        "sources": [{"conversation": "c-1", "at": "2026-12-01T10:00:00Z"}],
        "created": "2026-12-01T10:00:00Z", "updated": "2026-12-02T10:00:00Z", "canForget": true
    })
}

#[tokio::test]
async fn an_agent_is_asked_what_it_learned() {
    let call = LessonCall::List {
        place: LessonPlace::Own,
        search: Some("helm".to_owned()),
        cursor: Some("n-1".to_owned()),
    };
    let data = json!({"entries": [entry()], "next": "n-2"});
    let (answer, request) = asks(learns(false), call, data).await;
    assert_eq!(
        request.unwrap(),
        json!({
            "op": "list", "place": {"kind": "agent", "id": "coder-1"},
            "search": "helm", "cursor": "n-1"
        })
    );
    let Some(LessonAnswer::Page { lessons, next }) = answer.unwrap() else {
        panic!("a page");
    };
    assert_eq!(next.as_deref(), Some("n-2"));
    let [lesson] = lessons.as_slice() else {
        panic!("one lesson");
    };
    assert_eq!(
        (lesson.tier, lesson.conversations, lesson.can_forget),
        (LessonTier::Shared, 2, true)
    );
    assert_eq!(lesson.sources[0].context, "c-1");
    assert_eq!(lesson.root_cause, "helm waits");
    assert!(
        !format!("{lesson:?}").contains("helm"),
        "its words are in no log"
    );

    let held = json!({"places": [
        {"place": {"kind": "person"}, "count": 3},
        {"place": {"kind": "agent", "id": "somebody-else"}, "count": 9},
        {"place": {"kind": "agent", "id": "coder-1"}, "count": 2},
    ]});
    let (answer, _) = asks(learns(false), LessonCall::Counts, held.clone()).await;
    let counts = |person, own| Some(LessonAnswer::Counts { person, own });
    assert_eq!(answer.unwrap(), counts(3, Some(2)));
    // the card does not say which place is its own
    let unnamed = extensions(json!(ALL), false);
    let (answer, _) = asks(unnamed.clone(), LessonCall::Counts, held).await;
    assert_eq!(answer.unwrap(), counts(3, None));
    let (answer, request) = asks(unnamed, list(LessonPlace::Own), json!({"entries": []})).await;
    assert_eq!((answer.unwrap(), request), (None, None));
}

#[tokio::test]
async fn an_agent_is_asked_to_forget_what_it_learned() {
    let place = LessonPlace::Project(project());
    let one = || LessonCall::Forget {
        place,
        id: "l-1".to_owned(),
    };
    let at = json!({"kind": "project", "id": project()});
    let (answer, request) = asks(learns(true), one(), json!({"forgotten": true})).await;
    assert_eq!(answer.unwrap(), Some(LessonAnswer::Forgotten(1)));
    assert_eq!(
        request.unwrap(),
        json!({"op": "forget", "place": at, "id": "l-1"})
    );
    let all = LessonCall::ForgetAll { place };
    let (answer, request) = asks(learns(true), all, json!({"forgotten": 4})).await;
    assert_eq!(answer.unwrap(), Some(LessonAnswer::Forgotten(4)));
    assert_eq!(request.unwrap(), json!({"op": "forgetAll", "place": at}));
    // an agent that never learned of a project is sent nothing
    let (answer, request) = asks(learns(false), one(), json!({"forgotten": true})).await;
    assert_eq!((answer.unwrap(), request), (None, None));
}

#[tokio::test]
async fn an_answer_that_is_not_the_contracts_is_no_answer() {
    let with = |member: &str, value: Value| {
        let mut entry = entry();
        entry[member] = value;
        json!({"entries": [entry]})
    };
    let too_many = vec![entry(); 101];
    for data in [
        json!({}),
        json!({"entries": [], "next": 3}),
        json!({ "entries": too_many }),
        with("tier", json!("mine")),
        with("updated", json!("yesterday")),
        with("canForget", Value::Null),
        with("conversations", json!(-1)),
    ] {
        let (answer, _) = asks(learns(false), list(LessonPlace::Person), data.clone()).await;
        let error = answer.unwrap_err().to_string();
        assert!(!error.contains("helm"), "{error}");
    }
    let forget = LessonCall::Forget {
        place: LessonPlace::Person,
        id: "l-1".to_owned(),
    };
    let (answer, _) = asks(learns(false), forget, json!({"forgotten": 1})).await;
    assert!(answer.is_err());
    let (answer, _) = asks(learns(false), LessonCall::Counts, json!({"places": [{}]})).await;
    assert!(answer.is_err());
}
