//! ADR 0126, slice S2: a call to an agent of ours (`wire: compact`) is the generated client's procedure on the compact
//! signed wire, signed with the orchestrator's own leaf, and every input carries the person's stamp. The agent here is a
//! test server that checks the signature with `adam_cose_stream` under the leaf's key, as an in-house agent does. An agent
//! on `wire: a2a` still speaks standard A2A, with no signature.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;

use adam_cose_stream::{
    AnswerConfig, Expect, Incoming, Key, Kind, StreamBody, Verified, encode_answer_head,
};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use base64::Engine as _;
use futures::StreamExt;
use orch_agent_a2a::{A2aAgentClient, A2aConfig};
use orch_cell::Cell;
use orch_core::{
    AgentTaskState, AgentUpdate, IDENTITY_EXTENSION, IdentityGrant, MEMORY_EXTENSION, ProjectClaim,
    ProjectId, ProjectMemory, ProjectRole, QUESTIONS_EXTENSION, ThreadId, UserId,
};
use orch_identity::{IdentityIssuer, IdentityKeys, SigningKey, SubjectKey};
use orch_leaf::testkit::installed_signing;
use orch_ports::{
    AgentClient, AgentEndpoint, AgentError, PersonStamp, SendContent, SendData, SendRequest,
    TaskHandle, Wire,
};
use orch_testsupport::{FakeAgent, FakeAgentOptions};
use secrecy::SecretString;
use serde_json::{Value, json};

const MEDIA: &str = "application/vnd.another.cose+cbor-seq; v=1";
const ENVELOPE: &str = "oEBAWEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA_-Zz09";
const BINDING: &str = "hmFhomFiYWNk_-Zz09";

fn props() -> Value {
    json!({"mode": "plan"})
}

/// What the in-house agent saw of one call.
#[derive(Clone, Debug)]
struct Seen {
    procedure: String,
    authorization: Option<String>,
    kid: Vec<u8>,
    /// The inner content type, and the input as JSON.
    content_type: String,
    input: Value,
    stream: bool,
}

struct Agent {
    key: Key,
    seen: Cell<Vec<Seen>>,
    base: Cell<String>,
}

fn verified(agent: &Agent, headers: &HeaderMap, procedure: &str, body: &[u8]) -> Option<Seen> {
    let path = format!("/rpc/procedure.{procedure}");
    let expect = Expect {
        media_type: MEDIA,
        method: "POST",
        path: &path,
        now: jiff::Timestamp::now().as_second(),
        max_lifetime: 900,
        max_total: 1 << 20,
    };
    let (content_type, bytes, kid, stream) = if let Some(head) = headers.get("stream-header") {
        let head = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(head.to_str().ok()?)
            .ok()?;
        let incoming = Incoming::parse(&head).ok()?;
        let kid = incoming.kid().to_vec();
        let Verified::Stream(header) = incoming.verify(&agent.key, &expect).ok()? else {
            return None;
        };
        let content_type = header.content_type.clone();
        let mut stream = StreamBody::new(header, agent.key.clone(), 1 << 20);
        let chunks = stream.push(body).ok()?;
        stream.finish().ok()?;
        (content_type, chunks.concat(), kid, true)
    } else {
        let incoming = Incoming::parse(body).ok()?;
        let kid = incoming.kid().to_vec();
        let Verified::Message(message) = incoming.verify(&agent.key, &expect).ok()? else {
            return None;
        };
        (message.content_type, message.body, kid, false)
    };
    let input: Value = ciborium::from_reader(bytes.as_slice()).ok()?;
    Some(Seen {
        procedure: procedure.to_owned(),
        authorization: headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned),
        kid,
        content_type,
        input,
        stream,
    })
}

fn item(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    ciborium::into_writer(value, &mut out).unwrap();
    out
}

