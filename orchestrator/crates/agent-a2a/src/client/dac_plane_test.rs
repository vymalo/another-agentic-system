use std::{env, fs};

use futures::StreamExt;
use orch_core::AgentId;
use orch_ports::{AgentClient, AgentEndpoint, SendContent, SendRequest};
use reqwest::redirect::Policy;

use super::{A2aAgentClient, A2aConfig};

#[tokio::test]
#[ignore = "requires the disposable dac-plane HTTPS fixture"]
async fn dac_plane_native_delegation() -> Result<(), Box<dyn std::error::Error>> {
    let ca = reqwest::Certificate::from_pem(&fs::read(env::var("DAC_187_A2A_CA")?)?)?;
    let mut client = A2aAgentClient::new(A2aConfig::default())?;
    let http = reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(Policy::none())
        .tls_certs_merge([ca])
        .build()?;
    client.pinned_http = http;
    let card = env::var("DAC_187_A2A_CARD")?;
    let rpc = format!(
        "{}/rpc",
        card.strip_suffix("/.well-known/agent-card.json")
            .ok_or("unexpected card path")?
    );
    let token = env::var("DAC_187_A2A_TOKEN")?;
    let endpoint = AgentEndpoint::pinned_a2a(
        AgentId::new("coder-native-check"),
        card.clone(),
        rpc.clone(),
        token.clone(),
    );
    let wrong = AgentEndpoint::pinned_a2a(endpoint.id.clone(), card, format!("{rpc}-other"), token);
    assert!(client.connect_for_task(&wrong, None).await.is_err());
    assert_eq!(
        client.read_card(&endpoint).await?.name.as_deref(),
        Some("A2A integration reviewer"),
    );
    let message_id = uuid::Uuid::now_v7().to_string();
    let request = |message_id, context_id| SendRequest {
        endpoint: endpoint.clone(),
        message_id,
        context_id,
        task_id: None,
        reference_task_ids: vec![],
        content: SendContent::Text("Review a disposable validation fixture.".into()),
        attachments: vec![],
        data: Vec::new(),
        files: Vec::new(),
        release: None,
        ui_catalog: None,
        thread_tools: None,
        history: None,
        steer: false,
        mentions: vec![],
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        identity: None,
        person: None,
        model_relay: None,
    };
    let mut task = None;
    for _ in 0..2 {
        let mut stream = client
            .send_stream(request(message_id.clone(), None))
            .await?;
        let envelope = stream.next().await.ok_or("stream ended without a task")??;
        assert!(!envelope.task_id.is_empty());
        assert_eq!(envelope.context_id, envelope.task_id);
        if let Some(previous) = &task {
            assert_eq!(previous, &envelope.task_id);
        }
        task = Some(envelope.task_id);
    }
    let found = client
        .find_task_by_message(&endpoint, None, None, &message_id)
        .await?;
    assert_eq!(found, task, "task recovery by the original message ID");
    let mut stream = client
        .send_stream(request(uuid::Uuid::now_v7().to_string(), task.clone()))
        .await?;
    let follow_up = stream
        .next()
        .await
        .ok_or("follow-up stream ended without a task")??;
    assert!(!follow_up.task_id.is_empty());
    assert_ne!(Some(follow_up.task_id), task);
    assert_eq!(Some(follow_up.context_id), task);
    Ok(())
}
