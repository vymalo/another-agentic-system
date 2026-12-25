//! `memory_read`, `memory_save` and `memory_forget` (ADR 0091): the agent of a thread uses the notes of its person,
//! when the person let it and the thread's switch is on, and each call is a step of the thread. Over the real endpoint
//! on a real port, with the in-memory stack.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::{AppConfig, AskCall, PersonMemorySettings};
use orch_core::{
    AgentId, Caller, EventBody, EventKind, NoteChange, StepPhase, StepState, ThreadId, UserId,
};
use orch_ports::MemoryNoteStore as _;
use orch_ports::memory::MemoryStore;
use orch_surface_thread_tools::MemoryTools;
use serde_json::json;
use support::*;

const ALL: [&str; 3] = ["memory_read", "memory_save", "memory_forget"];

/// The endpoint with memory on. The notes have a store of their own here, as they may have in a deployment.
async fn start() -> (Harness, MemoryStore) {
    let notes = MemoryStore::new();
    let config = AppConfig {
        memory: Some(PersonMemorySettings::new(notes.clone())),
        ..AppConfig::default()
    };
    let h = Harness::start_full(keys(), config, |app, config| {
        config.with_provider(MemoryTools::new(app.clone()))
    })
    .await;
    (h, notes)
}

async fn grant(h: &Harness, agent: &str, read: bool, write: bool) {
    h.app
        .set_my_memory_grant(&UserId::new(ALICE), agent, read, write)
        .await
        .unwrap();
}

async fn client_for(h: &Harness, thread: ThreadId) -> Client {
    connect(&h.url(thread), &token(&keys(), &claims(thread, "plain"))).await
}

async fn memory_tools(client: &Client) -> Vec<String> {
    let mut names = tool_names(client).await;
    names.retain(|name| name.starts_with("memory_"));
    names
}