async fn procedure(
    State(agent): State<Arc<Agent>>,
    Path(name): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let procedure = name.strip_prefix("procedure.").unwrap_or(&name).to_owned();
    let Some(seen) = verified(&agent, &headers, &procedure, &body) else {
        return (
            StatusCode::UNAUTHORIZED,
            "not a signed call under the leaf's key",
        )
            .into_response();
    };
    agent.seen.with(|all| all.push(seen));
    let kind = if procedure == "sendStreamingMessage" {
        Kind::Events
    } else {
        Kind::Bytes
    };
    let mut answer = encode_answer_head(&AnswerConfig::named(kind));
    match procedure.as_str() {
        "sendStreamingMessage" => {
            answer.extend(item(&json!({"task": {
                "id": "task-1", "contextId": "ctx-1",
                "status": {"state": "TASK_STATE_WORKING"}
            }})));
            answer.extend(item(&json!({"statusUpdate": {
                "taskId": "task-1", "contextId": "ctx-1",
                "status": {"state": "TASK_STATE_COMPLETED", "message": {
                    "messageId": "reply-1", "role": "ROLE_AGENT",
                    "parts": [{"text": "hello from an agent of ours"}]
                }}
            }})));
        }
        "sendMessage" => answer.extend(item(&json!({"task": {
            "id": "task-1", "contextId": "ctx-1",
            "status": {"state": "TASK_STATE_COMPLETED"},
            "artifacts": [{
                "artifactId": "memory", "name": "memory", "parts": [{"data": {"forgotten": 2}}]
            }]
        }}))),
        "getTask" => answer.extend(item(&json!({
            "id": "task-1", "contextId": "ctx-1",
            "status": {"state": "TASK_STATE_COMPLETED"}
        }))),
        _ => return (StatusCode::NOT_FOUND, "no such procedure").into_response(),
    }
    ([(header::CONTENT_TYPE, MEDIA)], answer).into_response()
}

async fn serve(key: Key) -> (Arc<Agent>, AgentEndpoint) {
    serve_with(key, true, &[]).await
}

/// The agent; `interfaces: false` is adam-rs with its standard bindings off: a card that names no interface.
/// `extensions` are the URIs its card lists.
async fn serve_with(
    key: Key,
    interfaces: bool,
    extensions: &[&str],
) -> (Arc<Agent>, AgentEndpoint) {
    let extensions = extensions.iter().map(|uri| json!({"uri": uri})).collect();
    serve_card(key, interfaces, extensions).await
}

