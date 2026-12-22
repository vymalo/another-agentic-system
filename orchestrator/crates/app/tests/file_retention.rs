//! The file age sweep (`retention.filesDays`, default 90; ADR 0094, slice R5): a thread idle past
//! the age loses its files and the API answers "erased" for them; a thread that is still used keeps
//! its files; the age counts from the thread's last activity, not from the upload; `forever`
//! removes nothing; a removal that fails is tried again; a thread that changed since the sweep read
//! it is left alone.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use bytes::Bytes;
use jiff::{SignedDuration, Timestamp};
use orch_app::{App, AppConfig, AppError, DEFAULT_RETENTION_DAYS, RetentionSettings};
use orch_core::{
    Actor, AgentId, AgentTarget, EventBody, RetentionClass, ThreadId, ThreadState, UserId,
    UserMessageData,
};
use orch_ports::memory::{
    FixedClock, MemoryArtifacts, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    ArtifactError, ArtifactKey, ArtifactMeta, ArtifactStore, ByteStream, Commit, NewEvent,
    NewThreadRecord, PortSet, Principal, RefuseAll, Role, StoreError, ThreadStore,
};
use orch_workers::{FileSweepConfig, FileSweepWorker};
use support::{alice, directory};
use uuid::Uuid;

/// A store that refuses the first `failures` removals of a thread's files and then behaves. While
/// `resumed` holds a file, the next removal first puts it: the thread was resumed between the
/// sweep's mark and its removal, and wrote.
#[derive(Clone)]
struct Flaky {
    inner: MemoryArtifacts,
    failures: Arc<AtomicU32>,
    resumed: Arc<tokio::sync::Mutex<Option<(ArtifactKey, Bytes, ArtifactMeta)>>>,
}

impl Flaky {
    async fn resume(&self) {
        if let Some((key, bytes, meta)) = self.resumed.lock().await.take() {
            self.inner.put_at(&key, bytes, &meta, now()).unwrap();
        }
    }
}

impl ArtifactStore for Flaky {
    async fn put(
        &self,
        key: &ArtifactKey,
        bytes: Bytes,
        meta: &ArtifactMeta,
    ) -> Result<(), ArtifactError> {
        self.inner.put(key, bytes, meta).await
    }
    async fn get(
        &self,
        key: &ArtifactKey,
    ) -> Result<Option<(ArtifactMeta, ByteStream)>, ArtifactError> {
        self.inner.get(key).await
    }
    async fn delete(&self, key: &ArtifactKey) -> Result<(), ArtifactError> {
        self.inner.delete(key).await
    }
    async fn copy(&self, from: &ArtifactKey, to: &ArtifactKey) -> Result<(), ArtifactError> {
        self.inner.copy(from, to).await
    }
    async fn delete_prefix(&self, thread: ThreadId) -> Result<u64, ArtifactError> {
        if self
            .failures
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok()
        {
            return Err(ArtifactError::unavailable("the bucket is down"));
        }
        self.inner.delete_prefix(thread).await
    }
    async fn delete_prefix_older(
        &self,
        thread: ThreadId,
        before: Timestamp,
    ) -> Result<u64, ArtifactError> {
        if self
            .failures
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok()
        {
            return Err(ArtifactError::unavailable("the bucket is down"));
        }
        self.resume().await;
        self.inner.delete_prefix_older(thread, before).await
    }
}

type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    FixedClock,
    SeqIds,
    orch_ports::NoModel,
    orch_ports::FixedRegistry,
    RefuseAll,
    Flaky,
>;

const NOW: &str = "2026-10-28T12:00:00Z";

fn now() -> Timestamp {
    NOW.parse().unwrap()
}

fn days_ago(days: i64) -> Timestamp {
    now() - SignedDuration::from_hours(24 * days)
}

struct World {
    store: MemoryStore,
    files: MemoryArtifacts,
    failures: Arc<AtomicU32>,
    resumed: Arc<tokio::sync::Mutex<Option<(ArtifactKey, Bytes, ArtifactMeta)>>>,
}

