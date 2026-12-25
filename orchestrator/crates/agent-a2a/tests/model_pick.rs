//! The model and the reasoning effort of a message through the A2A adapter (`model-pick/v1` and
//! adam's `reasoning/v1`, ADR 0086, ADR 0008), against an in-process A2A agent over real HTTP: the
//! pick is in the message metadata under each extension's URI and the URI is activated, only for an
//! agent whose live card offers it and only when the message names it; a pick the card does not
//! offer is sent **nothing** (it fails closed, unlike a locale); a message that names none activates
//! nothing and carries no member.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::time::Duration;

use futures::StreamExt;
use orch_agent_a2a::{A2aAgentClient, A2aConfig};
use orch_core::{
    Classify, ErrorClass, MODEL_PICK_EXTENSION, ModelId, ModelPick, REASONING_EXTENSION,
    ReasoningEffort,
};
use orch_ports::{
    AgentClient, AgentEndpoint, AgentEnvelope, AgentError, AgentStream, SendContent, SendRequest,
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

fn both() -> Vec<(String, Value)> {
    vec![
        (
            MODEL_PICK_EXTENSION.to_owned(),
            json!({"choices": [{"id": "fast", "label": "Fast"}, {"id": "deep", "label": "Deep"}], "default": "fast"}),
        ),
        (
            REASONING_EXTENSION.to_owned(),
            json!({"efforts": ["low", "high"], "default": "low"}),
        ),
    ]
}

async fn agent(card_extensions: Vec<(String, Value)>) -> FakeAgent {
    FakeAgent::spawn(FakeAgentOptions {
        card_extensions,
        ..FakeAgentOptions::default()
    })
    .await
}

fn request(fake: &FakeAgent, pick: Option<ModelPick>) -> SendRequest {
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
        pick,
        signed_prompt: None,
        identity: None,
        person: None,
        model_relay: None,
    }
}

