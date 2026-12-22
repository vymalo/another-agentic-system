//! The file age sweep (`retention.filesDays`, default 90; ADR 0094, slice R5): a thread whose last
//! activity is older than the age loses its files, and its artifact references stay in the log,
//! which is not rewritten. The API answers `410` for a file of such a thread that the store no
//! longer holds.
//!
//! The age counts from the **thread's** last activity (its `updated_at`), never from the upload
//! of a file, so a conversation that is still used keeps its files. A pass reads the idle threads
//! whose files are still to go
//! ([`ThreadStore::idle_threads_with_files`](orch_ports::ThreadStore::idle_threads_with_files)),
//! oldest first, a batch at a time after a cursor, and for each thread:
//!
//! 1. **marks** its files erased
//!    ([`mark_files_erased`](orch_ports::ThreadStore::mark_files_erased)), only if the thread is
//!    still as the pass read it (no activity since, no live job);
//! 2. removes the objects kept before the mark
//!    ([`ArtifactStore::delete_prefix_older`](orch_ports::ArtifactStore), idempotent);
//! 3. records that the removal finished.
//!
//! A thread may be resumed between 1 and 2, and what it then writes stays. The time of an object
//! is the store's clock (the bucket's, or the file system's), so the sweep asks for what was kept
//! more than [`CLOCK_MARGIN`] before the mark: a clock that far behind costs no new file.
//!
//! The mark comes first, so a file is never gone without the API knowing to say `410`. A removal
//! that fails is a warning, leaves the mark without its finish, and is tried again by the next
//! pass: a purge of files is a promise, as in ADR 0043. Several replicas may run it at once: the
//! steps are idempotent, so a thread two of them take is erased twice and does no harm.
//!
//! It runs once when the process starts and then every `retention.sweepIntervalSecs`, wherever the
//! dispatcher runs (the `worker` and `all` roles); the control-plane-only role runs none. One log
//! line says how many threads a pass swept and how many files went; it names no thread, no file
//! and no person.

use std::sync::Arc;
use std::time::Duration;

use orch_core::report;
use orch_ports::{ArtifactError, ArtifactStore as _, Clock, Ports, ThreadStore as _};
use tokio_util::sync::CancellationToken;

/// What the file age sweep needs of the application.
pub trait FileSweep: Send + Sync + 'static {
    /// The ports the sweep reads threads, removes files and reads the time from.
    type Ports: Ports;

    /// The ports.
    fn ports(&self) -> &Self::Ports;

    /// Days a thread keeps its files after its last activity (`retention.filesDays`); `None` is
    /// `forever`.
    fn files_retention_days(&self) -> Option<u32>;

    /// A pass removed `files` objects (for the application's counters).
    fn removed(&self, files: u64);
}

/// Default of [`FileSweepConfig::interval`], seconds: ten minutes (`retention.sweepIntervalSecs`).
pub const DEFAULT_FILE_SWEEP_INTERVAL_SECS: u64 = 600;
/// Default of [`FileSweepConfig::batch`]: threads read and swept at a time.
pub const DEFAULT_FILE_SWEEP_BATCH: u32 = 100;
/// Default of [`FileSweepConfig::pause`], milliseconds, between two full batches of a backlog.
pub const DEFAULT_FILE_SWEEP_PAUSE_MS: u64 = 100;
/// The most batches one pass takes; a pass that has not caught up leaves the rest for the next.
const MAX_BATCHES_PER_PASS: u32 = 1000;

/// How long before the mark an object must have been kept to go: the room left for the difference
/// between the orchestrator's clock and the store's. An idle thread is at least a day old.
pub const CLOCK_MARGIN: jiff::SignedDuration = jiff::SignedDuration::from_hours(1);

/// Tunables of the file age sweep.
#[derive(Debug, Clone)]
pub struct FileSweepConfig {
    /// How long the sweep waits between passes.
    pub interval: Duration,
    /// Threads one batch reads.
    pub batch: u32,
    /// How long a pass waits between two full batches, so a backlog is not removed in one burst.
    pub pause: Duration,
}

impl Default for FileSweepConfig {
    fn default() -> Self {
        FileSweepConfig {
            interval: Duration::from_secs(DEFAULT_FILE_SWEEP_INTERVAL_SECS),
            batch: DEFAULT_FILE_SWEEP_BATCH,
            pause: Duration::from_millis(DEFAULT_FILE_SWEEP_PAUSE_MS),
        }
    }
}

