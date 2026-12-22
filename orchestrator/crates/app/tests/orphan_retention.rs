//! The orphan sweep (`retention.orphanFilesDays`, default 90; ADR 0094, slice R6): an object that
//! no artifact of the log names, older than the age, is removed; a named object stays, whatever its
//! age; an object younger than the age is never touched; the objects of a deleted thread go, and
//! those of a thread whose job is running do not; `forever` removes nothing; a store that cannot
//! list removes nothing; a failure is tried again.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use bytes::Bytes;
use jiff::{SignedDuration, Timestamp};
use orch_app::{App, AppConfig, RetentionSettings};
use orch_core::{
    Actor, AgentId, AgentTarget, ArtifactData, EventBody, FileRef, RetentionClass, ThreadId,
    ThreadState, UserId, UserMessageData,
};
use orch_ports::memory::{
    FixedClock, MemoryArtifacts, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    ArtifactError, ArtifactKey, ArtifactListing, ArtifactMeta, ArtifactStore, ByteStream, Commit,
    NewEvent, NewThreadRecord, PortSet, RefuseAll, ThreadStore,
};
use orch_workers::{OrphanSweepConfig, OrphanSweepWorker};
use support::{alice, directory};
use uuid::Uuid;

/// The memory store with a switch for each way a bucket can fail a sweep: a listing that fails, one
/// that is not supported, and a removal that fails.
#[derive(Clone)]
struct Switched {
    inner: MemoryArtifacts,
    list: Arc<tokio::sync::Mutex<Listing>>,
    failing_deletes: Arc<std::sync::atomic::AtomicU32>,
}

#[derive(Clone, Copy, PartialEq)]
enum Listing {
    Works,
    Fails,
    Unsupported,
}

impl ArtifactStore for Switched {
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
        if self
            .failing_deletes
            .fetch_update(
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::SeqCst,
                |n| n.checked_sub(1),
            )
            .is_ok()
        {
            return Err(ArtifactError::unavailable("the bucket is down"));
        }
        self.inner.delete(key).await
    }
    async fn copy(&self, from: &ArtifactKey, to: &ArtifactKey) -> Result<(), ArtifactError> {
        self.inner.copy(from, to).await
    }
    async fn delete_prefix(&self, thread: ThreadId) -> Result<u64, ArtifactError> {
        self.inner.delete_prefix(thread).await
    }
    async fn delete_prefix_older(
        &self,
        thread: ThreadId,
        before: jiff::Timestamp,
    ) -> Result<u64, ArtifactError> {
        self.inner.delete_prefix_older(thread, before).await
    }
    async fn list_older(
        &self,
        before: Timestamp,
        after: Option<ArtifactKey>,
        limit: u32,
    ) -> Result<Vec<ArtifactListing>, ArtifactError> {
        match *self.list.lock().await {
            Listing::Works => self.inner.list_older(before, after, limit).await,
            Listing::Fails => Err(ArtifactError::unavailable("the bucket is down")),
            Listing::Unsupported => Err(ArtifactError::Unsupported),
        }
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
    Switched,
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
    switched: Switched,
}

fn world() -> World {
    let files = MemoryArtifacts::new();
    World {
        store: MemoryStore::new(),
        switched: Switched {
            inner: files.clone(),
            list: Arc::new(tokio::sync::Mutex::new(Listing::Works)),
            failing_deletes: Arc::default(),
        },
        files,
    }
}

