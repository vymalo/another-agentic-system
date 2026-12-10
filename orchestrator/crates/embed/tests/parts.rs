//! The parts of a message through the embedded API (ADR 0128, amended): a person's own files come
//! from the application's `PersonFiles` adapter, and a message carries data and file ids to the agent.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use orch_app::{AgentDirectory, AgentEntry, AppError};
use orch_core::{AgentId, MessagePart, UserId};
use orch_embed::{EmbedError, EmbedPorts, Embedded, file_part};
use orch_ports::memory::{Call, MemoryPersonFiles, ScriptedAgent};
use orch_ports::{AgentEndpoint, NoArtifacts, NoModel, NoUserTools};
use serde_json::json;

const NOTE: &[u8] = b"a plain note";

fn directory(agent: &AgentId) -> AgentDirectory {
    AgentDirectory::new(vec![AgentEntry {
        endpoint: AgentEndpoint::a2a(
            agent.clone(),
            "https://helper.invalid/.well-known/agent-card.json",
            None,
        ),
        name: "Helper".to_owned(),
    }])
}

fn database(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("orch-embed-p-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir.join("orch.sqlite")
}

fn ports(
    files: MemoryPersonFiles,
) -> EmbedPorts<NoModel, NoArtifacts, NoUserTools, MemoryPersonFiles> {
    EmbedPorts {
        model: NoModel,
        artifacts: NoArtifacts,
        user_tools: NoUserTools::off(),
        tasks: std::collections::BTreeMap::new(),
        min_client_version: None,
        admission: None,
        files,
    }
}

fn data() -> MessagePart {
    MessagePart::Data {
        media_type: "application/json".to_owned(),
        data: json!({"selected": 3}),
    }
}

/// What the agent was sent with the message of `text`: its data parts and file ids.
fn received(
    agent: &ScriptedAgent,
    text: &str,
) -> (Vec<orch_ports::SendData>, Vec<orch_ports::SendFile>) {
    agent
        .calls()
        .into_iter()
        .find_map(|call| match call {
            Call::Send(send) if send.text == text => Some((send.data, send.files)),
            _ => None,
        })
        .expect("the agent was sent the message")
}

#[tokio::test]
async fn a_first_message_hands_the_agent_its_data_and_the_files_the_application_kept() {
    let agent_id = AgentId::new("helper");
    let agent = ScriptedAgent::new();
    let embed = Embedded::open_with(
        database("first"),
        UserId::new("local@example.invalid"),
        directory(&agent_id),
        agent.clone(),
        ports(MemoryPersonFiles::new()),
    )
    .await
    .expect("open");
    let thread = embed.new_thread_id();
    let file = embed
        .store_file(thread, Some("note.txt"), None, NOTE)
        .await
        .expect("store");
    let record = embed
        .create_thread_with_parts(
            thread,
            &agent_id,
            "look at this",
            vec![data(), file_part(&file)],
        )
        .await
        .expect("create");
    assert_eq!(record.id, thread);
    tokio::time::timeout(Duration::from_secs(10), embed.collect_agui(thread))
        .await
        .expect("run finishes")
        .expect("agui");
    let (sent_data, sent_files) = received(&agent, "look at this");
    assert_eq!(sent_data.len(), 1);
    assert_eq!(sent_data[0].data, json!({"selected": 3}));
    assert_eq!(sent_files.len(), 1);
    assert_eq!(sent_files[0].file_id, file.id);
    assert_eq!(sent_files[0].filename.as_deref(), Some("note.txt"));
    let (meta, bytes) = embed.read_file(thread, &file.sha256).await.expect("read");
    assert_eq!(&bytes[..], NOTE);
    assert_eq!(meta.size, NOTE.len() as u64);
    embed.shutdown().await;
}

#[tokio::test]
async fn a_later_message_carries_its_parts_with_or_without_a_client_id() {
    let agent_id = AgentId::new("helper");
    let agent = ScriptedAgent::new();
    // the later messages steer a running thread: the card must list the types they carry
    agent.set_input_modes("helper", &["text/plain", "application/json"]);
    let embed = Embedded::open_with(
        database("later"),
        UserId::new("local@example.invalid"),
        directory(&agent_id),
        agent.clone(),
        ports(MemoryPersonFiles::new()),
    )
    .await
    .expect("open");
    let thread = embed
        .create_thread(&agent_id, "hello")
        .await
        .expect("create")
        .id;
    tokio::time::timeout(Duration::from_secs(10), embed.collect_agui(thread))
        .await
        .expect("run finishes")
        .expect("agui");
    let file = embed
        .store_file(thread, None, Some("text/plain"), NOTE)
        .await
        .expect("store");
    let first = embed
        .post_message_with_id_and_parts(thread, "m-1", "second", vec![file_part(&file)])
        .await
        .expect("post");
    let again = embed
        .post_message_with_id_and_parts(thread, "m-1", "second", vec![file_part(&file)])
        .await
        .expect("retry");
    assert_eq!(
        first.seq, again.seq,
        "a retry under the same id is one message"
    );
    embed
        .post_message_with_parts(thread, "third", vec![data()])
        .await
        .expect("post");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(received(&agent, "second").1[0].file_id, file.id);
    assert_eq!(received(&agent, "third").0.len(), 1);
    embed.shutdown().await;
}

#[tokio::test]
async fn the_default_embedding_keeps_no_files_but_still_takes_data() {
    let agent_id = AgentId::new("helper");
    let embed = Embedded::open(
        database("none"),
        UserId::new("local@example.invalid"),
        directory(&agent_id),
        ScriptedAgent::new(),
    )
    .await
    .expect("open");
    let thread = embed.new_thread_id();
    let stored = embed.store_file(thread, None, None, NOTE).await;
    assert!(
        matches!(stored, Err(EmbedError::App(AppError::Attachment(_)))),
        "{stored:?}"
    );
    embed
        .create_thread_with_parts(thread, &agent_id, "just data", vec![data()])
        .await
        .expect("data needs no store");
    embed.shutdown().await;
}

#[tokio::test]
async fn a_file_of_another_thread_is_one_unprocessable_answer() {
    let agent_id = AgentId::new("helper");
    let embed = Embedded::open_with(
        database("other"),
        UserId::new("local@example.invalid"),
        directory(&agent_id),
        ScriptedAgent::new(),
        ports(MemoryPersonFiles::new()),
    )
    .await
    .expect("open");
    let elsewhere = embed.new_thread_id();
    let file = embed
        .store_file(elsewhere, None, None, NOTE)
        .await
        .expect("store");
    let thread = embed.new_thread_id();
    let refused = embed
        .create_thread_with_parts(thread, &agent_id, "borrowed", vec![file_part(&file)])
        .await;
    assert!(
        matches!(refused, Err(EmbedError::App(AppError::Unprocessable(_)))),
        "{refused:?}"
    );
    embed.shutdown().await;
}

#[tokio::test]
async fn removing_a_file_takes_it_out_of_the_application_store() {
    let agent_id = AgentId::new("helper");
    let files = MemoryPersonFiles::new();
    let embed = Embedded::open_with(
        database("delete"),
        UserId::new("local@example.invalid"),
        directory(&agent_id),
        ScriptedAgent::new(),
        ports(files.clone()),
    )
    .await
    .expect("open");
    let thread = embed.new_thread_id();
    let file = embed
        .store_file(thread, None, None, NOTE)
        .await
        .expect("store");
    assert_eq!(files.len(), 1);
    embed
        .delete_file(thread, &file.sha256)
        .await
        .expect("delete");
    assert!(files.is_empty());
    embed.shutdown().await;
}
