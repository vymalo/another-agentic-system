//! The inbox sweep (`retention.inboxDays`, default 90; ADR 0094, slices R2 and R3): removes the
//! finished rows of the inbox (`applied`, `expired`, `dead`) last changed before the age, and the
//! watches of a thread that has no live job and has been idle as long.
//!
//! A pass takes the cut (now less the age) and removes a batch at a time, the oldest first
//! ([`ThreadStore::delete_finished_inbox`](orch_ports::ThreadStore::delete_finished_inbox), then
//! [`delete_idle_watches`](orch_ports::ThreadStore::delete_idle_watches)), until a batch comes
//! back short. A `pending`, `parked` or `inflight` row is never removed, whatever its age, and a
//! finished row younger than the age stays, so a redelivery inside the window is still a
//! duplicate. The age is `forever` when the application says so: a pass then does nothing.
//!
//! It runs once when the process starts and then every `retention.sweepIntervalSecs`. Several
//! replicas may run it at once: a batch skips the rows another one holds, so each row goes once.
//!
//! One line of the log says what a pass removed, when it removed anything: the age and two counts.
//! It names no row, no key and no person.
//!
//! The same pass removes the reports on an answer whose `delete_after` has come (90 days after they were
//! made, [`ANSWER_REPORT_KEEP_DAYS`](orch_ports::ANSWER_REPORT_KEEP_DAYS)). That age is fixed by the
//! privacy decision, not by `retention.inboxDays`: it runs even when the inbox is kept `forever`. It
//! reuses this timer on purpose, so no second free-running timer exists. The records of the runs a safety check
//! stopped go the same way, after [`SAFETY_STOP_KEEP_DAYS`](orch_ports::SAFETY_STOP_KEEP_DAYS).
//!
//! It runs wherever the dispatcher runs (the `worker` and `all` roles).

use std::sync::Arc;
use std::time::Duration;

use orch_core::{RetentionClass, report};
use orch_ports::{Clock, Ports, ThreadStore as _};
use tokio_util::sync::CancellationToken;

/// What the inbox sweep needs of the application.
pub trait InboxSweep: Send + Sync + 'static {
    /// The ports the sweep removes rows and reads the time from.
    type Ports: Ports;

    /// The ports.
    fn ports(&self) -> &Self::Ports;

    /// Days a finished row is kept (`retention.inboxDays`); `None` is `forever`.
    fn inbox_retention_days(&self) -> Option<u32>;

    /// A pass removed `n` of `class` ([`Inbox`](RetentionClass::Inbox) or
    /// [`Watches`](RetentionClass::Watches)), for the application's counters.
    fn removed(&self, class: RetentionClass, n: u64);
}

/// Default of [`InboxSweepConfig::interval`], seconds: ten minutes (`retention.sweepIntervalSecs`).
pub const DEFAULT_INBOX_SWEEP_INTERVAL_SECS: u64 = 600;
/// Default of [`InboxSweepConfig::batch`]: rows removed by one statement, so one lock is short.
pub const DEFAULT_INBOX_SWEEP_BATCH: u32 = 500;
/// Default of [`InboxSweepConfig::pause`], milliseconds, between two full batches of a backlog.
pub const DEFAULT_INBOX_SWEEP_PAUSE_MS: u64 = 100;
/// The most batches of each kind one pass takes: a pass that has not caught up by then leaves the
/// rest for the next one instead of running for ever.
const MAX_BATCHES_PER_PASS: u32 = 1000;

/// Tunables of the inbox sweep.
#[derive(Debug, Clone)]
pub struct InboxSweepConfig {
    /// How long the sweep waits between passes.
    pub interval: Duration,
    /// Rows one removal takes at most. A pass removes batches until one comes back short.
    pub batch: u32,
    /// How long a pass waits between two full batches, so a backlog is not removed in one burst.
    pub pause: Duration,
}

impl Default for InboxSweepConfig {
    fn default() -> Self {
        InboxSweepConfig {
            interval: Duration::from_secs(DEFAULT_INBOX_SWEEP_INTERVAL_SECS),
            batch: DEFAULT_INBOX_SWEEP_BATCH,
            pause: Duration::from_millis(DEFAULT_INBOX_SWEEP_PAUSE_MS),
        }
    }
}

/// The inbox sweep. See the module documentation.
pub struct InboxSweepWorker<A: InboxSweep> {
    app: Arc<A>,
    cfg: InboxSweepConfig,
}