fn app(w: &World, retention: RetentionSettings) -> Arc<App<Ports>> {
    let directory = directory();
    Arc::new(
        App::new(
            PortSet {
                artifacts: w.switched.clone(),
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

fn worker(app: &Arc<App<Ports>>) -> Arc<OrphanSweepWorker<App<Ports>>> {
    OrphanSweepWorker::new(
        Arc::clone(app),
        OrphanSweepConfig {
            batch: 2,
            ..OrphanSweepConfig::default()
        },
    )
}

fn commit(at: Timestamp, state: ThreadState, events: Vec<EventBody>) -> Commit {
    Commit {
        new_state: state,
        job: None,
        events: events
            .into_iter()
            .map(|body| NewEvent {
                at,
                actor: Actor::user(&alice()),
                body,
                idempotency_key: None,
            })
            .collect(),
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
    }
}

/// A thread of alice's in `state`, whose log says `events`.
async fn thread(w: &World, state: ThreadState, events: Vec<EventBody>) -> ThreadId {
    let id = ThreadId(Uuid::now_v7());
    let owner: UserId = alice();
    let at = days_ago(1);
    let mut all = vec![EventBody::UserMessage(UserMessageData::new("hi"))];
    all.extend(events);
    w.store
        .create_thread(
            NewThreadRecord {
                id,
                owner,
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
            commit(at, state, all),
        )
        .await
        .unwrap();
    id
}

/// An object in the store for `thread`, kept `age_days` days before `NOW`; its key.
fn object(w: &World, thread: ThreadId, content: &str, age_days: i64) -> ArtifactKey {
    let bytes = Bytes::from(content.to_owned());
    let meta = ArtifactMeta::of("text/plain", None, &bytes);
    let key = meta.key(thread);
    w.files
        .put_at(&key, bytes, &meta, days_ago(age_days))
        .unwrap();
    key
}

/// The event that names the file with this content.
fn names(content: &str) -> EventBody {
    let meta = ArtifactMeta::of("text/plain", None, content.as_bytes());
    EventBody::Artifact(ArtifactData {
        name: "note.txt".into(),
        mime_type: Some("text/plain".into()),
        uri: None,
        text: None,
        file: Some(FileRef {
            sha256: ArtifactKey::new(ThreadId(Uuid::nil()), meta.sha256).sha256_hex(),
            size: content.len() as u64,
            filename: None,
        }),
    })
}

fn kept(w: &World, key: &ArtifactKey) -> bool {
    w.files.contains(key)
}

#[tokio::test]
async fn an_upload_never_named_goes_after_the_age_and_a_named_object_stays() {
    assert_eq!(RetentionSettings::default().orphan_files_days, Some(90));
    let w = world();
    let id = thread(&w, ThreadState::Done, vec![names("named")]).await;
    let named = object(&w, id, "named", 400);
    let stray = object(&w, id, "never named", 91);
    let young = object(&w, id, "uploaded a moment ago", 89);
    let app = app(&w, RetentionSettings::default());

    let outcome = worker(&app).sweep().await;
    assert_eq!(outcome.removed, 1);
    assert!(kept(&w, &named), "a named object stays, however old");
    assert!(
        !kept(&w, &stray),
        "an unnamed object older than the age goes"
    );
    assert!(
        kept(&w, &young),
        "an object younger than the age is never touched"
    );
    assert_eq!(worker(&app).sweep().await.removed, 0, "nothing is left");
    assert_eq!(removed(&app, RetentionClass::OrphanFiles), 1);
    assert_eq!(removed(&app, RetentionClass::FilesByAge), 0);
}

#[tokio::test]
async fn a_key_recreated_for_a_deleted_thread_goes_and_a_young_one_stays() {
    let w = world();
    // the thread never existed (or was erased): a still-valid URL wrote these under its key
    let gone = ThreadId(Uuid::now_v7());
    let old = object(&w, gone, "recreated", 100);
    let fresh = object(&w, gone, "recreated just now", 2);
    let app = app(&w, RetentionSettings::default());
    assert_eq!(worker(&app).sweep().await.removed, 1);
    assert!(!kept(&w, &old));
    assert!(kept(&w, &fresh));
}

#[tokio::test]
async fn a_file_named_by_a_later_message_or_a_later_page_of_the_log_stays() {
    let w = world();
    // more artifact events than one page of the log, the file named by the last of them
    let mut events: Vec<EventBody> = (0..620)
        .map(|n| names(&format!("other file {n}")))
        .collect();
    events.push(names("the last one named"));
    let id = thread(&w, ThreadState::Blocked, events).await;
    let last = object(&w, id, "the last one named", 500);
    let stray = object(&w, id, "stray", 500);
    let app = app(&w, RetentionSettings::default());
    assert_eq!(worker(&app).sweep().await.removed, 1);
    assert!(kept(&w, &last));
    assert!(!kept(&w, &stray));
}

#[tokio::test]
async fn the_objects_of_a_thread_whose_job_runs_are_left_alone() {
    let w = world();
    let working = thread(&w, ThreadState::Working, Vec::new()).await;
    let in_flight = object(&w, working, "an upload the job will name", 300);
    let app = app(&w, RetentionSettings::default());
    assert_eq!(worker(&app).sweep().await.removed, 0);
    assert!(kept(&w, &in_flight));
}

#[tokio::test]
async fn the_age_is_the_stores_time_of_the_object_and_a_copy_is_new() {
    let w = world();
    let id = thread(&w, ThreadState::Done, Vec::new()).await;
    let old = object(&w, id, "old content", 200);
    // a fork copies it to a key of a thread that is not committed yet: the copy is kept now
    let fork = ThreadId(Uuid::now_v7());
    let copy = ArtifactKey::new(fork, *old.sha256());
    w.files.copy(&old, &copy).await.unwrap();
    let app = app(&w, RetentionSettings::default());
    // the sweep reads the real wall clock for the copy (kept now, well after the fixed `NOW`)
    assert_eq!(worker(&app).sweep().await.removed, 1);
    assert!(!kept(&w, &old));
    assert!(kept(&w, &copy), "a copy is as new as the copy");
}

#[tokio::test]
async fn forever_removes_nothing_and_a_shorter_age_is_honoured() {
    let w = world();
    let id = thread(&w, ThreadState::Done, Vec::new()).await;
    let month_old = object(&w, id, "a month old", 31);
    let ancient = object(&w, id, "ancient", 4000);
    let forever = app(
        &w,
        RetentionSettings {
            orphan_files_days: None,
            ..RetentionSettings::default()
        },
    );
    assert_eq!(worker(&forever).sweep().await.removed, 0);
    assert!(kept(&w, &ancient) && kept(&w, &month_old));

    let short = app(
        &w,
        RetentionSettings {
            orphan_files_days: Some(30),
            ..RetentionSettings::default()
        },
    );
    assert_eq!(worker(&short).sweep().await.removed, 2);
}

#[tokio::test]
async fn a_failure_is_a_warning_and_the_next_pass_retries() {
    let w = world();
    let id = thread(&w, ThreadState::Done, Vec::new()).await;
    let stray = object(&w, id, "stray", 100);
    let app = app(&w, RetentionSettings::default());

    // the listing fails: nothing is removed
    *w.switched.list.lock().await = Listing::Fails;
    assert_eq!(worker(&app).sweep().await.removed, 0);
    // a store that cannot list removes nothing either
    *w.switched.list.lock().await = Listing::Unsupported;
    assert_eq!(worker(&app).sweep().await.removed, 0);
    assert!(kept(&w, &stray));

    // the removal fails once: the object is still there, and the next pass takes it
    *w.switched.list.lock().await = Listing::Works;
    w.switched
        .failing_deletes
        .store(1, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(worker(&app).sweep().await.removed, 0);
    assert!(kept(&w, &stray));
    assert_eq!(worker(&app).sweep().await.removed, 1);
    assert!(!kept(&w, &stray));
}

#[tokio::test]
async fn many_objects_are_judged_in_batches_across_threads() {
    let w = world();
    let mut strays = Vec::new();
    let mut named = Vec::new();
    for n in 0..4 {
        let id = thread(&w, ThreadState::Done, vec![names(&format!("kept {n}"))]).await;
        named.push(object(&w, id, &format!("kept {n}"), 200));
        strays.push(object(&w, id, &format!("stray {n}"), 200));
    }
    let app = app(&w, RetentionSettings::default());
    assert_eq!(worker(&app).sweep().await.removed, 4);
    assert!(strays.iter().all(|key| !kept(&w, key)));
    assert!(named.iter().all(|key| kept(&w, key)));
}

/// ADR 0094, slice R7: the orphan sweep is always the orchestrator's, in the bucket's mode too: only
/// it knows which keys an artifact names.
#[tokio::test]
async fn the_orphan_sweep_still_runs_in_the_bucket_mode() {
    let w = world();
    let id = thread(&w, ThreadState::Done, vec![names("kept")]).await;
    let named = object(&w, id, "kept", 200);
    let stray = object(&w, id, "stray", 200);
    let app = app(
        &w,
        RetentionSettings {
            files_in_bucket: true,
            ..RetentionSettings::default()
        },
    );
    assert_eq!(worker(&app).sweep().await.removed, 1);
    assert!(!kept(&w, &stray));
    assert!(kept(&w, &named));
}