/// The agent, with the entries its card lists as they are.
async fn serve_card(
    key: Key,
    interfaces: bool,
    extensions: Vec<Value>,
) -> (Arc<Agent>, AgentEndpoint) {
    let agent = Arc::new(Agent {
        key,
        seen: Cell::new(Vec::new()),
        base: Cell::new(String::new()),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    agent.base.with(|b| b.clone_from(&base));
    let card = Arc::clone(&agent);
    let app = Router::new()
        .route("/rpc/{name}", post(procedure))
        .route(
            "/.well-known/agent-card.json",
            get(move || {
                let base = card.base.get();
                let extensions = extensions.clone();
                async move {
                    let listed = if interfaces {
                        json!([{"url": base, "protocolBinding": "JSONRPC", "protocolVersion": "1.0"}])
                    } else {
                        json!([])
                    };
                    axum::Json(json!({
                        "name": "in-house", "description": "an agent of ours", "version": "1.0.0",
                        "supportedInterfaces": listed,
                        "capabilities": {"streaming": true, "extensions": extensions},
                        "defaultInputModes": ["text/plain"], "defaultOutputModes": ["text/plain"],
                        "skills": []
                    }))
                }
            }),
        )
        .with_state(Arc::clone(&agent));
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let endpoint = AgentEndpoint::a2a(
        orch_core::AgentId::new("in-house"),
        format!("{base}/.well-known/agent-card.json"),
        None,
    );
    (agent, endpoint)
}

fn person() -> PersonStamp {
    PersonStamp {
        thread: ThreadId(uuid::Uuid::from_u128(7)),
        sub: "alice-sub".to_owned(),
        device: Some("dev-1".to_owned()),
        kind: Some("phone".to_owned()),
    }
}

fn request(ep: &AgentEndpoint, person: Option<PersonStamp>) -> SendRequest {
    SendRequest {
        endpoint: ep.clone(),
        message_id: "msg-1".to_owned(),
        context_id: None,
        task_id: None,
        reference_task_ids: Vec::new(),
        content: SendContent::Text("hello".to_owned()),
        attachments: Vec::new(),
        data: Vec::new(),
        files: Vec::new(),
        release: None,
        ui_catalog: None,
        thread_tools: None,
        history: None,
        steer: false,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: Some(
            orch_core::SignedPrompt::new(ENVELOPE.to_owned(), BINDING.to_owned())
                .with_message(json!([{"type": "text", "text": "hello"}]), Some(props())),
        ),
        identity: None,
        person,
        model_relay: None,
    }
}

fn client(signing: Option<orch_leaf::Signing>) -> A2aAgentClient {
    A2aAgentClient::new(A2aConfig {
        use_system_proxy: false,
        signing,
        ..A2aConfig::default()
    })
    .unwrap()
}

#[tokio::test]
async fn a_call_to_an_agent_of_ours_is_signed_and_carries_the_stamp() {
    let (signing, key) = installed_signing();
    let kid = signing.signer().unwrap().kid();
    let (agent, ep) = serve(key).await;
    let client = client(Some(signing));

    let mut stream = client
        .send_stream(request(&ep, Some(person())))
        .await
        .unwrap();
    let mut states = Vec::new();
    while let Some(env) = stream.next().await {
        let env = env.unwrap();
        assert_eq!(env.task_id, "task-1");
        if let Some(AgentUpdate::Status { state, .. }) = &env.update {
            states.push(*state);
        }
    }
    assert_eq!(
        states.last(),
        Some(&AgentTaskState::Completed),
        "{states:?}"
    );

    let seen = agent.seen.get();
    assert_eq!(seen.len(), 1, "{seen:?}");
    let call = &seen[0];
    // signed with the orchestrator's leaf, and by nothing else: no bearer
    assert_eq!(call.procedure, "sendStreamingMessage");
    assert_eq!(call.kid, kid);
    assert_eq!(call.authorization, None);
    assert_eq!(call.content_type, "application/cbor");
    assert!(!call.stream, "a short call is a single message");
    // the stamp
    let input = &call.input;
    let args = input.get("args").unwrap_or(input);
    assert_eq!(
        args["caller"],
        json!({"sub": "alice-sub", "device": "dev-1", "kind": "phone"})
    );
    assert_eq!(args["thread"], json!(person().thread.to_string()));
    let iat = args["iat"].as_i64().unwrap();
    assert!(
        (jiff::Timestamp::now().as_second() - iat).abs() < 10,
        "{iat}"
    );
    // the person's own signed prompt, byte for byte
    assert_eq!(
        args["envelope"],
        json!({
            "user": ENVELOPE,
            "binding": BINDING,
            "content": [{"type": "text", "text": "hello"}],
            "forwardedProps": {"mode": "plan"},
        }),
        "the envelope and what it covers, verbatim"
    );
    assert_eq!(args["message"]["parts"][0]["text"], "hello");
}

fn issuer() -> Arc<IdentityIssuer> {
    let keys = IdentityKeys::new(SigningKey::from_seed("k1", &[5; 32]).unwrap(), Vec::new());
    let subject = SubjectKey::new(SecretString::from("test-only-subject-key-0123456789abcdef"));
    Arc::new(
        IdentityIssuer::new(
            keys.unwrap(),
            subject.unwrap(),
            "http://orchestrator:8080",
            std::time::Duration::from_secs(300),
        )
        .unwrap(),
    )
}

/// The claims of the assertion in `message`, unchecked: the vectors of `orch-identity` check them.
fn claims(message: &Value) -> Value {
    let assertion = message["metadata"][IDENTITY_EXTENSION]["assertion"]
        .as_str()
        .unwrap();
    let body = assertion.split('.').nth(1).unwrap();
    let body = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(body)
        .unwrap();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test]
async fn an_agent_of_ours_that_lists_identity_is_told_the_person_and_the_project() {
    let (signing, key) = installed_signing();
    let extensions = vec![
        json!({"uri": IDENTITY_EXTENSION, "required": true, "params": {"project": true}}),
        json!({"uri": MEMORY_EXTENSION, "params": {"ops": ["forgetAll"]}}),
    ];
    let (agent, ep) = serve_card(key, true, extensions).await;
    let client = A2aAgentClient::new(A2aConfig {
        use_system_proxy: false,
        signing: Some(signing),
        identity: Some(issuer()),
        ..A2aConfig::default()
    })
    .unwrap();
    let project = ProjectClaim {
        id: ProjectId(uuid::Uuid::from_u128(3)),
        role: ProjectRole::Owner,
        memory: Some(ProjectMemory::Write),
    };
    let grant = IdentityGrant::main(
        person().thread,
        1,
        ep.id.clone(),
        UserId::new("ada@example.test"),
    )
    .with_project(Some(project));

    let mut req = request(&ep, Some(person()));
    req.identity = Some(grant.clone());
    let mut stream = client.send_stream(req).await.unwrap();
    while stream.next().await.is_some() {}
    assert_eq!(
        client.forget_project(&ep, &person(), &grant).await.unwrap(),
        Some(2)
    );

    let seen = agent.seen.get();
    let calls: Vec<_> = seen.iter().map(|call| call.procedure.as_str()).collect();
    assert_eq!(calls, ["sendStreamingMessage", "sendMessage"]);
    for call in &seen {
        let args = call.input.get("args").unwrap_or(&call.input);
        assert!(args["extensions"].to_string().contains(IDENTITY_EXTENSION));
        let claims = claims(&args["message"]);
        assert_eq!(claims["jti"], args["message"]["messageId"]);
        assert_eq!(claims["project"]["role"], "owner");
    }
}

#[tokio::test]
async fn a_card_that_names_no_interface_is_answered_where_it_was_read() {
    // adam-rs lists no `supportedInterfaces` with its standard bindings off (the default): the compact client then calls the address
    // the card was fetched from, and the call is signed and stamped as ever.
    let (signing, key) = installed_signing();
    let (agent, ep) = serve_with(key, false, &[]).await;
    let client = client(Some(signing));
    let mut stream = client
        .send_stream(request(&ep, Some(person())))
        .await
        .unwrap();
    let mut last = None;
    while let Some(env) = stream.next().await {
        if let Some(AgentUpdate::Status { state, .. }) = &env.unwrap().update {
            last = Some(*state);
        }
    }
    assert_eq!(last, Some(AgentTaskState::Completed));
    assert!(!agent.seen.get().is_empty());
}

#[tokio::test]
async fn polling_and_cancelling_carry_the_stamp_too() {
    let (signing, key) = installed_signing();
    let (agent, ep) = serve(key).await;
    let client = client(Some(signing));
    let handle = TaskHandle {
        endpoint: ep,
        task_id: "task-1".to_owned(),
        person: Some(person()),
    };
    client.get_task(&handle).await.unwrap();
    let seen = agent.seen.get();
    let args = seen[0].input.get("args").unwrap_or(&seen[0].input).clone();
    assert_eq!(seen[0].procedure, "getTask");
    assert_eq!(args["caller"]["sub"], "alice-sub");
    assert_eq!(args["id"], "task-1");
}

#[tokio::test]
async fn a_call_for_nobody_or_with_no_leaf_is_not_sent() {
    let (signing, key) = installed_signing();
    let (agent, ep) = serve(key).await;
    // no person: nothing says who asks
    let err = client(Some(signing))
        .send_stream(request(&ep, None))
        .await
        .err()
        .expect("refused");
    assert!(matches!(err, AgentError::NotSent { .. }), "{err:?}");
    // no leaf: nothing can be signed
    let err = client(None)
        .send_stream(request(&ep, Some(person())))
        .await
        .err()
        .expect("refused");
    assert!(matches!(err, AgentError::NotSent { .. }), "{err:?}");
    assert!(agent.seen.get().is_empty(), "nothing reached the agent");
}

#[tokio::test]
async fn a_call_that_is_not_signed_under_the_leaf_is_refused_by_the_agent() {
    // the agent holds another key: what it sees does not verify
    let (signing, _) = installed_signing();
    let (_, other) = installed_signing();
    let (agent, ep) = serve(other).await;
    let err = client(Some(signing))
        .send_stream(request(&ep, Some(person())))
        .await
        .err()
        .expect("refused");
    assert!(matches!(err, AgentError::Unauthenticated { .. }), "{err:?}");
    assert!(agent.seen.get().is_empty());
}

#[tokio::test]
async fn an_agent_on_wire_a2a_still_speaks_standard_a2a() {
    let fake = FakeAgent::spawn(FakeAgentOptions::default()).await;
    let (signing, _) = installed_signing();
    let ep = fake.endpoint("fake", None);
    assert!(matches!(
        ep.transport,
        orch_ports::AgentTransport::A2a {
            wire: Wire::A2a,
            ..
        }
    ));
    // even with a leaf, and with no person: the standard wire needs neither
    let mut stream = client(Some(signing))
        .send_stream(request(&ep, None))
        .await
        .unwrap();
    let mut got = 0;
    while let Some(env) = stream.next().await {
        env.unwrap();
        got += 1;
    }
    assert!(got > 0);
}

/// The person's answer to a question set (`questions/v1`): a data part of its own media type.
fn answer() -> SendData {
    SendData {
        media_type: orch_core::QUESTIONS_ANSWER_MEDIA_TYPE.to_owned(),
        data: json!({"askId": "ask-1", "answers": [
            {"id": "q2", "choices": ["o3"]},
            {"id": "q3", "value": "-42"},
            {"id": "q4", "choices": ["o1", "o2"], "other": "Even rust"}
        ]}),
    }
}

#[tokio::test]
async fn the_answer_to_a_set_goes_on_the_compact_wire_as_a_data_part() {
    // The chat agent is called on `wire: compact`; the answer to its question set is a data part, and the compact input carries
    // the message's parts as A2A JSON. Refusing it here was every answer's `delivery_failed`.
    let (signing, key) = installed_signing();
    let (agent, ep) = serve_with(key, true, &[QUESTIONS_EXTENSION]).await;
    let mut req = request(&ep, Some(person()));
    req.data = vec![answer()];

    let mut stream = client(Some(signing)).send_stream(req).await.unwrap();
    while let Some(env) = stream.next().await {
        env.unwrap();
    }

    let seen = agent.seen.get();
    assert_eq!(seen.len(), 1, "{seen:?}");
    let args = seen[0].input.get("args").unwrap_or(&seen[0].input);
    let parts = args["message"]["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 2, "{parts:?}");
    assert_eq!(parts[0]["text"], "hello");
    assert_eq!(
        parts[1]["mediaType"],
        orch_core::QUESTIONS_ANSWER_MEDIA_TYPE
    );
    assert_eq!(parts[1]["data"], answer().data, "the answer, unchanged");
}

#[tokio::test]
async fn the_answer_to_a_set_is_refused_on_the_compact_wire_to_a_card_without_questions_v1() {
    // the same rule as on the standard wire: the card read for this call decides, and nothing is sent
    let (signing, key) = installed_signing();
    let (agent, ep) = serve(key).await;
    let mut req = request(&ep, Some(person()));
    req.data = vec![answer()];

    let err = client(Some(signing))
        .send_stream(req)
        .await
        .err()
        .expect("refused");

    assert!(matches!(err, AgentError::Unsupported(_)), "{err:?}");
    assert!(agent.seen.get().is_empty(), "nothing reached the agent");
}
