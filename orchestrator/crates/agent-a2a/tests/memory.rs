//! `forgetAll` of `memory/v1` for a deleted project (ADR 0139, `docs/api/shared-projects-v1/memory.md`), against an
//! agent over real HTTP: what the card must offer, what the message says, and what counts as an answer.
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
use orch_ports::{AgentClient, AgentEndpoint, AgentError, AgentTransport, PersonStamp, Wire};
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
    let client = A2aAgentClient::new(A2aConfig {
        use_system_proxy: false,
        identity: issuer,
        ..A2aConfig::default()
    })
    .unwrap();
    client.forget_project(ep, &person(), &grant()).await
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
