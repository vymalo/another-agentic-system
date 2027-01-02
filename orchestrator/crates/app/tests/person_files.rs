//! A person's files through the application (ADR 0128, amended): upload, read and delete, scoped to
//! the caller's account and a thread they own; and the three things that reach the files from
//! outside: a thread delete, an account erase and a fork.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use orch_app::{
    App, AppConfig, AppError, AttachmentRefusal, FileLimits, ForkAt, ForkRequest, JoinedFile,
    LimitsSettings, MAX_PARTS, NewThread, PART_NAME, PartsOfFile, Policy, RoleGrant,
};
use orch_core::{Actor, EventBody, MessagePart, ThreadId, ThreadState, UserId, UserMessageData};
use orch_ports::memory::{
    MemoryPersonFiles, MemoryStore, MemoryWakeup, ScriptedAgent, ScriptedModel, SeqIds,
};
use orch_ports::{
    AccountSegment, Commit, FileId, FixedRegistry, NewEvent, PersonFileKey, PortSet, Principal,
    Role, SystemClock, ThreadStore,
};
use support::*;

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
const MIB: usize = 1024 * 1024;

fn app_over(w: &World, files: MemoryPersonFiles) -> Arc<App<Ports>> {
    app_with(w, files, AppConfig::default())
}

fn app_with(w: &World, files: MemoryPersonFiles, cfg: AppConfig) -> Arc<App<Ports>> {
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
            cfg,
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

fn new_thread() -> NewThread {
    NewThread {
        title: None,
        target: target("plain"),
        text: "hi".to_owned(),
    }
}

/// A thread id the orchestrator holds nothing for: a device's own.
fn device_thread() -> ThreadId {
    ThreadId(uuid::Uuid::from_u128(0xd1d1_d1d1))
}

fn key(user: &str, thread: ThreadId, sha256: &[u8; 32]) -> PersonFileKey {
    PersonFileKey::new(
        AccountSegment::of(UserId::new(user).as_str()),
        FileId::new(thread, *sha256),
    )
}

fn sha(bytes: &[u8]) -> [u8; 32] {
    orch_ports::ArtifactMeta::of("x/y", None, bytes).sha256
}

#[tokio::test]
async fn a_file_is_kept_under_the_callers_account_and_read_back() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap();

    let kept = app
        .store_person_file(&alice, t.id, Some("dir/shot.png"), Some("image/png"), PNG)
        .await
        .unwrap();
    assert_eq!(kept.media_type, "image/png");
    assert_eq!(kept.filename.as_deref(), Some("shot.png"));
    assert_eq!(kept.size, PNG.len() as u64);
    assert_eq!(kept.id, FileId::new(t.id, sha(PNG)));
    assert_eq!(
        kept.id.to_string(),
        format!("file-{}-{}", t.id, kept.sha256)
    );
    assert!(files.contains(&key("alice@example.com", t.id, &sha(PNG))));

    let (meta, bytes) = app
        .read_person_file(&alice, t.id, &kept.sha256)
        .await
        .unwrap();
    assert_eq!(&bytes[..], PNG);
    assert_eq!(meta.media_type, "image/png");
    assert_eq!(meta.filename.as_deref(), Some("shot.png"));
}

#[tokio::test]
async fn a_voice_note_is_kept_as_audio_by_its_bytes_and_read_back() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap();
    let mut note = b"OggS\0\x02".to_vec();
    note.extend_from_slice(&[0; 20]);
    note.extend_from_slice(&[1, 19]);
    note.extend_from_slice(b"OpusHead\x01\x01");
    note.extend_from_slice(&[0; 40]);

    let kept = app
        .store_person_file(&alice, t.id, Some("note.ogg"), Some("audio/ogg"), &note)
        .await
        .unwrap();
    assert_eq!(kept.media_type, "audio/ogg");
    let (meta, bytes) = app
        .read_person_file(&alice, t.id, &kept.sha256)
        .await
        .unwrap();
    assert_eq!(&bytes[..], &note[..]);
    assert_eq!(meta.media_type, "audio/ogg");

    // the same name over other bytes is not audio
    let fake = app
        .store_person_file(
            &alice,
            t.id,
            Some("note.ogg"),
            Some("audio/ogg"),
            &[0xff, 0xfe, 0x00],
        )
        .await
        .unwrap();
    assert_eq!(fake.media_type, "application/octet-stream");
}

