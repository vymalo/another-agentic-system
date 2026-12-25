//! The model relay through the A2A adapter (`model-relay/v1`, ADR 0063, ADR 0008), against an
//! in-process A2A agent over real HTTP: the token is minted when a message is sent, only to an agent
//! whose live card lists the extension; one whose token cannot be made is not sent at all.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use jiff::Timestamp;
use orch_agent_a2a::{A2aAgentClient, A2aConfig};
use orch_core::{
    AgentId, Caller, MODEL_RELAY_EXTENSION, ModelId, ModelPick, RelayGrant, RelayModel, RelayOffer,
    THREAD_TOOLS_EXTENSION, ThreadId,
};
use orch_ports::{AgentClient, AgentEndpoint, AgentError, AgentStream, SendContent, SendRequest};
use orch_testsupport::{Call, FakeAgent, FakeAgentOptions};
use orch_thread_token::{ModelRelayIssuer, ThreadToolsKeys, verify_relay};
use secrecy::SecretString;
use serde_json::json;

const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const BASE_URL: &str = "http://orchestrator:8080";

fn keys() -> ThreadToolsKeys {
    ThreadToolsKeys::new(SecretString::from(KEY.to_owned()), None).unwrap()
}

fn issuer() -> Arc<ModelRelayIssuer> {
    Arc::new(ModelRelayIssuer::new(keys(), BASE_URL, Duration::from_secs(7200)).unwrap())
}

fn client(issuer: Option<Arc<ModelRelayIssuer>>) -> A2aAgentClient {
    A2aAgentClient::new(A2aConfig {
        use_system_proxy: false,
        model_relay: issuer,
        ..A2aConfig::default()
    })
    .unwrap()
}

/// An agent whose card lists `extensions` (ours, by URI).
async fn agent(extensions: &[&str]) -> FakeAgent {
    FakeAgent::spawn(FakeAgentOptions {
        extensions: extensions.iter().map(|u| (*u).to_owned()).collect(),
        ..FakeAgentOptions::default()
    })
    .await
}

fn thread() -> ThreadId {
    ThreadId(uuid::Uuid::from_u128(
        0x0192_7a4e_3b00_7000_8000_0000_0000_0001,
    ))
}

fn grant(pick: Option<&str>) -> RelayGrant {
    let id = |s: &str| ModelId::parse(s).unwrap();
    let models = vec![
        RelayModel {
            id: id("fast"),
            label: "Fast".to_owned(),
            context_window: Some(131_072),
        },
        RelayModel {
            id: id("deep"),
            label: "Deep".to_owned(),
            context_window: None,
        },
    ];
    RelayGrant {
        thread: thread(),
        job: 3,
        agent: AgentId::new("coder"),
        caller: Caller::Main,
        depth: 0,
        offer: RelayOffer::new(models, None).unwrap(),
        pick: pick.map(id),
    }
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

fn request(fake: &FakeAgent, message_id: &str, model_relay: Option<RelayGrant>) -> SendRequest {
    let ep: AgentEndpoint = fake.endpoint("coder", None);
    SendRequest {
        endpoint: ep,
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
        thread_tools: None,
        history: None,
        steer: false,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        identity: None,
        person: None,
        model_relay,
    }
}

/// Sends the request and returns what the agent saw of it.
async fn send(client: &A2aAgentClient, fake: &FakeAgent, req: SendRequest) -> Call {
    drain(client.send_stream(req).await.unwrap()).await;
    fake.executions().pop().unwrap()
}

/// The extension's member of the message the agent saw.
fn relay_of(call: &Call) -> Option<serde_json::Value> {
    call.message_metadata
        .as_ref()?
        .get(MODEL_RELAY_EXTENSION)
        .cloned()
}

#[tokio::test]
async fn a_card_that_lists_it_gets_the_address_the_models_and_a_token_for_this_message() {
    let fake = agent(&[MODEL_RELAY_EXTENSION]).await;
    let mut req = request(&fake, "msg-1", Some(grant(Some("deep"))));
    req.pick = Some(ModelPick::model("deep").unwrap());
    let call = send(&client(Some(issuer())), &fake, req).await;
    assert!(
        call.extensions_header
            .iter()
            .any(|u| u == MODEL_RELAY_EXTENSION)
    );
    assert!(
        call.message_extensions
            .iter()
            .any(|u| u == MODEL_RELAY_EXTENSION)
    );
    let relay = relay_of(&call).expect("the relay");
    assert_eq!(
        relay["url"],
        format!("{BASE_URL}/model-relay/{}", thread()).as_str()
    );
    assert_eq!(relay["models"][0]["id"], "fast");
    assert_eq!(relay["models"][1], json!({"id": "deep", "label": "Deep"}));
    assert_eq!(relay["model"], "deep");
    let token = relay["token"].as_str().unwrap();
    let claims = verify_relay(&keys(), token, Timestamp::now()).unwrap();
    assert_eq!((claims.base.thread, claims.base.job), (thread(), 3));
    assert_eq!(claims.base.message_id, "msg-1");
    assert_eq!(claims.pick, Some(ModelId::parse("deep").unwrap()));
    assert_eq!(claims.models.len(), 2);
}

#[tokio::test]
async fn any_other_agent_is_sent_the_message_it_always_was() {
    let fake = agent(&[THREAD_TOOLS_EXTENSION]).await;
    let client = client(Some(issuer()));
    let with = send(&client, &fake, request(&fake, "m", Some(grant(None)))).await;
    let without = send(&client, &fake, request(&fake, "m", None)).await;
    assert_eq!(relay_of(&with), None);
    assert_eq!(with.message_metadata, without.message_metadata);
    assert_eq!(with.extensions_header, without.extensions_header);
}

#[tokio::test]
async fn a_pick_of_a_model_the_agent_can_no_longer_take_from_the_relay_is_not_sent() {
    let fake = agent(&[]).await;
    let mut req = request(&fake, "m", Some(grant(Some("deep"))));
    req.pick = Some(ModelPick::model("deep").unwrap());
    let client = client(Some(issuer()));
    assert!(client.send_stream(req).await.is_err());
    assert!(fake.executions().is_empty());
}

#[tokio::test]
async fn a_message_whose_token_cannot_be_made_is_not_sent() {
    let fake = agent(&[MODEL_RELAY_EXTENSION]).await;
    let error = client(None)
        .send_stream(request(&fake, "m", Some(grant(None))))
        .await
        .err()
        .expect("nothing is sent");
    assert!(matches!(error, AgentError::NotSent { .. }), "{error:?}");
    assert!(fake.executions().is_empty());
}
