//! The person's identity through the A2A adapter (`identity/v1`, ADR 0064, ADR 0008), against an
//! in-process A2A agent over real HTTP: the assertion is signed when a message is sent, only to an
//! agent whose live card lists the extension, for the thread and the message the request names, and
//! it is in the message and nowhere else.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use jiff::Timestamp;
use orch_agent_a2a::{A2aAgentClient, A2aConfig};
use orch_core::{
    AgentId, IDENTITY_EXTENSION, IdentityGrant, LinkClaim, ThreadId, ToolsGrant, UserId,
};
use orch_identity::{
    Expect, IdentityIssuer, IdentityKeys, PublicKeys, SigningKey, SubjectKey, verify,
};
use orch_ports::{AgentClient, AgentStream, AgentTransport, SendContent, SendRequest};
use orch_testsupport::{Call, FakeAgent, FakeAgentOptions};
use secrecy::SecretString;
use serde_json::{Value, json};

const ISSUER: &str = "http://orchestrator:8080";
const OWNER: &str = "ada@example.test";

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

fn client(issuer: Option<Arc<IdentityIssuer>>) -> A2aAgentClient {
    A2aAgentClient::new(A2aConfig {
        use_system_proxy: false,
        identity: issuer,
        ..A2aConfig::default()
    })
    .unwrap()
}

/// An agent whose card lists `identity/v1` with `params`, or nothing.
async fn agent(params: Option<Value>) -> FakeAgent {
    FakeAgent::spawn(FakeAgentOptions {
        card_extensions: params
            .map(|p| vec![(IDENTITY_EXTENSION.to_owned(), p)])
            .unwrap_or_default(),
        ..FakeAgentOptions::default()
    })
    .await
}

fn thread() -> ThreadId {
    ThreadId(uuid::Uuid::from_u128(
        0x0192_7a4e_3b00_7000_8000_0000_0000_0001,
    ))
}

fn grant() -> IdentityGrant {
    IdentityGrant::main(thread(), 3, AgentId::new("coder"), UserId::new(OWNER)).with_github(Some(
        LinkClaim::Linked {
            id: 583_231,
            login: "octocat".to_owned(),
        },
    ))
}

async fn drain(mut stream: AgentStream) {
    loop {
        match tokio::time::timeout(Duration::from_secs(20), stream.next()).await {
            Ok(Some(item)) => {
                item.unwrap();
            }
            Ok(None) => return,
            Err(_) => panic!("the stream did not end"),
        }
    }
}

fn request(fake: &FakeAgent, message_id: &str, identity: Option<IdentityGrant>) -> SendRequest {
    SendRequest {
        endpoint: fake.endpoint("coder", None),
        message_id: message_id.to_owned(),
        context_id: Some(format!("ctx-{message_id}")),
        task_id: None,
        reference_task_ids: Vec::new(),
        content: SendContent::Text("echo hi".to_owned()),
        attachments: Vec::new(),
        data: Vec::new(),
        files: Vec::new(),
        release: None,
        ui_catalog: None,
        thread_tools: Some(ToolsGrant::main(thread(), 3, AgentId::new("coder"))),
        history: None,
        steer: false,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        identity,
        person: None,
        model_relay: None,
    }
}

fn card_url(req: &SendRequest) -> String {
    match &req.endpoint.transport {
        AgentTransport::A2a { card_url, .. } => card_url.clone(),
        other => panic!("not an A2A endpoint: {other:?}"),
    }
}

async fn send(client: &A2aAgentClient, fake: &FakeAgent, req: SendRequest) -> Call {
    drain(client.send_stream(req).await.unwrap()).await;
    fake.executions().pop().unwrap()
}

fn identity_of(call: &Call) -> Option<Value> {
    call.message_metadata
        .as_ref()
        .and_then(|m| m.get(IDENTITY_EXTENSION))
        .cloned()
}

