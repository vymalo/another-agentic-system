//! The orphan sweep (`retention.orphanFilesDays`, default 90; ADR 0094, slice R6): an object of the
//! artifact store that no artifact of the log names, and that the store last kept more than the age
//! ago, is removed. Two kinds of object are such orphans:
//!
//! - **an upload never named**: an agent put a file through its presigned slot (ADR 0058) and never
//!   handed it over, or the job that would have named it failed;
//! - **a key recreated for a deleted thread**: a still-valid presigned URL wrote an object under the
//!   key of a thread that was erased (ADR 0043), after the erasure had finished.
//!
//! A named object stays. **Named is decided from the log, never from the store**: a pass lists the
//! objects older than the age ([`ArtifactStore::list_older`](orch_ports::ArtifactStore)), in key
//! order, a batch at a time after a cursor, and for each thread of a batch it
//!
//! 1. leaves the thread's objects alone when the thread has a **live job** (queued, working or
//!    verifying): an upload in flight is named by the job that is running;
//! 2. reads the thread's log, and only the log, to the end and collects the hash of every file an
//!    `artifact` event or a `user_message` part names (the same set a fork copies,
//!    `orch_core::file_refs`); a log that cannot be read leaves the thread's objects;
//! 3. removes the objects of a thread **that does not exist** (a deleted thread names nothing), and
//!    those of an existing thread whose hash is not in that set.
//!
//! **The age is the store's own time of the object**, the last time the store kept it (S3's
//! `LastModified`, the modification time of the file's meta in a directory), never a time read from
//! the log or the clock of this process alone. An object younger than the age is never listed, so an
//! upload in flight, which is always young, is never touched. A copy is kept now, so the file of a
//! fork that is not committed yet is not as old as the one it copies. A put of content the store
//! already holds may keep the first time (the directory store writes nothing then); the rule that
//! covers a file handed over again is the live job of step 1, because a hand-over is made by a job.
//! An object whose time the store cannot say is never listed.
//!
//! A failed listing, log read or removal is a warning and the next pass tries again; the objects are
//! still there. Several replicas may run it at once: a removal is idempotent. It runs once when the
//! process starts and then every `retention.sweepIntervalSecs`, wherever the dispatcher runs (the
//! `worker` and `all` roles); the control-plane-only role runs none. One log line says how many
//! objects a pass removed; it names no thread, no key and no person. A store that cannot list
//! ([`ArtifactError::Unsupported`]) is a warning, and nothing is removed.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use orch_core::{EventKind, ThreadId, ThreadState, report};
use orch_ports::{ArtifactError, ArtifactKey, ArtifactStore as _, Clock, Ports, ThreadStore as _};
use tokio_util::sync::CancellationToken;

/// What the orphan sweep needs of the application.
pub trait OrphanSweep: Send + Sync + 'static {
    /// The ports the sweep lists objects, reads logs and the time from.
    type Ports: Ports;

    /// The ports.
    fn ports(&self) -> &Self::Ports;

    /// Days an object no artifact names is kept (`retention.orphanFilesDays`); `None` is `forever`.
    fn orphan_files_retention_days(&self) -> Option<u32>;

    /// A pass removed `objects` objects (for the application's counters).
    fn removed(&self, objects: u64);
}

/// Default of [`OrphanSweepConfig::interval`], seconds: ten minutes (`retention.sweepIntervalSecs`).
pub const DEFAULT_ORPHAN_SWEEP_INTERVAL_SECS: u64 = 600;
/// Default of [`OrphanSweepConfig::batch`]: objects listed and judged at a time.
pub const DEFAULT_ORPHAN_SWEEP_BATCH: u32 = 500;
/// Default of [`OrphanSweepConfig::pause`], milliseconds, between two full batches of a backlog.
pub const DEFAULT_ORPHAN_SWEEP_PAUSE_MS: u64 = 100;
/// The most batches one pass takes; a pass that has not caught up leaves the rest for the next.
const MAX_BATCHES_PER_PASS: u32 = 1000;
/// Events read at a time from a log.
const LOG_PAGE: u32 = 500;

/// Tunables of the orphan sweep.
#[derive(Debug, Clone)]
pub struct OrphanSweepConfig {
    /// How long the sweep waits between passes.
    pub interval: Duration,
    /// Objects one batch lists.
    pub batch: u32,
    /// How long a pass waits between two full batches, so a backlog is not removed in one burst.
    pub pause: Duration,
}

impl Default for OrphanSweepConfig {
    fn default() -> Self {
        OrphanSweepConfig {
            interval: Duration::from_secs(DEFAULT_ORPHAN_SWEEP_INTERVAL_SECS),
            batch: DEFAULT_ORPHAN_SWEEP_BATCH,
            pause: Duration::from_millis(DEFAULT_ORPHAN_SWEEP_PAUSE_MS),
        }
    }
}

/// What one pass did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OrphanSweepOutcome {
    /// Objects older than the age that the pass looked at.
    pub examined: u64,
    /// Objects removed from the artifact store.
    pub removed: u64,
}

/// What the sweep decides for the objects of one thread.
enum Verdict {
    /// The thread does not exist: nothing names its objects.
    Gone,
    /// The thread exists; these are the hashes its log names.
    Named(BTreeSet<String>),
    /// Not this pass's: a live job, or a log that could not be read.
    Leave,
}