/// The memory steps of the thread, each as `label, state`, one for each event.
async fn steps(h: &Harness, thread: ThreadId) -> Vec<(String, StepPhase, StepState)> {
    h.events(thread)
        .await
        .into_iter()
        .filter_map(|event| match event.body {
            EventBody::AgentStep(step) => Some((step.label, step.phase, step.state)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn an_allowed_agent_saves_reads_and_forgets_and_each_call_is_a_step() {
    let (h, _) = start().await;
    grant(&h, "plain", true, true).await;
    let thread = h.working_thread("plain").await;
    let client = client_for(&h, thread).await;
    assert_eq!(memory_tools(&client).await, ALL);

    let saved = call(
        &client,
        "memory_save",
        json!({"text": "I deploy with Helm"}),
    )
    .await;
    assert!(!saved.is_error, "{saved:?}");
    let id = saved.value["id"].as_str().unwrap().to_owned();
    // the person sees the note, who wrote it and where
    let mine = h
        .app
        .list_my_memories(&UserId::new(ALICE), None, 0)
        .await
        .unwrap();
    assert_eq!(mine.notes[0].text, "I deploy with Helm");
    assert_eq!(mine.notes[0].written_by, "plain");
    assert_eq!(mine.notes[0].conversation, Some(thread));

    let read = call(&client, "memory_read", json!({"query": "helm"})).await;
    assert_eq!(read.value["notes"][0]["id"], id);
    assert_eq!(read.value["notes"][0]["text"], "I deploy with Helm");
    assert_eq!(read.value["total"], 1);

    let gone = call(&client, "memory_forget", json!({"id": id})).await;
    assert_eq!(gone.value["forgotten"], true);
    let again = call(&client, "memory_forget", json!({"id": id})).await;
    assert_eq!(again.value["forgotten"], false);

    let steps = steps(&h, thread).await;
    let ended: Vec<_> = steps
        .iter()
        .filter(|(_, phase, _)| *phase == StepPhase::End)
        .map(|(label, _, state)| (label.as_str(), *state))
        .collect();
    assert_eq!(
        ended,
        [
            ("Memory \u{b7} memory_save", StepState::Completed),
            ("Memory \u{b7} memory_read", StepState::Completed),
            ("Memory \u{b7} memory_forget", StepState::Completed),
            ("Memory \u{b7} memory_forget", StepState::Completed),
        ]
    );
    // what changed is said once for each, with the id and no words
    let said: Vec<_> = h
        .events(thread)
        .await
        .into_iter()
        .filter(|event| event.kind() == EventKind::MemoryNoted)
        .collect();
    assert_eq!(said.len(), 2);
    let changes: Vec<_> = said
        .iter()
        .filter_map(|event| match &event.body {
            EventBody::MemoryNoted(data) => Some((data.note.as_str(), data.change)),
            _ => None,
        })
        .collect();
    assert_eq!(
        changes,
        [
            (id.as_str(), NoteChange::Saved),
            (id.as_str(), NoteChange::Forgotten)
        ]
    );
    assert!(!serde_json::to_string(&said).unwrap().contains("Helm"));
}

#[tokio::test]
async fn an_agent_nobody_allowed_is_shown_no_tool_and_told_of_none() {
    let (h, _) = start().await;
    grant(&h, "coder", true, true).await;
    let thread = h.working_thread("plain").await;
    let on = h
        .app
        .set_thread_memory(&UserId::new(ALICE), thread, true)
        .await
        .unwrap();
    assert!(on.job.memory);
    let client = client_for(&h, thread).await;
    assert!(memory_tools(&client).await.is_empty());
    for tool in ALL {
        let error = try_call(&client, tool, json!({})).await;
        assert!(error.is_err(), "{tool}: {error:?}");
    }
    assert!(steps(&h, thread).await.is_empty());
}

#[tokio::test]
async fn a_grant_to_read_lists_the_read_alone_and_a_save_is_a_failed_step() {
    let (h, notes) = start().await;
    grant(&h, "plain", true, false).await;
    let thread = h.working_thread("plain").await;
    let client = client_for(&h, thread).await;
    assert_eq!(memory_tools(&client).await, ["memory_read"]);
    let refused = call(&client, "memory_save", json!({"text": "x"})).await;
    assert!(refused.is_error);
    assert!(refused.text.contains("no_grant"), "{refused:?}");
    assert_eq!(
        steps(&h, thread).await.last().map(|step| step.2),
        Some(StepState::Failed)
    );
    assert!(
        notes
            .list_notes(&UserId::new(ALICE))
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn turning_the_switch_or_the_grant_off_stops_the_very_next_call() {
    let (h, _) = start().await;
    grant(&h, "plain", true, true).await;
    let thread = h.working_thread("plain").await;
    let client = client_for(&h, thread).await;
    assert!(!call(&client, "memory_read", json!({})).await.is_error);

    let alice = UserId::new(ALICE);
    h.app
        .set_thread_memory(&alice, thread, false)
        .await
        .unwrap();
    let off = call(&client, "memory_read", json!({})).await;
    assert!(off.is_error);
    assert!(off.text.contains("memory_off"), "{off:?}");
    assert!(memory_tools(&client).await.is_empty());

    h.app.set_thread_memory(&alice, thread, true).await.unwrap();
    grant(&h, "plain", false, false).await;
    let none = call(&client, "memory_read", json!({})).await;
    assert!(none.text.contains("no_grant"), "{none:?}");
}

#[tokio::test]
async fn an_asked_agent_is_shown_none_and_refused_by_code() {
    let (h, _) = start().await;
    grant(&h, "plain", true, true).await;
    grant(&h, "coder", true, true).await;
    let thread = h.asking_thread("plain", "slow", &["coder"]).await;
    h.app
        .ask(AskCall {
            thread,
            job: 1,
            caller: Caller::Main,
            asker: AgentId::new("plain"),
            agent: AgentId::new("coder"),
            text: "slow work".to_owned(),
            call_id: Some("c1".to_owned()),
            parent_step: None,
            timeout: None,
        })
        .await
        .unwrap();
    let asked = connect(&h.url(thread), &ask_token(thread, 1, "coder", 1)).await;
    assert!(memory_tools(&asked).await.is_empty());
    let refused = call(&asked, "memory_read", json!({})).await;
    assert!(refused.is_error);
    assert!(refused.text.contains("not_main_caller"), "{refused:?}");
}

#[tokio::test]
async fn a_bad_input_is_refused_by_code_and_a_task_that_is_over_makes_no_call() {
    let (h, _) = start().await;
    grant(&h, "plain", true, true).await;
    let thread = h.working_thread("plain").await;
    let client = client_for(&h, thread).await;
    for (input, code) in [
        (json!({"text": "  "}), "invalid"),
        (json!({"text": "z".repeat(1025)}), "too_long"),
    ] {
        let refused = call(&client, "memory_save", input).await;
        assert!(
            refused.is_error && refused.text.contains(code),
            "{refused:?}"
        );
    }
    let done = h.thread("plain").await;
    let late = client_for(&h, done).await;
    assert!(call(&late, "memory_read", json!({})).await.is_error);
    assert!(steps(&h, done).await.is_empty());
}

/// The person's words are in the log of the thread for them to see, and in no copy of it.
#[tokio::test]
async fn the_owner_sees_the_words_of_a_call_and_an_export_has_none() {
    let (h, _) = start().await;
    grant(&h, "plain", true, true).await;
    let thread = h.working_thread("plain").await;
    let client = client_for(&h, thread).await;
    let saved = call(&client, "memory_save", json!({"text": "allergic to nuts"})).await;
    assert!(!saved.is_error, "{saved:?}");
    call(&client, "memory_read", json!({"query": "nuts"})).await;
    let log = serde_json::to_string(&h.events(thread).await).unwrap();
    assert!(log.contains("allergic to nuts"), "the owner's own screen");
    let export = h
        .app
        .export_thread(&UserId::new(ALICE), thread)
        .await
        .unwrap();
    let events = serde_json::to_string(&export.events).unwrap();
    assert!(events.contains("memory_save"), "the step is still said");
    assert!(!events.contains("nuts"), "{events}");
}