/// What one pass did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileSweepOutcome {
    /// Threads whose files were erased and the erasure finished.
    pub threads: u64,
    /// Objects removed from the artifact store.
    pub files: u64,
}

/// The file age sweep. See the module documentation.
pub struct FileSweepWorker<A: FileSweep> {
    app: Arc<A>,
    cfg: FileSweepConfig,
}

impl<A: FileSweep> FileSweepWorker<A> {
    /// A sweep over `app`, for the age [`FileSweep::files_retention_days`] gives.
    pub fn new(app: Arc<A>, cfg: FileSweepConfig) -> Arc<Self> {
        Arc::new(FileSweepWorker { app, cfg })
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
    pub async fn sweep(&self) -> FileSweepOutcome {
        self.pass(&CancellationToken::new()).await
    }

    async fn pass(&self, shutdown: &CancellationToken) -> FileSweepOutcome {
        let mut done = FileSweepOutcome::default();
        let Some(days) = self.app.files_retention_days() else {
            return done;
        };
        let ports = self.app.ports();
        let now = ports.clock().now();
        let Ok(before) = now.checked_sub(jiff::SignedDuration::from_hours(24 * i64::from(days)))
        else {
            return done;
        };
        let batch = self.cfg.batch.max(1);
        let store = ports.store();
        let mut after = None;
        for _ in 0..MAX_BATCHES_PER_PASS {
            if shutdown.is_cancelled() {
                break;
            }
            let idle = match store.idle_threads_with_files(before, after, batch).await {
                Ok(idle) => idle,
                Err(e) => {
                    tracing::warn!(error = %report(&e), "the file age sweep failed");
                    break;
                }
            };
            let Some(last) = idle.last() else { break };
            after = Some((last.updated_at, last.id));
            let full = idle.len() >= batch as usize;
            for thread in idle {
                if let Some(erased) = self.erase(thread.id, thread.updated_at).await {
                    done.threads += u64::from(erased.recorded);
                    done.files += erased.files;
                }
            }
            if !full {
                break;
            }
            tokio::select! {
                () = shutdown.cancelled() => break,
                () = tokio::time::sleep(self.cfg.pause) => {}
            }
        }
        if done.files > 0 {
            self.app.removed(done.files);
        }
        if done.threads > 0 {
            tracing::info!(
                retention_days = days,
                threads = done.threads,
                files = done.files,
                "the files of idle threads were erased by the retention sweep"
            );
        }
        done
    }

    /// Erases the files of one thread; `None` when the thread was not this pass's (it changed, or
    /// it was deleted) or the removal failed and is left for the next pass.
    async fn erase(
        &self,
        thread: orch_core::ThreadId,
        idle_since: orch_core::Timestamp,
    ) -> Option<Erased> {
        let ports = self.app.ports();
        let store = ports.store();
        let marked_at = ports.clock().now();
        match store.mark_files_erased(thread, idle_since, marked_at).await {
            // active again, or deleted meanwhile: not this pass's
            Ok(false) => return None,
            Ok(true) => {}
            Err(e) => {
                tracing::warn!(error = %report(&e), "a thread's files could not be marked erased");
                return None;
            }
        }
        // out of range only for a clock at the start of time, when there is nothing to remove
        let before = marked_at.checked_sub(CLOCK_MARGIN).ok()?;
        let files = match ports.artifacts().delete_prefix_older(thread, before).await {
            Ok(files) => files,
            // no store, no file: there was never anything to erase
            Err(ArtifactError::NotConfigured) => 0,
            Err(e) => {
                tracing::warn!(error = %report(&e),
                    "the files of an idle thread could not be erased; the next pass will retry");
                return None;
            }
        };
        let recorded = match store.finish_files_erased(thread, ports.clock().now()).await {
            Ok(()) => true,
            // the files are gone and counted now: the next pass finds none to count again
            Err(e) => {
                tracing::warn!(error = %report(&e),
                    "the erasure of an idle thread's files could not be recorded; the next pass will do it");
                false
            }
        };
        Some(Erased { files, recorded })
    }
}

/// What erasing one thread's files did.
struct Erased {
    /// Objects removed.
    files: u64,
    /// Whether the removal was recorded as finished.
    recorded: bool,
}