#[tokio::test]
async fn the_same_bytes_are_one_file_with_one_id() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap();
    let a = app
        .store_person_file(&alice, t.id, None, None, b"hello")
        .await
        .unwrap();
    let b = app
        .store_person_file(&alice, t.id, None, None, b"hello")
        .await
        .unwrap();
    assert_eq!(a, b);
    assert_eq!(files.len(), 1);
}

#[tokio::test]
async fn the_type_comes_from_the_bytes_and_not_from_the_client() {
    let w = World::new();
    let app = app_over(&w, MemoryPersonFiles::new());
    let alice = person("alice@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap();
    // a script that says it is a PDF, and an image that is not one
    let html = app
        .store_person_file(
            &alice,
            t.id,
            Some("a.pdf"),
            Some("application/pdf"),
            b"<script>1</script>",
        )
        .await
        .unwrap();
    assert_eq!(html.media_type, "text/plain");
    let bin = app
        .store_person_file(
            &alice,
            t.id,
            None,
            Some("image/png"),
            b"\0\x01\x02 not an image",
        )
        .await
        .unwrap();
    assert_eq!(bin.media_type, "application/octet-stream");
    let pdf = app
        .store_person_file(&alice, t.id, None, None, b"%PDF-1.7 body")
        .await
        .unwrap();
    assert_eq!(pdf.media_type, "application/pdf");
    // a type that is not one type/subtype, and a name that is not usable, are refused
    assert!(matches!(
        app.store_person_file(&alice, t.id, None, Some("nonsense"), b"x")
            .await,
        Err(AppError::Attachment(AttachmentRefusal::BadMediaType))
    ));
    assert!(matches!(
        app.store_person_file(&alice, t.id, Some("//"), None, b"x")
            .await,
        Err(AppError::Attachment(AttachmentRefusal::BadFilename))
    ));
}

#[tokio::test]
async fn the_size_is_checked_before_anything_is_put() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap();
    let ten = vec![b'a'; 10 * MIB];
    let kept = app
        .store_person_file(&alice, t.id, None, None, &ten)
        .await
        .unwrap();
    assert_eq!(kept.size, (10 * MIB) as u64);
    assert_eq!(files.len(), 1);
    let over = vec![b'a'; 10 * MIB + 1];
    assert!(matches!(
        app.store_person_file(&alice, t.id, None, None, &over).await,
        Err(AppError::Attachment(AttachmentRefusal::TooLarge { max })) if max == (10 * MIB) as u64
    ));
    assert!(matches!(
        app.store_person_file(&alice, t.id, None, None, b"").await,
        Err(AppError::Attachment(AttachmentRefusal::Empty))
    ));
    assert_eq!(files.len(), 1, "a refused body put nothing");
    // a deployment may lower the ceiling and never raise it
    let low = app_with(
        &w,
        MemoryPersonFiles::new(),
        AppConfig {
            files: FileLimits {
                max_file_bytes: 4,
                ..FileLimits::default()
            },
            ..AppConfig::default()
        },
    );
    assert!(matches!(
        low.store_person_file(&alice, t.id, None, None, b"12345")
            .await,
        Err(AppError::Attachment(AttachmentRefusal::TooLarge { max: 4 }))
    ));
    low.store_person_file(&alice, t.id, None, None, b"1234")
        .await
        .unwrap();
}

