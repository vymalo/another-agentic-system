//! The person's signed prompt through the A2A adapter (`prompt-statement/v1`, ADR 0008), against an
//! in-process A2A agent over real HTTP: the entry `{user, binding}` is in the message metadata and
//! the URI is activated when the live card lists it and the message carries an envelope; an agent
//! that does not list it, or a message with no envelope, gets nothing. No signer is involved.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::time::Duration;

use futures::StreamExt;
use orch_agent_a2a::{A2aAgentClient, A2aConfig};
use orch_core::{PROMPT_STATEMENT_EXTENSION, SignedPrompt};
use orch_ports::{
    AgentClient, AgentEndpoint, AgentEnvelope, AgentStream, SendContent, SendRequest,
};
use orch_testsupport::{Call, FakeAgent, FakeAgentOptions};
use serde_json::{Value, json};

fn client() -> A2aAgentClient {
    A2aAgentClient::new(A2aConfig {
        use_system_proxy: false,
        ..A2aConfig::default()
    })
    .unwrap()
}

fn request(fake: &FakeAgent, signed_prompt: Option<SignedPrompt>) -> SendRequest {
    let ep: AgentEndpoint = fake.endpoint("coder", None);
    SendRequest {
        endpoint: ep,
        message_id: "msg-1".to_owned(),
        context_id: None,
        task_id: None,
        reference_task_ids: Vec::new(),
        content: SendContent::Text("go".to_owned()),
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
        signed_prompt,
        identity: None,
        person: None,
        model_relay: None,
    }
}

async fn drain(mut stream: AgentStream) -> Vec<AgentEnvelope> {
    let mut seen = Vec::new();
    loop {
        match tokio::time::timeout(Duration::from_secs(20), stream.next()).await {
            Ok(Some(item)) => seen.push(item.unwrap()),
            Ok(None) => return seen,
            Err(_) => panic!("the stream did not end"),
        }
    }
}

async fn send(fake: &FakeAgent, req: SendRequest) -> Call {
    drain(client().send_stream(req).await.unwrap()).await;
    fake.executions().pop().unwrap()
}

fn member(call: &Call, uri: &str) -> Option<Value> {
    call.message_metadata.as_ref()?.get(uri).cloned()
}

fn activated(call: &Call, uri: &str) -> bool {
    call.activates(uri) && call.message_extensions.iter().any(|e| e == uri)
}

fn listed() -> Vec<(String, Value)> {
    vec![(PROMPT_STATEMENT_EXTENSION.to_owned(), json!({}))]
}

async fn agent(card_extensions: Vec<(String, Value)>) -> FakeAgent {
    FakeAgent::spawn(FakeAgentOptions {
        card_extensions,
        ..FakeAgentOptions::default()
    })
    .await
}

fn signed() -> SignedPrompt {
    SignedPrompt::new("the-envelope".to_owned(), "the-binding".to_owned())
}

#[tokio::test]
async fn a_listed_card_gets_the_envelope_and_its_binding_and_the_activation() {
    let fake = agent(listed()).await;
    let call = send(&fake, request(&fake, Some(signed()))).await;
    assert_eq!(
        member(&call, PROMPT_STATEMENT_EXTENSION),
        Some(json!({"user": "the-envelope", "binding": "the-binding"}))
    );
    assert!(activated(&call, PROMPT_STATEMENT_EXTENSION));
}

#[tokio::test]
async fn an_envelope_without_a_binding_is_never_sent_alone() {
    let fake = agent(listed()).await;
    let mut only = signed();
    only.binding = None;
    let call = send(&fake, request(&fake, Some(only))).await;
    assert_eq!(member(&call, PROMPT_STATEMENT_EXTENSION), None);
    assert!(!call.activates(PROMPT_STATEMENT_EXTENSION));
}

#[tokio::test]
async fn a_card_that_does_not_list_the_uri_gets_nothing() {
    let fake = agent(Vec::new()).await;
    let call = send(&fake, request(&fake, Some(signed()))).await;
    assert_eq!(member(&call, PROMPT_STATEMENT_EXTENSION), None);
    assert!(!call.activates(PROMPT_STATEMENT_EXTENSION));
    assert!(
        call.message_extensions
            .iter()
            .all(|e| e != PROMPT_STATEMENT_EXTENSION)
    );
}

#[tokio::test]
async fn a_message_with_no_envelope_gets_nothing() {
    let fake = agent(listed()).await;
    let call = send(&fake, request(&fake, None)).await;
    assert_eq!(member(&call, PROMPT_STATEMENT_EXTENSION), None);
    assert!(!call.activates(PROMPT_STATEMENT_EXTENSION));
}
