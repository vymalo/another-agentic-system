//! The typed parts of a person's message through the application (ADR 0128, amended): checked under
//! the sender's own account before anything is written, carried by the delegation, the steer and
//! the redelivery, and handed to the agent as data and file ids.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use orch_app::{
    App, AppConfig, AppError, AttachmentRefusal, Creation, Dispatcher, Inbound, NewThread,
};
use orch_core::{
    AgentTarget, EventBody, Input, KnownExtension, MessagePart, Origin, ThreadId, ThreadState,
    UserId,
};
use orch_ports::memory::{
    Call, MemoryPersonFiles, MemoryStore, MemoryWakeup, ScriptedAgent, ScriptedModel, SeqIds,
};
use orch_ports::{
    AgentError, FileId, FixedRegistry, PortSet, Principal, Role, SendData, SendFile, SystemClock,
    ThreadStore,
};
use serde_json::json;
use support::*;
use tokio_util::sync::CancellationToken;

type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    ScriptedModel,
    FixedRegistry,
    orch_ports::RefuseAll,
    orch_ports::NoArtifacts,
    orch_ports::NoUserTools,
    MemoryPersonFiles,
>;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01";
const NOTE: &[u8] = b"a plain note";

fn app_over(w: &World, files: MemoryPersonFiles) -> Arc<App<Ports>> {
    Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: w.store.clone(),
                wakeup: w.wakeup.clone(),
                agents: w.agent.clone(),
                clock: SystemClock,
                ids: w.ids.clone(),
                model: w.model.clone(),
                auth: orch_ports::RefuseAll,
                registry: directory().fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files,
            },
            directory(),
            AppConfig {
                stream_poll: std::time::Duration::from_millis(100),
                ..AppConfig::default()
            },
        )
        .expect("a valid gate"),
    )
}

fn person(email: &str) -> Principal {
    Principal {
        subject: None,
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new(email))
    }
}

fn plain() -> NewThread {
    NewThread {
        title: None,
        target: AgentTarget {
            agent_id: orch_core::AgentId::new("plain"),
            release: None,
        },
        text: "look at this".to_owned(),
    }
}

fn fresh_id(n: u128) -> ThreadId {
    ThreadId(uuid::Uuid::from_u128(0xa000_0000 + n))
}

/// The part a screen sends for a file the person uploaded.
fn part_of(kept: &orch_app::PersonFile) -> MessagePart {
    MessagePart::File {
        sha256: kept.sha256.clone(),
        size: kept.size,
        media_type: kept.media_type.clone(),
        filename: kept.filename.clone(),
    }
}

fn pages() -> MessagePart {
    MessagePart::Data {
        media_type: "application/vnd.pages+json".into(),
        data: json!({"pages": [1, 2]}),
    }
}