#[tokio::test]
async fn a_thread_that_is_not_the_callers_is_not_found_and_a_device_thread_is_accepted() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let bob = person("bob@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap();

    assert!(matches!(
        app.store_person_file(&bob, t.id, None, None, b"x").await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        app.delete_person_files(&bob, t.id).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        app.delete_person_file(&bob, t.id, &"0".repeat(64)).await,
        Err(AppError::NotFound)
    ));
    assert!(files.is_empty());

    // an id the orchestrator has never seen is a device's thread
    let kept = app
        .store_person_file(&bob, device_thread(), None, None, b"on a phone")
        .await
        .unwrap();
    assert_eq!(files.len(), 1);
    app.read_person_file(&bob, device_thread(), &kept.sha256)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_file_is_only_ever_read_from_the_callers_own_account() {
    let w = World::new();
    let app = app_over(&w, MemoryPersonFiles::new());
    let alice = person("alice@example.com");
    let bob = person("bob@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap();
    let kept = app
        .store_person_file(&alice, t.id, None, None, b"secret")
        .await
        .unwrap();
    // another person, the same thread and hash: not there
    assert!(matches!(
        app.read_person_file(&bob, t.id, &kept.sha256).await,
        Err(AppError::NotFound)
    ));
    // the same person, another thread: not there
    let other = app.create_thread(&alice, new_thread()).await.unwrap();
    assert!(matches!(
        app.read_person_file(&alice, other.id, &kept.sha256).await,
        Err(AppError::NotFound)
    ));
    // a hash that is not 64 lowercase hex digits is refused as invalid, never looked up
    for bad in ["", "abc", &kept.sha256.to_uppercase(), "../x"] {
        assert!(matches!(
            app.read_person_file(&alice, t.id, bad).await,
            Err(AppError::Invalid(_))
        ));
    }
}

#[tokio::test]
async fn a_role_without_the_permission_is_forbidden() {
    let w = World::new();
    let policy = Policy::new([(Role::new("mute"), RoleGrant::none())].into(), None).unwrap();
    let app = app_with(
        &w,
        MemoryPersonFiles::new(),
        AppConfig {
            policy,
            ..AppConfig::default()
        },
    );
    let nobody = Principal {
        subject: None,
        roles: [Role::new("mute")].into(),
        ..Principal::of(UserId::new("carol@example.com"))
    };
    let t = ThreadId(uuid::Uuid::from_u128(5));
    assert!(matches!(
        app.store_person_file(&nobody, t, None, None, b"x").await,
        Err(AppError::Forbidden { .. })
    ));
    assert!(matches!(
        app.read_person_file(&nobody, t, &"0".repeat(64)).await,
        Err(AppError::Forbidden { .. })
    ));
    assert!(matches!(
        app.delete_person_files(&nobody, t).await,
        Err(AppError::Forbidden { .. })
    ));
}

#[tokio::test]
async fn deleting_files_removes_the_callers_files_of_that_thread_only() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let bob = person("bob@example.com");
    let a = app.create_thread(&alice, new_thread()).await.unwrap();
    let b = app.create_thread(&alice, new_thread()).await.unwrap();
    let one = app
        .store_person_file(&alice, a.id, None, None, b"one")
        .await
        .unwrap();
    app.store_person_file(&alice, a.id, None, None, b"two")
        .await
        .unwrap();
    app.store_person_file(&alice, b.id, None, None, b"three")
        .await
        .unwrap();
    app.store_person_file(&bob, device_thread(), None, None, b"bob's")
        .await
        .unwrap();

    // one file, then the rest of the thread
    app.delete_person_file(&alice, a.id, &one.sha256)
        .await
        .unwrap();
    app.delete_person_file(&alice, a.id, &one.sha256)
        .await
        .unwrap();
    assert_eq!(files.len(), 3);
    assert_eq!(app.delete_person_files(&alice, a.id).await.unwrap(), 1);
    assert_eq!(app.delete_person_files(&alice, a.id).await.unwrap(), 0);
    assert_eq!(files.len(), 2, "the other thread's and bob's stay");
}

#[tokio::test]
async fn deleting_a_thread_removes_its_files() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let a = app.create_thread(&alice, new_thread()).await.unwrap();
    let b = app.create_thread(&alice, new_thread()).await.unwrap();
    app.store_person_file(&alice, a.id, None, None, b"one")
        .await
        .unwrap();
    app.store_person_file(&alice, b.id, None, None, b"two")
        .await
        .unwrap();
    // a thread must be at rest to be deleted
    quiet_thread(&w, a.id).await;
    app.delete_thread(&alice, a.id).await.unwrap();
    assert_eq!(files.len(), 1);
    assert!(files.contains(&key("alice@example.com", b.id, &sha(b"two"))));
}