fn deep_high() -> ModelPick {
    ModelPick {
        model: Some(ModelId::parse("deep").unwrap()),
        reasoning_effort: Some(ReasoningEffort::High),
        limit: None,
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

#[tokio::test]
async fn the_card_is_read_with_its_choices_and_levels() {
    let fake = agent(both()).await;
    let card = client()
        .read_card(&fake.endpoint("coder", None))
        .await
        .unwrap();
    assert_eq!(card.pick.model.offer().unwrap().ids(), ["fast", "deep"]);
    assert_eq!(
        card.pick.effort.offer().unwrap().efforts,
        [ReasoningEffort::Low, ReasoningEffort::High]
    );
}

#[tokio::test]
async fn a_pick_the_card_offers_arrives_in_the_metadata_and_each_uri_is_activated() {
    let fake = agent(both()).await;
    let call = send(&fake, request(&fake, Some(deep_high()))).await;
    assert_eq!(
        member(&call, MODEL_PICK_EXTENSION),
        Some(json!({"model": "deep"}))
    );
    assert_eq!(
        member(&call, REASONING_EXTENSION),
        Some(json!({"effort": "high"}))
    );
    assert!(
        activated(&call, MODEL_PICK_EXTENSION),
        "{:?}",
        call.extensions_header
    );
    assert!(
        activated(&call, REASONING_EXTENSION),
        "{:?}",
        call.extensions_header
    );
}

#[tokio::test]
async fn an_effort_alone_activates_only_the_reasoning_extension() {
    let fake = agent(both()).await;
    let call = send(
        &fake,
        request(&fake, Some(ModelPick::effort(ReasoningEffort::Low))),
    )
    .await;
    assert_eq!(
        member(&call, REASONING_EXTENSION),
        Some(json!({"effort": "low"}))
    );
    assert_eq!(member(&call, MODEL_PICK_EXTENSION), None);
    assert!(!call.activates(MODEL_PICK_EXTENSION));
}

#[tokio::test]
async fn a_message_that_names_no_pick_activates_nothing_and_carries_no_member() {
    let fake = agent(both()).await;
    let call = send(&fake, request(&fake, None)).await;
    for uri in [MODEL_PICK_EXTENSION, REASONING_EXTENSION] {
        assert_eq!(member(&call, uri), None, "{uri}");
        assert!(!call.activates(uri), "{uri}");
        assert!(call.message_extensions.iter().all(|e| e != uri), "{uri}");
    }
}

#[tokio::test]
async fn a_pick_the_card_does_not_offer_is_never_sent() {
    let fake = agent(both()).await;
    for pick in [
        ModelPick::model("huge").unwrap(),
        ModelPick::effort(ReasoningEffort::Max),
    ] {
        let error = client()
            .send_stream(request(&fake, Some(pick)))
            .await
            .map(|_| ())
            .unwrap_err();
        assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
        assert_eq!(error.class(), ErrorClass::Unsupported, "never retried");
    }
    assert!(fake.executions().is_empty(), "nothing reached the agent");
}

/// The card never lists a person's own name. The agent takes it, so it is sent; the owner was checked before.
#[tokio::test]
async fn an_own_model_name_is_sent_though_the_card_does_not_list_it() {
    let fake = agent(both()).await;
    let call = send(
        &fake,
        request(&fake, Some(ModelPick::model("own.openai.gpt-5").unwrap())),
    )
    .await;
    assert_eq!(
        member(&call, MODEL_PICK_EXTENSION),
        Some(json!({"model": "own.openai.gpt-5"}))
    );
    assert!(activated(&call, MODEL_PICK_EXTENSION));
}

#[tokio::test]
async fn an_agent_that_lists_neither_refuses_a_pick_and_is_sent_nothing() {
    let fake = agent(Vec::new()).await;
    let error = client()
        .send_stream(request(&fake, Some(deep_high())))
        .await
        .map(|_| ())
        .unwrap_err();
    assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
    assert!(fake.executions().is_empty());
    // and the plain message it has always taken still goes
    let call = send(&fake, request(&fake, None)).await;
    assert_eq!(member(&call, MODEL_PICK_EXTENSION), None);
}

fn deepseek_card(with_reasoning: bool) -> Vec<(String, Value)> {
    let mut extensions = vec![(
        MODEL_PICK_EXTENSION.to_owned(),
        json!({"choices": [
            {"id": "deepseek", "efforts": ["none", "low", "high", "max"]},
            {"id": "qwen"}
        ]}),
    )];
    if with_reasoning {
        extensions.push((REASONING_EXTENSION.to_owned(), json!({"efforts": []})));
    }
    extensions
}

fn pick_of(model: Option<&str>, level: ReasoningEffort) -> ModelPick {
    ModelPick {
        model: model.map(|m| ModelId::parse(m).unwrap()),
        reasoning_effort: Some(level),
        limit: None,
    }
}

#[tokio::test]
async fn a_picked_models_level_is_activated_and_carried_when_the_agents_own_list_is_empty() {
    let fake = agent(deepseek_card(true)).await;
    let call = send(
        &fake,
        request(
            &fake,
            Some(pick_of(Some("deepseek"), ReasoningEffort::Disabled)),
        ),
    )
    .await;
    assert_eq!(
        member(&call, REASONING_EXTENSION),
        Some(json!({"effort": "none"}))
    );
    assert_eq!(
        member(&call, MODEL_PICK_EXTENSION),
        Some(json!({"model": "deepseek"}))
    );
    assert!(
        activated(&call, REASONING_EXTENSION),
        "{:?}",
        call.extensions_header
    );
}

#[tokio::test]
async fn a_level_the_card_cannot_deliver_or_does_not_offer_is_refused_and_nothing_is_sent() {
    let listed = agent(deepseek_card(true)).await;
    let unlisted = agent(deepseek_card(false)).await;
    for (fake, pick) in [
        (&listed, pick_of(Some("deepseek"), ReasoningEffort::Medium)),
        (&listed, pick_of(Some("qwen"), ReasoningEffort::Low)),
        (&listed, pick_of(None, ReasoningEffort::Low)),
        // the card does not list reasoning/v1: the level could not travel
        (
            &unlisted,
            pick_of(Some("deepseek"), ReasoningEffort::Disabled),
        ),
    ] {
        let error = client()
            .send_stream(request(fake, Some(pick)))
            .await
            .map(|_| ())
            .unwrap_err();
        assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
    }
    assert!(listed.executions().is_empty(), "nothing reached the agent");
    assert!(
        unlisted.executions().is_empty(),
        "nothing reached the agent"
    );
}
