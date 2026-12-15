//! The retention sweep of threads (`retention.threads.days`, default 90): a thread with no active
//! job whose last event is older than the retention is erased, through the same path as the
//! person's own delete (ADR 0043): the log, the files, the search index and the notifications go,
//! and a fork it was copied into is kept.
//!
//! The same pass erases the **temporary chats** (the thread's `temporary` flag, issue #335) that no one
//! has touched for [`TEMPORARY_THREAD_HOURS`], whatever the retention says, through the same erase:
//! the edits and child sessions of a thread go with it, and its usage stays (ADR 0043).
//!
//! A pass reads the idle threads oldest first ([`ThreadStore::idle_threads`](orch_ports::ThreadStore::idle_threads)),
//! a batch at a time after a cursor, so a thread the delete refuses (a running ask) never holds up
//! the ones behind it. It runs once when the process starts and then every hour, in the `worker`
//! and `all` roles; several replicas may run it, and an erasure that has been done is not done
//! again. One log line says how many threads a pass erased; it names no person and no thread.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use orch_core::{ThreadId, UserId, report};
use orch_ports::{Clock, Ports, ThreadStore as _};
use tokio_util::sync::CancellationToken;

/// Why [`IdleSweep::erase_idle`] erased nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdleRefusal {
    /// The thread works, was deleted meanwhile, or kept changing: not this pass's, and not logged.
    Skipped,
    /// The erasure failed; the text is the flattened error, for the log line.
    Failed(String),
}

/// What the thread retention sweep needs of the application.
#[async_trait]
pub trait IdleSweep: Send + Sync + 'static {
    /// The ports the sweep reads idle threads and the time from.
    type Ports: Ports;

    /// The ports.
    fn ports(&self) -> &Self::Ports;

    /// Days a thread is kept after its last event.
    fn retention_days(&self) -> u32;

    /// A pass erased `threads` threads (for the application's counters).
    fn erased(&self, threads: u64);

    /// Erases one idle thread through the person's own delete path; returns how many threads went
    /// (edits and children included).
    ///
    /// # Errors
    /// [`IdleRefusal`].
    async fn erase_idle(&self, owner: &UserId, id: ThreadId) -> Result<usize, IdleRefusal>;
}

/// Default of [`ThreadSweepConfig::interval`], seconds: ten minutes (`retention.sweepIntervalSecs`).
pub const DEFAULT_THREAD_SWEEP_INTERVAL_SECS: u64 = 600;
/// Default of [`ThreadSweepConfig::batch`]: threads read and erased at a time.
pub const DEFAULT_THREAD_SWEEP_BATCH: u32 = 100;
/// How long a temporary chat is kept after its last activity, hours: a day.
pub const TEMPORARY_THREAD_HOURS: i64 = 24;
/// The most batches one pass takes; a pass that has not caught up leaves the rest for the next.
const MAX_BATCHES_PER_PASS: u32 = 1000;

/// Tunables of the thread retention sweep.
#[derive(Debug, Clone)]
pub struct ThreadSweepConfig {
    /// How long the sweep waits between passes.
    pub interval: Duration,
    /// Threads one batch reads.
    pub batch: u32,
}

impl Default for ThreadSweepConfig {
    fn default() -> Self {
        ThreadSweepConfig {
            interval: Duration::from_secs(DEFAULT_THREAD_SWEEP_INTERVAL_SECS),
            batch: DEFAULT_THREAD_SWEEP_BATCH,
        }
    }
}

/// The thread retention sweep. See the module documentation.
pub struct ThreadSweepWorker<A: IdleSweep> {
    app: Arc<A>,
    cfg: ThreadSweepConfig,
}

impl<A: IdleSweep> ThreadSweepWorker<A> {
    /// A sweep over `app`, for the retention [`IdleSweep::retention_days`] gives.
    pub fn new(app: Arc<A>, cfg: ThreadSweepConfig) -> Arc<Self> {
        Arc::new(ThreadSweepWorker { app, cfg })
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

    /// One pass to the end; returns how many threads it erased (edits and children included).
    /// [`run`](Self::run) is this in a loop; tests call it directly.
    pub async fn sweep(&self) -> u64 {
        self.pass(&CancellationToken::new()).await
    }

    async fn pass(&self, shutdown: &CancellationToken) -> u64 {
        let now = self.app.ports().clock().now();
        let days = i64::from(self.app.retention_days());
        let mut erased = 0_u64;
        // A temporary chat goes first and after a day, whatever the retention says: a thread that
        // is both is erased once, by whichever pass finds it first.
        if let Ok(before) =
            now.checked_sub(jiff::SignedDuration::from_hours(TEMPORARY_THREAD_HOURS))
        {
            let n = self.erase_before(before, Kind::Temporary, shutdown).await;
            if n > 0 {
                tracing::info!(
                    threads = n,
                    "temporary chats were erased {TEMPORARY_THREAD_HOURS} hours after their last activity"
                );
            }
            erased += n;
        }
        if let Ok(before) = now.checked_sub(jiff::SignedDuration::from_hours(24 * days)) {
            let n = self.erase_before(before, Kind::Retention, shutdown).await;
            if n > 0 {
                tracing::info!(
                    retention_days = days,
                    threads = n,
                    "idle threads were erased by the retention sweep"
                );
            }
            erased += n;
        }
        if erased > 0 {
            self.app.erased(erased);
        }
        erased
    }

    /// Erases the idle threads of `kind` that nobody has touched since `before`, a batch at a
    /// time; returns how many threads went (edits and children included).
    async fn erase_before(
        &self,
        before: jiff::Timestamp,
        kind: Kind,
        shutdown: &CancellationToken,
    ) -> u64 {
        let batch = self.cfg.batch.max(1);
        let store = self.app.ports().store();
        let mut erased = 0_u64;
        let mut after = None;
        for _ in 0..MAX_BATCHES_PER_PASS {
            if shutdown.is_cancelled() {
                break;
            }
            let read = match kind {
                Kind::Retention => store.idle_threads(before, after, batch).await,
                Kind::Temporary => store.idle_temporary_threads(before, after, batch).await,
            };
            let idle = match read {
                Ok(idle) => idle,
                Err(e) => {
                    tracing::warn!(error = %report(&e), "the thread retention sweep failed");
                    break;
                }
            };
            let Some(last) = idle.last() else { break };
            after = Some((last.updated_at, last.id));
            let full = idle.len() >= batch as usize;
            for thread in idle {
                match self.app.erase_idle(&thread.owner, thread.id).await {
                    Ok(n) => erased += n as u64,
                    // it works, was deleted meanwhile, or kept changing: not this pass's
                    Err(IdleRefusal::Skipped) => {}
                    Err(IdleRefusal::Failed(e)) => {
                        tracing::warn!(error = %e, "a thread could not be erased by the retention sweep");
                    }
                }
            }
            if !full {
                break;
            }
        }
        erased
    }
}

/// Which idle threads a read of the sweep asks for.
#[derive(Clone, Copy)]
enum Kind {
    /// Any thread, idle for `retention.threads.days`.
    Retention,
    /// A temporary chat, idle for [`TEMPORARY_THREAD_HOURS`].
    Temporary,
}