#[tokio::test]
async fn an_account_erase_removes_every_file_of_the_account_and_no_other() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let bob = person("bob@example.com");
    app.store_person_file(&alice, device_thread(), None, None, b"a1")
        .await
        .unwrap();
    app.store_person_file(
        &alice,
        ThreadId(uuid::Uuid::from_u128(77)),
        None,
        None,
        b"a2",
    )
    .await
    .unwrap();
    app.store_person_file(&bob, device_thread(), None, None, b"b1")
        .await
        .unwrap();
    assert_eq!(app.erase_person_files(&alice.user).await.unwrap(), 2);
    assert_eq!(app.erase_person_files(&alice.user).await.unwrap(), 0);
    assert_eq!(files.len(), 1);
    assert!(files.contains(&key("bob@example.com", device_thread(), &sha(b"b1"))));
}

#[tokio::test]
async fn a_fork_copies_the_files_its_copied_messages_name() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap();
    let kept = app
        .store_person_file(&alice, t.id, Some("n.txt"), None, b"notes")
        .await
        .unwrap();
    let unused = app
        .store_person_file(&alice, t.id, None, None, b"never sent")
        .await
        .unwrap();
    // the log names one of them
    let record = w.store.get_thread(None, t.id).await.unwrap().unwrap();
    let mut message = UserMessageData::new("see this");
    message.parts = vec![MessagePart::File {
        sha256: kept.sha256.clone(),
        size: kept.size,
        media_type: kept.media_type.clone(),
        filename: kept.filename.clone(),
    }];
    let last = record.last_seq + 1;
    w.store
        .commit(
            t.id,
            record.version,
            Commit {
                new_state: ThreadState::Done,
                job: None,
                events: vec![NewEvent {
                    at: jiff::Timestamp::now(),
                    actor: Actor::user(&alice.user),
                    body: EventBody::UserMessage(message),
                    idempotency_key: None,
                }],
                outbox: vec![],
                binding: None,
                now: jiff::Timestamp::now(),
                lease: None,
                watches: vec![],
                timers: vec![],
                inbox: None,
                finishes_outbox: None,
                title: None,
                description: None,
                sharing: None,
                skip_unsent_delegates: false,
            },
        )
        .await
        .unwrap();

    let forked = app
        .fork_thread(
            &alice,
            t.id,
            ForkRequest {
                at: ForkAt::AfterTurn {
                    seq: last,
                    first: None,
                },
                target: None,
                id: None,
            },
        )
        .await
        .unwrap();
    let fork = forked.thread.id;
    // the fork reads the file the message names, as its own; the parent keeps its own copy; a file
    // no message names is not carried over
    app.read_person_file(&alice, fork, &kept.sha256)
        .await
        .unwrap();
    app.read_person_file(&alice, t.id, &kept.sha256)
        .await
        .unwrap();
    assert!(matches!(
        app.read_person_file(&alice, fork, &unused.sha256).await,
        Err(AppError::NotFound)
    ));
    // a file that was replaced goes along as its newer version
    let newer = app
        .store_person_file(&alice, t.id, Some("n2.txt"), None, b"newer notes")
        .await
        .unwrap();
    app.replace_my_file(&alice, &kept.sha256, newer.id)
        .await
        .unwrap();
    let at = ForkAt::AfterTurn {
        seq: last,
        first: None,
    };
    let request = ForkRequest {
        at,
        target: None,
        id: None,
    };
    let later = app.fork_thread(&alice, t.id, request).await.unwrap();
    app.read_person_file(&alice, later.thread.id, &newer.sha256)
        .await
        .unwrap();
    // the first fork had the older one and has the newer one now
    let kept = newer;
    // and deleting the parent leaves the fork's file
    quiet_thread(&w, t.id).await;
    app.delete_thread(&alice, t.id).await.unwrap();
    app.read_person_file(&alice, fork, &kept.sha256)
        .await
        .unwrap();
}

/// Puts the thread at rest, so it can be deleted.
async fn quiet_thread(w: &World, id: ThreadId) {
    let record = w.store.get_thread(None, id).await.unwrap().unwrap();
    if record.state == ThreadState::Done {
        return;
    }
    w.store
        .commit(
            id,
            record.version,
            Commit {
                new_state: ThreadState::Done,
                job: None,
                events: vec![],
                outbox: vec![],
                binding: None,
                now: jiff::Timestamp::now(),
                lease: None,
                watches: vec![],
                timers: vec![],
                inbox: None,
                finishes_outbox: None,
                title: None,
                description: None,
                sharing: None,
                skip_unsent_delegates: false,
            },
        )
        .await
        .unwrap();
}