impl<A: InboxSweep> InboxSweepWorker<A> {
    /// A sweep over `app`, for the age [`InboxSweep::inbox_retention_days`] gives.
    pub fn new(app: Arc<A>, cfg: InboxSweepConfig) -> Arc<Self> {
        Arc::new(InboxSweepWorker { app, cfg })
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

    /// One pass to the end; returns how many rows and watches it removed. [`run`](Self::run) is
    /// this in a loop; tests call it to drive the sweep with no timing involved.
    pub async fn sweep(&self) -> u64 {
        self.pass(&CancellationToken::new()).await
    }

    async fn pass(&self, shutdown: &CancellationToken) -> u64 {
        let reports =
            self.sweep_answer_reports(shutdown).await + self.sweep_safety_stops(shutdown).await;
        let Some(days) = self.app.inbox_retention_days() else {
            return reports;
        };
        let now = self.app.ports().clock().now();
        let Ok(before) = now.checked_sub(jiff::SignedDuration::from_hours(24 * i64::from(days)))
        else {
            return reports;
        };
        let batch = self.cfg.batch.max(1);
        let store = self.app.ports().store();
        let mut rows = 0_u64;
        for _ in 0..MAX_BATCHES_PER_PASS {
            match store.delete_finished_inbox(before, batch).await {
                Ok(n) => {
                    rows += u64::from(n);
                    if n < batch {
                        break;
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %report(&e), "the inbox sweep failed");
                    break;
                }
            }
            if self.rest(shutdown).await {
                break;
            }
        }
        let mut watches = 0_u64;
        for _ in 0..MAX_BATCHES_PER_PASS {
            match store.delete_idle_watches(before, batch).await {
                Ok(n) => {
                    watches += u64::from(n);
                    if n < batch {
                        break;
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %report(&e), "the watches sweep failed");
                    break;
                }
            }
            if self.rest(shutdown).await {
                break;
            }
        }
        self.app.removed(RetentionClass::Inbox, rows);
        self.app.removed(RetentionClass::Watches, watches);
        if rows + watches > 0 {
            tracing::info!(
                retention_days = days,
                inbox_rows = rows,
                watches,
                "the inbox was swept"
            );
        }
        rows + watches + reports
    }

    /// Removes the reports on an answer that are due, a batch at a time, the oldest first; returns how many.
    async fn sweep_answer_reports(&self, shutdown: &CancellationToken) -> u64 {
        let now = self.app.ports().clock().now();
        let batch = self.cfg.batch.max(1);
        let store = self.app.ports().store();
        let mut removed = 0_u64;
        for _ in 0..MAX_BATCHES_PER_PASS {
            match store.delete_expired_answer_reports(now, batch).await {
                Ok(n) => {
                    removed += u64::from(n);
                    if n < batch {
                        break;
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %report(&e), "the answer reports sweep failed");
                    break;
                }
            }
            if self.rest(shutdown).await {
                break;
            }
        }
        self.app.removed(RetentionClass::AnswerReports, removed);
        if removed > 0 {
            tracing::info!(answer_reports = removed, "the answer reports were swept");
        }
        removed
    }

    /// Removes the records of safety stops that are due, a batch at a time, the oldest first; returns how many.
    async fn sweep_safety_stops(&self, shutdown: &CancellationToken) -> u64 {
        let now = self.app.ports().clock().now();
        let batch = self.cfg.batch.max(1);
        let store = self.app.ports().store();
        let mut removed = 0_u64;
        for _ in 0..MAX_BATCHES_PER_PASS {
            match store.delete_expired_safety_stops(now, batch).await {
                Ok(n) => {
                    removed += u64::from(n);
                    if n < batch {
                        break;
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %report(&e), "the safety stops sweep failed");
                    break;
                }
            }
            if self.rest(shutdown).await {
                break;
            }
        }
        self.app.removed(RetentionClass::SafetyStops, removed);
        if removed > 0 {
            tracing::info!(safety_stops = removed, "the safety stops were swept");
        }
        removed
    }

    /// Waits between two full batches; `true` when the process is stopping.
    async fn rest(&self, shutdown: &CancellationToken) -> bool {
        tokio::select! {
            () = shutdown.cancelled() => true,
            () = tokio::time::sleep(self.cfg.pause) => false,
        }
    }
}