#[tokio::test]
async fn a_card_that_lists_the_extension_gets_an_assertion_for_this_message() {
    let fake = agent(Some(json!({"claims": ["github"]}))).await;
    let client = client(Some(issuer()));
    let req = request(&fake, "msg-1", Some(grant()));
    let audience = card_url(&req);
    let call = send(&client, &fake, req).await;

    let identity = identity_of(&call).expect("an assertion");
    assert_eq!(identity.as_object().unwrap().len(), 2, "{identity}");
    let token = identity["assertion"].as_str().unwrap();
    // the agent reads it as the contract says: against the JWKS, with its own configuration
    let keys = PublicKeys::from_jwks(&issuer().jwks_json()).unwrap();
    let claims = verify(
        &keys,
        token,
        Expect {
            issuer: ISSUER,
            audience: &audience,
        },
        Timestamp::now(),
    )
    .unwrap();
    assert_eq!(claims.jti, "msg-1");
    assert_eq!(claims.thr, thread().to_string());
    assert_eq!(claims.job, 3);
    assert!(
        claims.links.is_some(),
        "the card asked for the github claim"
    );
    assert_eq!(
        identity["expiresAt"].as_str().unwrap(),
        Timestamp::from_second(claims.exp).unwrap().to_string()
    );
    // the pseudonym, never the person
    assert_ne!(claims.sub, OWNER);
    // the extension is activated in the header and in the message
    assert!(call.activates(IDENTITY_EXTENSION), "{call:?}");
    assert!(
        call.message_extensions
            .iter()
            .any(|u| u == IDENTITY_EXTENSION),
        "{call:?}"
    );
    // and the assertion is nowhere else: not in the words, not in another member
    assert!(!call.text.contains(token));
    let metadata = call.message_metadata.as_ref().unwrap();
    for (key, value) in metadata.as_object().unwrap() {
        if key != IDENTITY_EXTENSION {
            assert!(!value.to_string().contains(token), "{key}");
        }
    }
}

#[tokio::test]
async fn a_card_that_does_not_list_the_extension_gets_no_assertion() {
    let fake = agent(None).await;
    let client = client(Some(issuer()));
    let call = send(&client, &fake, request(&fake, "msg-1", Some(grant()))).await;
    assert!(identity_of(&call).is_none());
    assert!(!call.activates(IDENTITY_EXTENSION), "{call:?}");
    assert!(
        !call
            .message_extensions
            .iter()
            .any(|u| u == IDENTITY_EXTENSION)
    );
}

#[tokio::test]
async fn a_card_that_lists_it_badly_gets_the_plain_message() {
    let fake = agent(Some(json!({"claims": ["gitlab"]}))).await;
    let client = client(Some(issuer()));
    let call = send(&client, &fake, request(&fake, "msg-1", Some(grant()))).await;
    assert!(identity_of(&call).is_none());
    assert!(!call.activates(IDENTITY_EXTENSION), "{call:?}");
}

#[tokio::test]
async fn an_adapter_without_a_key_sends_the_plain_message_to_a_card_that_does_not_require_it() {
    let fake = agent(Some(json!({}))).await;
    let client = client(None);
    let call = send(&client, &fake, request(&fake, "msg-1", Some(grant()))).await;
    assert!(identity_of(&call).is_none());
    assert!(!call.activates(IDENTITY_EXTENSION), "{call:?}");
}

#[tokio::test]
async fn a_card_that_does_not_ask_for_the_claim_gets_the_pseudonym_only() {
    let fake = agent(Some(json!({}))).await;
    let client = client(Some(issuer()));
    let req = request(&fake, "msg-1", Some(grant()));
    let audience = card_url(&req);
    let call = send(&client, &fake, req).await;
    let token = identity_of(&call).unwrap()["assertion"]
        .as_str()
        .unwrap()
        .to_owned();
    let keys = PublicKeys::from_jwks(&issuer().jwks_json()).unwrap();
    let claims = verify(
        &keys,
        &token,
        Expect {
            issuer: ISSUER,
            audience: &audience,
        },
        Timestamp::now(),
    )
    .unwrap();
    assert!(claims.links.is_none());
}

#[tokio::test]
async fn the_verifier_is_told_nothing_of_the_person() {
    let fake = agent(Some(json!({}))).await;
    let client = client(Some(issuer()));
    let mut req = request(&fake, "msg-1", None);
    req.thread_tools = None;
    let call = send(&client, &fake, req).await;
    assert!(identity_of(&call).is_none());
}