fn storage_rule(max: u64, to: orch_ports::Applies) -> orch_ports::LimitRule {
    orch_ports::LimitRule {
        resource: orch_ports::LimitResource::FileStorage,
        window: None,
        max,
        applies_to: to,
        on_exceed: orch_ports::OnExceed::Refuse,
        wait: None,
    }
}

fn limited(
    w: &World,
    files: MemoryPersonFiles,
    rules: Vec<orch_ports::LimitRule>,
) -> Arc<App<Ports>> {
    let table = orch_ports::LimitTable::new(
        rules,
        std::collections::BTreeMap::new(),
        std::collections::BTreeMap::new(),
    )
    .unwrap();
    app_with(
        w,
        files,
        AppConfig {
            limits: Some(LimitsSettings::new(
                table,
                orch_ports::memory::MemoryProfileAssignments::new(),
            )),
            ..AppConfig::default()
        },
    )
}

#[tokio::test]
async fn the_file_storage_meter_refuses_the_file_that_would_pass_the_rule_and_keeps_nothing() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let max = (PNG.len() * 2 + 3) as u64;
    let app = limited(
        &w,
        files.clone(),
        vec![storage_rule(max, orch_ports::Applies::Default)],
    );
    let alice = person("alice@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap();

    app.store_person_file(&alice, t.id, None, Some("image/png"), PNG)
        .await
        .unwrap();
    let mut second = PNG.to_vec();
    second.push(1);
    app.store_person_file(&alice, t.id, None, Some("image/png"), &second)
        .await
        .unwrap();
    // the same bytes again are one file: they add nothing and are never refused for size
    app.store_person_file(&alice, t.id, None, Some("image/png"), PNG)
        .await
        .unwrap();
    // two bytes more than the room left
    let mut third = PNG.to_vec();
    third.extend_from_slice(&[2, 2, 2, 2]);
    let error = app
        .store_person_file(&alice, t.id, None, Some("image/png"), &third)
        .await
        .unwrap_err();
    let AppError::LimitReached {
        limit,
        in_use,
        max: rule_max,
        retry_after,
    } = error
    else {
        panic!("{error:?}");
    };
    assert_eq!(limit, "file_storage_bytes");
    assert_eq!(in_use, Some((PNG.len() * 2 + 1) as u64));
    assert_eq!(rule_max, max);
    assert!(retry_after.as_secs() >= 1);
    assert!(!files.contains(&key("alice@example.com", t.id, &sha(&third))));
    // another person has their own room
    let bob = person("bob@example.com");
    let tb = app.create_thread(&bob, new_thread()).await.unwrap();
    app.store_person_file(&bob, tb.id, None, Some("image/png"), &third)
        .await
        .unwrap();
    // erasing a file gives the room back
    app.delete_person_files(&alice, t.id).await.unwrap();
    app.store_person_file(&alice, t.id, None, Some("image/png"), &third)
        .await
        .unwrap();
}

#[tokio::test]
async fn without_a_file_storage_rule_nothing_is_counted() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    // limits are on, with a rule for another resource only
    let app = limited(
        &w,
        files,
        vec![orch_ports::LimitRule {
            resource: orch_ports::LimitResource::Threads,
            window: None,
            max: 100,
            applies_to: orch_ports::Applies::Default,
            on_exceed: orch_ports::OnExceed::Refuse,
            wait: None,
        }],
    );
    let alice = person("alice@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap();
    app.store_person_file(&alice, t.id, None, Some("image/png"), PNG)
        .await
        .unwrap();
}

/// The hash of some bytes, as a call names it.
fn hash(bytes: &[u8]) -> String {
    FileId::new(device_thread(), sha(bytes)).sha256_hex()
}

/// Asks for the file `whole` made of `parts`, as a PNG with a name.
async fn join(
    app: &App<Ports>,
    who: &Principal,
    thread: ThreadId,
    parts: &[&[u8]],
    whole: &[u8],
) -> Result<JoinedFile, AppError> {
    let parts: Vec<String> = parts.iter().map(|part| hash(part)).collect();
    let file = PartsOfFile {
        parts: &parts,
        sha256: &hash(whole),
        filename: Some("shot.png"),
        media_type: Some("image/png"),
    };
    app.join_person_file(who, thread, file).await
}