fn world() -> World {
    World {
        store: MemoryStore::new(),
        files: MemoryArtifacts::new(),
        failures: Arc::new(AtomicU32::new(0)),
        resumed: Arc::default(),
    }
}

fn app(w: &World, retention: RetentionSettings) -> Arc<App<Ports>> {
    let directory = directory();
    Arc::new(
        App::new(
            PortSet {
                artifacts: Flaky {
                    inner: w.files.clone(),
                    failures: Arc::clone(&w.failures),
                    resumed: Arc::clone(&w.resumed),
                },
                store: w.store.clone(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: FixedClock::new(now()),
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: RefuseAll,
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig {
                retention,
                ..AppConfig::default()
            },
        )
        .expect("a valid configuration"),
    )
}

/// What the counter `retention_removed_total{class}` says for `class`.
fn removed(app: &App<Ports>, class: RetentionClass) -> u64 {
    app.retention_stats()
        .removed
        .into_iter()
        .find_map(|(c, n)| (c == class).then_some(n))
        .unwrap()
}

fn worker(app: &Arc<App<Ports>>) -> Arc<FileSweepWorker<App<Ports>>> {
    FileSweepWorker::new(
        Arc::clone(app),
        FileSweepConfig {
            batch: 2,
            ..FileSweepConfig::default()
        },
    )
}

fn alice_principal() -> Principal {
    Principal {
        subject: None,
        roles: [Role::new("user")].into_iter().collect(),
        ..Principal::of(alice())
    }
}

/// A thread of alice's in `state` whose only event was `age_days` days before `NOW`, with one file
/// in the store; the thread and the file's hash.
async fn thread_with_file(w: &World, state: ThreadState, age_days: i64) -> (ThreadId, String) {
    let id = ThreadId(Uuid::now_v7());
    let at = days_ago(age_days);
    let owner: UserId = alice();
    w.store
        .create_thread(
            NewThreadRecord {
                id,
                owner: owner.clone(),
                title: "t".into(),
                description: None,
                target: AgentTarget {
                    agent_id: AgentId::new("coder"),
                    release: None,
                },
                context_id: None,
                rail_parent: None,
                child_of: None,
                now: at,
                temporary: false,
                main: false,
                hook: None,
            },
            Commit {
                new_state: state,
                job: None,
                events: vec![NewEvent {
                    at,
                    actor: Actor::user(&owner),
                    body: EventBody::UserMessage(UserMessageData::new("hi")),
                    idempotency_key: None,
                }],
                outbox: Vec::new(),
                binding: None,
                now: at,
                lease: None,
                watches: Vec::new(),
                timers: Vec::new(),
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
    let bytes = Bytes::from(format!("file of {id}"));
    let meta = ArtifactMeta::of("text/plain", Some("note.txt".to_owned()), &bytes);
    let key = ArtifactKey::new(id, meta.sha256);
    // kept when the thread was used, as a file of that time is
    w.files.put_at(&key, bytes, &meta, at).unwrap();
    (id, key.sha256_hex())
}

async fn read(app: &App<Ports>, thread: ThreadId, sha: &str) -> Result<(), AppError> {
    app.open_artifact(&alice_principal(), thread, sha)
        .await
        .map(|_| ())
}

#[tokio::test]
async fn an_idle_thread_loses_its_files_and_they_answer_erased() {
    assert_eq!(DEFAULT_RETENTION_DAYS, 90);
    assert_eq!(RetentionSettings::default().files_days, Some(90));
    let w = world();
    // three idle threads (a batch of 2 goes on to the next), one young, one that works
    let mut old = Vec::new();
    for age in [91, 120, 400] {
        old.push(thread_with_file(&w, ThreadState::Done, age).await);
    }
    let young = thread_with_file(&w, ThreadState::Done, 89).await;
    let working = thread_with_file(&w, ThreadState::Working, 300).await;
    let app = app(&w, RetentionSettings::default());

    let outcome = worker(&app).sweep().await;
    assert_eq!((outcome.threads, outcome.files), (3, 3));

    for (thread, sha) in &old {
        assert!(matches!(
            read(&app, *thread, sha).await,
            Err(AppError::FileErased)
        ));
        // the thread itself stays, with its log
        assert!(w.store.get_thread(None, *thread).await.unwrap().is_some());
    }
    for (thread, sha) in [&young, &working] {
        read(&app, *thread, sha).await.unwrap();
    }
    let again = worker(&app).sweep().await;
    assert_eq!((again.threads, again.files), (0, 0), "nothing is left");
    assert_eq!(removed(&app, RetentionClass::FilesByAge), 3);
    assert_eq!(removed(&app, RetentionClass::OrphanFiles), 0);
}

#[tokio::test]
async fn a_file_that_never_was_is_not_found_in_a_thread_that_kept_its_files() {
    let w = world();
    let (young, _) = thread_with_file(&w, ThreadState::Done, 10).await;
    let app = app(&w, RetentionSettings::default());
    worker(&app).sweep().await;
    assert!(matches!(
        read(&app, young, &"0".repeat(64)).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn the_age_counts_from_the_threads_last_activity_not_the_upload() {
    let w = world();
    // the file was uploaded long ago, but the thread was used 5 days ago
    let (thread, sha) = thread_with_file(&w, ThreadState::Done, 200).await;
    let record = w.store.get_thread(None, thread).await.unwrap().unwrap();
    w.store
        .commit(
            thread,
            record.version,
            Commit {
                new_state: ThreadState::Done,
                job: None,
                events: vec![NewEvent {
                    at: days_ago(5),
                    actor: Actor::user(&alice()),
                    body: EventBody::UserMessage(UserMessageData::new("still here")),
                    idempotency_key: None,
                }],
                outbox: Vec::new(),
                binding: None,
                now: days_ago(5),
                lease: None,
                watches: Vec::new(),
                timers: Vec::new(),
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
    let app = app(&w, RetentionSettings::default());
    assert_eq!(worker(&app).sweep().await.threads, 0);
    read(&app, thread, &sha).await.unwrap();
}

#[tokio::test]
async fn forever_and_a_shorter_age_are_honoured() {
    let w = world();
    let (thread, sha) = thread_with_file(&w, ThreadState::Done, 400).await;
    let forever = app(
        &w,
        RetentionSettings {
            files_days: None,
            ..RetentionSettings::default()
        },
    );
    assert_eq!(worker(&forever).sweep().await.threads, 0);
    read(&forever, thread, &sha).await.unwrap();

    let (month_old, month_sha) = thread_with_file(&w, ThreadState::Done, 31).await;
    let short = app(
        &w,
        RetentionSettings {
            files_days: Some(30),
            ..RetentionSettings::default()
        },
    );
    assert_eq!(worker(&short).sweep().await.threads, 2);
    assert!(matches!(
        read(&short, month_old, &month_sha).await,
        Err(AppError::FileErased)
    ));
}

#[tokio::test]
async fn a_removal_that_fails_is_tried_again_and_the_mark_is_already_there() {
    let w = world();
    let (thread, sha) = thread_with_file(&w, ThreadState::Done, 100).await;
    w.failures.store(1, Ordering::SeqCst);
    let app = app(&w, RetentionSettings::default());

    // the bucket is down: the pass erases nothing, the file is still there, and the mark is set
    assert_eq!(worker(&app).sweep().await.threads, 0);
    assert!(w.store.files_erased(thread).await.unwrap());
    read(&app, thread, &sha).await.unwrap();

    // the next pass finishes the erasure
    assert_eq!(worker(&app).sweep().await.threads, 1);
    assert!(matches!(
        read(&app, thread, &sha).await,
        Err(AppError::FileErased)
    ));
    assert_eq!(worker(&app).sweep().await.threads, 0);
}

#[tokio::test]
async fn a_thread_that_changed_since_it_was_read_keeps_its_files() {
    let w = world();
    let (thread, sha) = thread_with_file(&w, ThreadState::Done, 100).await;
    // the sweep read the thread as idle since 100 days ago; it has been touched since
    let record = w.store.get_thread(None, thread).await.unwrap().unwrap();
    w.store
        .commit(
            thread,
            record.version,
            Commit {
                new_state: ThreadState::Done,
                job: None,
                events: vec![NewEvent {
                    at: days_ago(1),
                    actor: Actor::user(&alice()),
                    body: EventBody::UserMessage(UserMessageData::new("back")),
                    idempotency_key: None,
                }],
                outbox: Vec::new(),
                binding: None,
                now: days_ago(1),
                lease: None,
                watches: Vec::new(),
                timers: Vec::new(),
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
    assert!(
        !w.store
            .mark_files_erased(thread, days_ago(100), now())
            .await
            .unwrap()
    );
    assert!(!w.store.files_erased(thread).await.unwrap());
    let app = app(&w, RetentionSettings::default());
    read(&app, thread, &sha).await.unwrap();
}

#[tokio::test]
async fn deleting_a_thread_takes_its_mark_with_it() {
    let w = world();
    let (thread, _) = thread_with_file(&w, ThreadState::Done, 100).await;
    let app = app(&w, RetentionSettings::default());
    assert_eq!(worker(&app).sweep().await.threads, 1);
    assert!(w.store.files_erased(thread).await.unwrap());
    app.delete_thread(&alice_principal(), thread).await.unwrap();
    assert!(!w.store.files_erased(thread).await.unwrap());
}

/// ADR 0094, slice R7: with `retention.files: bucket` the bucket's lifecycle rule ages files out, so a
/// pass of this sweep removes nothing, however old the thread is.
#[tokio::test]
async fn in_the_bucket_mode_no_age_sweep_removes_a_file() {
    let w = world();
    let (thread, sha) = thread_with_file(&w, ThreadState::Done, 4000).await;
    let bucket = app(
        &w,
        RetentionSettings {
            files_in_bucket: true,
            ..RetentionSettings::default()
        },
    );
    assert_eq!(worker(&bucket).sweep().await.threads, 0);
    read(&bucket, thread, &sha).await.unwrap();

    // the same thread under the orchestrator's own sweep is erased
    let own = app(&w, RetentionSettings::default());
    assert_eq!(worker(&own).sweep().await.threads, 1);
    assert!(matches!(
        read(&own, thread, &sha).await,
        Err(AppError::FileErased)
    ));
}

#[tokio::test]
async fn a_file_written_while_the_sweep_erases_is_kept() {
    let w = world();
    let (thread, old_sha) = thread_with_file(&w, ThreadState::Done, 100).await;
    let bytes = Bytes::from_static(b"written by the resumed turn");
    let meta = ArtifactMeta::of("text/plain", Some("new.txt".to_owned()), &bytes);
    let key = ArtifactKey::new(thread, meta.sha256);
    *w.resumed.lock().await = Some((key, bytes, meta));
    let app = app(&w, RetentionSettings::default());

    let outcome = worker(&app).sweep().await;

    assert_eq!(
        (outcome.threads, outcome.files),
        (1, 1),
        "the old file only"
    );
    read(&app, thread, &key.sha256_hex()).await.unwrap();
    assert!(matches!(
        read(&app, thread, &old_sha).await,
        Err(AppError::FileErased)
    ));
}

#[tokio::test]
async fn files_removed_are_counted_once_when_recording_the_removal_fails() {
    let w = world();
    thread_with_file(&w, ThreadState::Done, 100).await;
    w.store
        .fail_next_finish_files_erased(1, || StoreError::unavailable("the database is down"));
    let app = app(&w, RetentionSettings::default());

    let first = worker(&app).sweep().await;
    assert_eq!(
        (first.threads, first.files),
        (0, 1),
        "the file is gone; the thread is not finished"
    );
    assert_eq!(removed(&app, RetentionClass::FilesByAge), 1);

    let second = worker(&app).sweep().await;
    assert_eq!((second.threads, second.files), (1, 0));
    assert_eq!(removed(&app, RetentionClass::FilesByAge), 1, "counted once");
}