fn message(parts: Vec<MessagePart>) -> Input {
    Input::UserMessage {
        user: alice(),
        text: "and this".into(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        parts,
        tier: None,
        tier_cap: None,
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        edge: None,
    }
}

async fn start(app: &App<Ports>, who: &Principal, id: ThreadId, parts: Vec<MessagePart>) {
    match app
        .create_thread_as(
            who,
            id,
            plain(),
            Inbound {
                parts,
                ..Inbound::default()
            },
        )
        .await
        .unwrap()
    {
        Creation::Created { .. } => {}
        Creation::Exists => panic!("a fresh id was taken"),
    }
}

/// Every message that reached the agent as a send, with its data and files.
fn sent(w: &World) -> Vec<(String, Vec<SendData>, Vec<SendFile>)> {
    w.agent
        .sends()
        .into_iter()
        .filter_map(|call| match call {
            Call::Send(call) => Some((call.text, call.data, call.files)),
            _ => None,
        })
        .collect()
}

fn run(app: &Arc<App<Ports>>) -> (CancellationToken, tokio::task::JoinHandle<()>) {
    let token = CancellationToken::new();
    let d = Dispatcher::new(Arc::clone(app), fast(), "d1");
    (token.clone(), tokio::spawn(d.run(token)))
}

async fn stop(running: (CancellationToken, tokio::task::JoinHandle<()>)) {
    running.0.cancel();
    running.1.await.unwrap();
}

async fn user_messages(app: &App<Ports>, id: ThreadId) -> Vec<orch_core::UserMessageData> {
    app.list_events(&alice(), id, 0, 500)
        .await
        .unwrap()
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::UserMessage(m) => Some(m),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn the_first_message_logs_its_parts_and_the_agent_is_sent_the_data_and_the_file_ids() {
    let w = World::new();
    let app = app_over(&w, MemoryPersonFiles::new());
    let alice_p = person("alice@example.com");
    let id = fresh_id(1);
    // a file is put into the id the thread will have: the client names the thread it makes
    let kept = app
        .store_person_file(&alice_p, id, Some("shot.png"), Some("image/png"), PNG)
        .await
        .unwrap();
    let parts = vec![pages(), part_of(&kept)];
    start(&app, &alice_p, id, parts.clone()).await;

    let running = run(&app);
    wait_state_on(&app, id, ThreadState::Done).await;
    stop(running).await;

    assert_eq!(user_messages(&app, id).await[0].parts, parts);
    let sends = sent(&w);
    assert_eq!(sends.len(), 1);
    let (text, data, files) = &sends[0];
    assert_eq!(text, "look at this", "the person's words are untouched");
    assert_eq!(
        data,
        &[SendData {
            media_type: "application/vnd.pages+json".into(),
            data: json!({"pages": [1, 2]}),
        }]
    );
    assert_eq!(
        files,
        &[SendFile {
            file_id: FileId::new(id, orch_ports::ArtifactMeta::of("x/y", None, PNG).sha256),
            media_type: "image/png".into(),
            size: PNG.len() as u64,
            filename: Some("shot.png".into()),
        }]
    );
}

async fn wait_state_on(app: &App<Ports>, id: ThreadId, want: ThreadState) {
    eventually(&format!("state {want:?}"), || async {
        (app.get_thread(&alice(), id).await.unwrap().state == want).then_some(())
    })
    .await;
}

#[tokio::test]
async fn a_message_without_parts_sends_none_and_needs_no_store() {
    let w = World::new();
    let app = w.app();
    let t = create(&app, &alice(), "plain", "hello").await;
    let running = spawn_dispatcher(&app, fast(), "d1");
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    running.shutdown().await;
    assert_eq!(sent(&w), [("hello".to_owned(), vec![], vec![])]);
}

#[tokio::test]
async fn a_file_of_another_account_another_thread_or_none_is_one_and_the_same_refusal() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice_p = person("alice@example.com");
    let thread = fresh_id(2);
    start(&app, &alice_p, thread, Vec::new()).await;
    let before = user_messages(&app, thread).await.len();

    // bob's file, put under the very thread id alice's thread has (his own account's key: his
    // device's thread may well have been given that id)
    let meta = orch_ports::ArtifactMeta::of("text/plain", None, NOTE);
    let bobs_key = orch_ports::PersonFileKey::new(
        orch_ports::AccountSegment::of("bob@example.com"),
        FileId::new(thread, meta.sha256),
    );
    orch_ports::PersonFiles::put(&files, &bobs_key, bytes::Bytes::from_static(NOTE), &meta)
        .await
        .unwrap();
    let bobs = orch_app::PersonFile {
        id: *bobs_key.id(),
        sha256: bobs_key.id().sha256_hex(),
        size: meta.size,
        media_type: "text/plain".into(),
        filename: None,
    };
    // alice's own file, but of another of her threads
    let elsewhere = app
        .store_person_file(&alice_p, fresh_id(3), None, Some("text/plain"), PNG)
        .await
        .unwrap();
    // a file nobody ever put
    let never = orch_app::PersonFile {
        sha256: "e".repeat(64),
        ..bobs.clone()
    };

    let mut refusals = Vec::new();
    for file in [&bobs, &elsewhere, &never] {
        let refused = app
            .submit(&alice_p, thread, message(vec![part_of(file)]), None)
            .await
            .unwrap_err();
        assert!(matches!(refused, AppError::Unprocessable(_)), "{refused:?}");
        assert_eq!(
            orch_core::Classify::class(&refused),
            orch_core::ErrorClass::Rejected
        );
        refusals.push(refused.to_string());
    }
    // nothing tells the three apart
    assert_eq!(refusals[0], refusals[1]);
    assert_eq!(refusals[1], refusals[2]);
    // nothing was written for any of them
    assert_eq!(user_messages(&app, thread).await.len(), before);
}

#[tokio::test]
async fn a_new_thread_that_names_a_file_it_does_not_have_is_not_made() {
    let w = World::new();
    let app = app_over(&w, MemoryPersonFiles::new());
    let alice_p = person("alice@example.com");
    let other = fresh_id(5);
    let kept = app
        .store_person_file(&alice_p, other, None, Some("text/plain"), NOTE)
        .await
        .unwrap();
    let id = fresh_id(4);
    let refused = app
        .create_thread_as(
            &alice_p,
            id,
            plain(),
            Inbound {
                parts: vec![part_of(&kept)],
                ..Inbound::default()
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(refused, AppError::Unprocessable(_)), "{refused:?}");
    assert!(w.store.get_thread(None, id).await.unwrap().is_none());
}

#[tokio::test]
async fn a_file_that_is_not_the_size_or_type_the_message_says_is_invalid() {
    let w = World::new();
    w.agent
        .set_extensions("plain", &[KnownExtension::Steer, KnownExtension::FileRefs]);
    w.agent
        .set_input_modes("plain", &["image/*", "application/vnd.pages+json"]);
    let app = app_over(&w, MemoryPersonFiles::new());
    let alice_p = person("alice@example.com");
    let thread = fresh_id(6);
    start(&app, &alice_p, thread, Vec::new()).await;
    let kept = app
        .store_person_file(&alice_p, thread, None, Some("image/png"), PNG)
        .await
        .unwrap();
    for bent in [
        MessagePart::File {
            sha256: kept.sha256.clone(),
            size: kept.size + 1,
            media_type: kept.media_type.clone(),
            filename: None,
        },
        MessagePart::File {
            sha256: kept.sha256.clone(),
            size: kept.size,
            media_type: "application/pdf".into(),
            filename: None,
        },
    ] {
        let refused = app
            .submit(&alice_p, thread, message(vec![bent]), None)
            .await
            .unwrap_err();
        assert!(matches!(refused, AppError::Invalid(_)), "{refused:?}");
    }
    // and the true part passes
    app.submit(&alice_p, thread, message(vec![part_of(&kept)]), None)
        .await
        .unwrap();
}

#[tokio::test]
async fn the_owners_limits_are_held_before_the_store_is_asked() {
    let w = World::new();
    // no store at all: a refusal by the limits comes first, so it is the limits' that is heard
    let app = w.app();
    let thread = create(&app, &alice(), "plain", "hi").await.id;
    let files = (0..11)
        .map(|i| MessagePart::File {
            sha256: format!("{i:064x}"),
            size: 1,
            media_type: "text/plain".into(),
            filename: None,
        })
        .collect::<Vec<_>>();
    let refused = app
        .submit(&alice(), thread, message(files), None)
        .await
        .unwrap_err();
    assert!(matches!(refused, AppError::Invalid(_)), "{refused:?}");
    let too_big = MessagePart::File {
        sha256: "a".repeat(64),
        size: 10 * 1024 * 1024 + 1,
        media_type: "text/plain".into(),
        filename: None,
    };
    let refused = app
        .submit(&alice(), thread, message(vec![too_big]), None)
        .await
        .unwrap_err();
    assert!(matches!(refused, AppError::Invalid(_)), "{refused:?}");
}

#[tokio::test]
async fn a_deployment_with_no_store_refuses_a_file_and_still_takes_data() {
    let w = World::new();
    takes_parts(&w);
    let app = w.app(); // `NoPersonFiles`
    let thread = create(&app, &alice(), "plain", "hi").await.id;
    let file = MessagePart::File {
        sha256: "a".repeat(64),
        size: 1,
        media_type: "text/plain".into(),
        filename: None,
    };
    let refused = app
        .submit(&alice(), thread, message(vec![file]), None)
        .await
        .unwrap_err();
    assert!(
        matches!(refused, AppError::Attachment(AttachmentRefusal::NoStore)),
        "{refused:?}"
    );
    app.submit(&alice(), thread, message(vec![pages()]), None)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_steer_carries_its_parts_into_the_running_task() {
    let w = World::new();
    takes_parts(&w);
    let app = app_over(&w, MemoryPersonFiles::new());
    let alice_p = person("alice@example.com");
    let id = fresh_id(7);
    start_text(&app, &alice_p, id, "gate refactor the parser").await;
    let running = run(&app);
    wait_state_on(&app, id, ThreadState::Working).await;
    let kept = app
        .store_person_file(&alice_p, id, Some("n.txt"), Some("text/plain"), NOTE)
        .await
        .unwrap();
    app.submit(&alice_p, id, message(vec![pages(), part_of(&kept)]), None)
        .await
        .unwrap();
    let steered = eventually("the steer reached the task", || async {
        w.agent.sends().into_iter().find_map(|call| match call {
            Call::Send(call) if call.steer => Some(call),
            _ => None,
        })
    })
    .await;
    assert_eq!(steered.data.len(), 1);
    assert_eq!(steered.files.len(), 1);
    assert_eq!(steered.files[0].file_id.thread(), id);
    w.agent.release_gate();
    wait_state_on(&app, id, ThreadState::Done).await;
    stop(running).await;
}

/// The agent `plain` reads a message for a running task and takes files and the pages' data.
fn takes_parts(w: &World) {
    w.agent
        .set_extensions("plain", &[KnownExtension::Steer, KnownExtension::FileRefs]);
    w.agent
        .set_input_modes("plain", &["text/plain", "application/vnd.pages+json"]);
}

/// Starts a job that works until the test releases it, as Alice, and the file she keeps for it.
async fn working_with_a_file(
    app: &Arc<App<Ports>>,
    id: ThreadId,
) -> (
    (CancellationToken, tokio::task::JoinHandle<()>),
    orch_app::PersonFile,
) {
    let alice_p = person("alice@example.com");
    start_text(app, &alice_p, id, "gate refactor the parser").await;
    let running = run(app);
    wait_state_on(app, id, ThreadState::Working).await;
    let kept = app
        .store_person_file(&alice_p, id, Some("n.txt"), Some("text/plain"), NOTE)
        .await
        .unwrap();
    (running, kept)
}

#[tokio::test]
async fn a_steer_to_an_agent_that_takes_no_files_is_refused_and_nothing_is_written() {
    // the agent reads a steer and takes the pages' data, and takes no file: no `file-refs/v1`
    let w = World::new();
    w.agent.set_extensions("plain", &[KnownExtension::Steer]);
    w.agent
        .set_input_modes("plain", &["application/vnd.pages+json"]);
    let app = app_over(&w, MemoryPersonFiles::new());
    let id = fresh_id(20);
    let (running, kept) = working_with_a_file(&app, id).await;
    let before = user_messages(&app, id).await.len();
    let alice_p = person("alice@example.com");
    let refused = app
        .submit(&alice_p, id, message(vec![part_of(&kept)]), None)
        .await
        .unwrap_err();
    assert!(matches!(refused, AppError::Unprocessable(_)), "{refused:?}");
    assert!(refused.to_string().contains("file-refs/v1"), "{refused}");
    // the same agent still takes the pages: only what it cannot read is refused
    app.submit(&alice_p, id, message(vec![pages()]), None)
        .await
        .unwrap();
    // nothing was written for the file, and the agent was sent no file
    assert_eq!(user_messages(&app, id).await.len(), before + 1);
    assert!(
        w.agent.sends().into_iter().all(|call| match call {
            Call::Send(call) => call.files.is_empty(),
            _ => true,
        }),
        "a file reached the agent"
    );
    w.agent.release_gate();
    wait_state_on(&app, id, ThreadState::Done).await;
    stop(running).await;
}

#[tokio::test]
async fn a_steer_whose_file_type_the_card_does_not_list_is_refused_naming_no_type() {
    let w = World::new();
    takes_parts(&w);
    w.agent
        .set_input_modes("plain", &["image/*", "application/vnd.pages+json"]);
    let app = app_over(&w, MemoryPersonFiles::new());
    let id = fresh_id(21);
    let (running, kept) = working_with_a_file(&app, id).await;
    let before = user_messages(&app, id).await.len();
    let refused = app
        .submit(
            &person("alice@example.com"),
            id,
            message(vec![part_of(&kept)]),
            None,
        )
        .await
        .unwrap_err();
    assert!(matches!(refused, AppError::Unprocessable(_)), "{refused:?}");
    assert!(!refused.to_string().contains("text/plain"), "{refused}");
    assert_eq!(user_messages(&app, id).await.len(), before);
    w.agent.release_gate();
    wait_state_on(&app, id, ThreadState::Done).await;
    stop(running).await;
}

#[tokio::test]
async fn a_steer_naming_a_file_the_person_may_not_read_is_refused_and_nothing_is_written() {
    let w = World::new();
    takes_parts(&w);
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let id = fresh_id(22);
    let (running, kept) = working_with_a_file(&app, id).await;
    // bob's own file, under the very thread id of alice's running thread
    let meta = orch_ports::ArtifactMeta::of("text/plain", None, b"bob's note");
    let key = orch_ports::PersonFileKey::new(
        orch_ports::AccountSegment::of("bob@example.com"),
        FileId::new(id, meta.sha256),
    );
    orch_ports::PersonFiles::put(
        &files,
        &key,
        bytes::Bytes::from_static(b"bob's note"),
        &meta,
    )
    .await
    .unwrap();
    let bobs = orch_app::PersonFile {
        id: *key.id(),
        sha256: key.id().sha256_hex(),
        size: meta.size,
        media_type: "text/plain".into(),
        filename: None,
    };
    let before = user_messages(&app, id).await.len();
    let refused = app
        .submit(
            &person("alice@example.com"),
            id,
            message(vec![part_of(&bobs)]),
            None,
        )
        .await
        .unwrap_err();
    assert!(matches!(refused, AppError::Unprocessable(_)), "{refused:?}");
    assert_eq!(user_messages(&app, id).await.len(), before);
    // her own file is still taken
    app.submit(
        &person("alice@example.com"),
        id,
        message(vec![part_of(&kept)]),
        None,
    )
    .await
    .unwrap();
    w.agent.release_gate();
    wait_state_on(&app, id, ThreadState::Done).await;
    stop(running).await;
}

async fn start_text(app: &App<Ports>, who: &Principal, id: ThreadId, text: &str) {
    let mut new = plain();
    new.text = text.to_owned();
    match app
        .create_thread_as(who, id, new, Inbound::default())
        .await
        .unwrap()
    {
        Creation::Created { .. } => {}
        Creation::Exists => panic!("a fresh id was taken"),
    }
}

#[tokio::test]
async fn a_message_redelivered_as_the_next_job_keeps_its_parts() {
    let w = World::new();
    takes_parts(&w);
    let app = app_over(&w, MemoryPersonFiles::new());
    let alice_p = person("alice@example.com");
    let id = fresh_id(8);
    start_text(&app, &alice_p, id, "gate refactor the parser").await;
    let running = run(&app);
    wait_state_on(&app, id, ThreadState::Working).await;
    let kept = app
        .store_person_file(&alice_p, id, Some("n.txt"), Some("text/plain"), NOTE)
        .await
        .unwrap();
    // the task ended at the instant of the steer: the row is requeued, and redelivered as job 2
    w.agent.fail_next_sends(1, || {
        AgentError::Unsupported("task task-1 is in a terminal state".to_owned())
    });
    app.submit(&alice_p, id, message(vec![pages(), part_of(&kept)]), None)
        .await
        .unwrap();
    eventually("the steer was refused and requeued", || async {
        let open = w.store.list_open_outbox(id).await.unwrap();
        (open
            .iter()
            .filter(|r| r.kind == orch_ports::OutboxKind::Delegate)
            .count()
            == 2)
            .then_some(())
    })
    .await;
    w.agent.release_gate();
    eventually("job 2 ran", || async {
        (app.get_thread(&alice(), id).await.unwrap().job.number == 2
            && app.get_thread(&alice(), id).await.unwrap().state == ThreadState::Done)
            .then_some(())
    })
    .await;
    stop(running).await;
    let last = sent(&w).pop().unwrap();
    assert_eq!(last.0, "and this");
    assert_eq!(last.1.len(), 1, "the data went with the redelivery");
    assert_eq!(last.2.len(), 1, "and so did the file");
    assert_eq!(
        last.2[0].file_id,
        FileId::new(id, orch_ports::ArtifactMeta::of("x/y", None, NOTE).sha256)
    );
}

/// A process that dies mid-thread and is replaced, with or without parts on the message. The
/// recovery of a debug build runs deep, so the scenario runs on a thread whose stack is a little
/// under the 2 MiB of a runtime worker: a frame that grows by tens of KiB (as the one that put
/// the parts check inline did) overflows here, as the restarted orchestrator did in the system
/// e2e.
async fn crash_and_adopt(with_parts: bool) {
    let w = World::new();
    let app = app_over(&w, MemoryPersonFiles::new());
    let alice_p = person("alice@example.com");
    let id = fresh_id(if with_parts { 10 } else { 11 });
    let parts = if with_parts {
        let kept = app
            .store_person_file(&alice_p, id, Some("n.txt"), Some("text/plain"), NOTE)
            .await
            .unwrap();
        vec![pages(), part_of(&kept)]
    } else {
        Vec::new()
    };
    let mut new = plain();
    new.text = "gate crash".to_owned();
    app.create_thread_as(
        &alice_p,
        id,
        new,
        Inbound {
            parts,
            ..Inbound::default()
        },
    )
    .await
    .unwrap();
    let first = run(&app);
    wait_state_on(&app, id, ThreadState::Working).await;
    // the process dies: no lease is released
    first.1.abort();
    let app2 = app_over(&w, MemoryPersonFiles::new());
    let second = run(&app2);
    w.agent.release_gate();
    wait_state_on(&app2, id, ThreadState::Done).await;
    stop(second).await;
    let sends = sent(&w);
    assert_eq!(sends.len(), 1, "the message reached the agent once");
    assert_eq!(sends[0].2.len(), usize::from(with_parts));
}

fn on_a_small_stack(with_parts: bool) {
    std::thread::Builder::new()
        .stack_size(1664 * 1024)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(crash_and_adopt(with_parts));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_replaced_process_adopts_a_message_without_parts_in_a_small_stack() {
    on_a_small_stack(false);
}

#[test]
fn a_replaced_process_adopts_a_message_with_parts_in_a_small_stack() {
    on_a_small_stack(true);
}

#[tokio::test]
async fn the_parts_a_run_names_are_read_from_the_senders_own_files() {
    let w = World::new();
    let app = app_over(&w, MemoryPersonFiles::new());
    let alice_p = person("alice@example.com");
    let thread = fresh_id(7);
    let kept = app
        .store_person_file(&alice_p, thread, Some("shot.png"), Some("image/png"), PNG)
        .await
        .unwrap();
    let named = [
        orch_app::PartRequest::Data {
            media_type: "application/vnd.pages+json".into(),
            data: json!({"pages": [1]}),
        },
        orch_app::PartRequest::File { file_id: kept.id },
    ];
    let parts = app.message_parts(&alice_p, thread, &named).await.unwrap();
    assert_eq!(
        parts,
        [
            MessagePart::Data {
                media_type: "application/vnd.pages+json".into(),
                data: json!({"pages": [1]}),
            },
            MessagePart::File {
                sha256: kept.sha256.clone(),
                size: PNG.len() as u64,
                media_type: "image/png".into(),
                filename: Some("shot.png".into()),
            },
        ],
        "what the file is comes from the store, not from the request"
    );
}

#[tokio::test]
async fn a_file_id_of_another_thread_account_or_none_is_one_refusal() {
    let w = World::new();
    let app = app_over(&w, MemoryPersonFiles::new());
    let alice_p = person("alice@example.com");
    let bob_p = person("bob@example.com");
    let thread = fresh_id(8);
    let alices = app
        .store_person_file(&alice_p, thread, None, Some("text/plain"), NOTE)
        .await
        .unwrap();
    let elsewhere = app
        .store_person_file(&alice_p, fresh_id(9), None, Some("text/plain"), NOTE)
        .await
        .unwrap();
    let absent = FileId::new(thread, [7; 32]);
    let mut texts = Vec::new();
    for (who, id) in [
        (&bob_p, alices.id),
        (&alice_p, elsewhere.id),
        (&alice_p, absent),
    ] {
        let error = app
            .message_parts(who, thread, &[orch_app::PartRequest::File { file_id: id }])
            .await
            .unwrap_err();
        assert!(matches!(error, AppError::Unprocessable(_)), "{error:?}");
        texts.push(error.to_string());
    }
    assert!(texts.windows(2).all(|pair| pair[0] == pair[1]), "{texts:?}");
}

#[tokio::test]
async fn the_listing_gives_the_input_modes_of_an_agent_that_takes_files_and_of_no_other() {
    let w = World::new();
    let app = app_over(&w, MemoryPersonFiles::new());
    let modes = |list: &orch_app::AgentList, id: &str| {
        list.agents
            .iter()
            .find(|agent| agent.id.as_str() == id)
            .unwrap_or_else(|| panic!("{id} is listed"))
            .input_modes
            .clone()
    };

    // a card with modes and no extension takes no file: nothing to say
    w.agent.set_input_modes("plain", &["text/plain", "image/*"]);
    let list = app.list_agents(&person("alice@example.com")).await.unwrap();
    assert_eq!(modes(&list, "plain"), None);

    // with the extension the modes are the card's, as it wrote them, read now
    w.agent.set_extensions("plain", &[KnownExtension::FileRefs]);
    let list = app.list_agents(&person("alice@example.com")).await.unwrap();
    assert_eq!(
        modes(&list, "plain"),
        Some(vec!["text/plain".to_owned(), "image/*".to_owned()])
    );

    // and a card that changed is read again
    w.agent.set_input_modes("plain", &["text/plain"]);
    let list = app.list_agents(&person("alice@example.com")).await.unwrap();
    assert_eq!(modes(&list, "plain"), Some(vec!["text/plain".to_owned()]));
    assert_eq!(modes(&list, "coder"), None);
}