async fn send_part(app: &App<Ports>, who: &Principal, thread: ThreadId, part: &[u8]) {
    app.store_person_file(who, thread, Some(PART_NAME), None, part)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_file_sent_in_parts_becomes_one_file_and_a_broken_upload_goes_on() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap().id;
    let (a, b) = PNG.split_at(10);

    // The network broke after the first part: the answer names the one to send, and nothing is kept.
    send_part(&app, &alice, t, a).await;
    assert_eq!(
        join(&app, &alice, t, &[a, b], PNG).await.unwrap(),
        JoinedFile::Missing(vec![hash(b)])
    );
    assert_eq!(files.len(), 1);

    send_part(&app, &alice, t, b).await;
    let first = join(&app, &alice, t, &[a, b], PNG).await.unwrap();
    let JoinedFile::Kept(kept) = &first else {
        panic!("{first:?}");
    };
    // It is what one upload would have made: the type is read from the whole.
    assert_eq!(kept.media_type, "image/png");
    assert_eq!(kept.filename.as_deref(), Some("shot.png"));
    assert_eq!(kept.sha256, hash(PNG));
    let (_, bytes) = app.read_person_file(&alice, t, &hash(PNG)).await.unwrap();
    assert_eq!(&bytes[..], PNG);
    assert_eq!(files.len(), 1, "the parts are gone");

    // The answer was lost: asked again, it is the same file.
    assert_eq!(join(&app, &alice, t, &[a, b], PNG).await.unwrap(), first);
}

#[tokio::test]
async fn parts_that_are_not_the_file_are_refused_and_a_file_of_the_person_is_never_taken_as_a_part()
{
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let app = app_over(&w, files.clone());
    let alice = person("alice@example.com");
    let t = app.create_thread(&alice, new_thread()).await.unwrap().id;
    let (a, b) = PNG.split_at(10);
    // The first part is also a file the person attached.
    app.store_person_file(&alice, t, Some("mine.bin"), None, a)
        .await
        .unwrap();
    send_part(&app, &alice, t, b).await;

    // In another order they are another file.
    assert!(matches!(
        join(&app, &alice, t, &[b, a], PNG).await,
        Err(AppError::Invalid(_))
    ));
    assert_eq!(files.len(), 2);

    let joined = join(&app, &alice, t, &[a, b], PNG).await.unwrap();
    assert!(matches!(joined, JoinedFile::Kept(_)));
    assert!(app.read_person_file(&alice, t, &hash(a)).await.is_ok());
    assert!(app.read_person_file(&alice, t, &hash(b)).await.is_err());

    // One part, or too many, is no file in parts.
    let many = vec![a; MAX_PARTS + 1];
    for parts in [&[a][..], &many] {
        assert!(matches!(
            join(&app, &alice, t, parts, PNG).await,
            Err(AppError::Invalid(_))
        ));
    }
}

#[tokio::test]
async fn a_joined_file_keeps_to_the_ceiling_and_to_its_owner() {
    let w = World::new();
    let files = MemoryPersonFiles::new();
    let cfg = AppConfig {
        files: FileLimits {
            max_file_bytes: 12,
            ..FileLimits::default()
        },
        ..AppConfig::default()
    };
    let app = app_with(&w, files.clone(), cfg);
    let (alice, bob) = (person("alice@example.com"), person("bob@example.com"));
    let t = app.create_thread(&alice, new_thread()).await.unwrap().id;
    let (a, b) = (&b"0123456789"[..], &b"abcdefghij"[..]);
    send_part(&app, &alice, t, a).await;
    send_part(&app, &alice, t, b).await;

    assert!(matches!(
        join(&app, &alice, t, &[a, b], b"0123456789abcdefghij").await,
        Err(AppError::Attachment(AttachmentRefusal::TooLarge {
            max: 12
        }))
    ));
    // Alice's thread is not there for Bob, and in a thread of a device Alice's parts are not either.
    assert!(matches!(
        join(&app, &bob, t, &[a, b], PNG).await,
        Err(AppError::NotFound)
    ));
    let JoinedFile::Missing(missing) = join(&app, &bob, device_thread(), &[a, b], PNG)
        .await
        .unwrap()
    else {
        panic!("Bob has no parts");
    };
    assert_eq!(missing.len(), 2);
    assert_eq!(files.len(), 2);
}