/// The orphan sweep. See the module documentation.
pub struct OrphanSweepWorker<A: OrphanSweep> {
    app: Arc<A>,
    cfg: OrphanSweepConfig,
}

impl<A: OrphanSweep> OrphanSweepWorker<A> {
    /// A sweep over `app`, for the age [`OrphanSweep::orphan_files_retention_days`] gives.
    pub fn new(app: Arc<A>, cfg: OrphanSweepConfig) -> Arc<Self> {
        Arc::new(OrphanSweepWorker { app, cfg })
    }

    /// Runs until `shutdown` is cancelled: a pass now, then one every interval.
    pub async fn run(self: Arc<Self>, shutdown: CancellationToken) {
        while !shutdown.is_cancelled() {
            self.pass(&shutdown).await;
            tokio::select! {
                () = shutdown.cancelled() => break,
                () = tokio::time::sleep(self.cfg.interval) => {}
            }
        }
    }

    /// One pass to the end. [`run`](Self::run) is this in a loop; tests call it to drive the sweep
    /// with no timing involved.
    pub async fn sweep(&self) -> OrphanSweepOutcome {
        self.pass(&CancellationToken::new()).await
    }

    async fn pass(&self, shutdown: &CancellationToken) -> OrphanSweepOutcome {
        let mut done = OrphanSweepOutcome::default();
        let Some(days) = self.app.orphan_files_retention_days() else {
            return done;
        };
        let ports = self.app.ports();
        let Ok(before) = ports
            .clock()
            .now()
            .checked_sub(jiff::SignedDuration::from_hours(24 * i64::from(days)))
        else {
            return done;
        };
        let batch = self.cfg.batch.max(1);
        let mut after: Option<ArtifactKey> = None;
        for _ in 0..MAX_BATCHES_PER_PASS {
            if shutdown.is_cancelled() {
                break;
            }
            let listed = match ports.artifacts().list_older(before, after, batch).await {
                Ok(listed) => listed,
                // no store, no object
                Err(ArtifactError::NotConfigured) => return done,
                Err(ArtifactError::Unsupported) => {
                    tracing::warn!(
                        "the artifact store cannot list its objects by age; the orphan sweep removes nothing"
                    );
                    return done;
                }
                Err(e) => {
                    tracing::warn!(error = %report(&e), "the orphan sweep could not list the artifact store; the next pass will retry");
                    break;
                }
            };
            let Some(last) = listed.last() else { break };
            after = Some(last.key);
            let full = listed.len() >= batch as usize;
            done.examined += listed.len() as u64;
            done.removed += self
                .remove_orphans(listed.iter().map(|listing| listing.key))
                .await;
            if !full {
                break;
            }
            tokio::select! {
                () = shutdown.cancelled() => break,
                () = tokio::time::sleep(self.cfg.pause) => {}
            }
        }
        if done.removed > 0 {
            self.app.removed(done.removed);
            tracing::info!(
                retention_days = days,
                removed = done.removed,
                "objects that no artifact names were removed by the retention sweep"
            );
        }
        done
    }

    /// Removes the orphans of `keys`, which come in key order (so one thread's are together); the
    /// number removed.
    async fn remove_orphans(&self, keys: impl Iterator<Item = ArtifactKey>) -> u64 {
        let ports = self.app.ports();
        let mut removed = 0;
        let mut current: Option<(ThreadId, Verdict)> = None;
        for key in keys {
            let thread = key.thread();
            if current.as_ref().is_none_or(|(id, _)| *id != thread) {
                // the log is read now, once per thread, just before its objects are judged
                current = Some((thread, self.verdict(thread).await));
            }
            let orphan = match current.as_ref().map(|(_, verdict)| verdict) {
                Some(Verdict::Gone) => true,
                Some(Verdict::Named(named)) => !named.contains(&key.sha256_hex()),
                Some(Verdict::Leave) | None => false,
            };
            if !orphan {
                continue;
            }
            match ports.artifacts().delete(&key).await {
                Ok(()) => removed += 1,
                Err(e) => {
                    tracing::warn!(error = %report(&e), "an object that no artifact names could not be removed; the next pass will retry");
                }
            }
        }
        removed
    }

    /// What is known of `thread`, from the store of record.
    async fn verdict(&self, thread: ThreadId) -> Verdict {
        let store = self.app.ports().store();
        match store.get_thread(None, thread).await {
            Ok(None) => return Verdict::Gone,
            Ok(Some(record)) => {
                if matches!(
                    record.state,
                    ThreadState::Queued | ThreadState::Working | ThreadState::Verifying
                ) {
                    return Verdict::Leave;
                }
            }
            Err(e) => {
                tracing::warn!(error = %report(&e), "a thread could not be read by the orphan sweep; its objects stay");
                return Verdict::Leave;
            }
        }
        let mut named = BTreeSet::new();
        for kind in [EventKind::Artifact, EventKind::UserMessage] {
            let mut seq = 0;
            loop {
                let events = match store.list_events_of_kind(thread, kind, seq, LOG_PAGE).await {
                    Ok(events) => events,
                    Err(e) => {
                        tracing::warn!(error = %report(&e), "a thread's log could not be read by the orphan sweep; its objects stay");
                        return Verdict::Leave;
                    }
                };
                let Some(last) = events.last() else { break };
                seq = last.seq;
                named.extend(orch_core::file_refs(&events));
                if events.len() < LOG_PAGE as usize {
                    break;
                }
            }
        }
        Verdict::Named(named)
    }
}
