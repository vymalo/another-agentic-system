//! [`JournalSweep`]: the sweep of the local agents' journal (`retention.agentJournalDays`, default
//! 90; ADR 0094, slice R4).
//!
//! A pass takes the cut (now less the age) and calls
//! [`LocalAgents::purge_finished`](crate::LocalAgents::purge_finished), which asks the store to
//! delete the finished runs of each hosted kind last updated before it, with their journals. A run
//! that is open is never removed, and a finished run younger than the age stays. The age is
//! `forever` when the configuration says so: a pass then does nothing.
//!
//! It runs once when the process starts and then every `retention.sweepIntervalSecs`, in the roles
//! that run workers. Several replicas may run it at once: the store hands each the rows it could
//! lock. A failed pass is a warning and is tried again at the next tick; it never stops the process.
//! One log line says what a pass removed, with the age and a count: no run, no agent and no person.

use std::sync::Arc;
use std::time::Duration;

use orch_core::{Timestamp, report};
use tokio_util::sync::CancellationToken;

use crate::LocalAgents;

/// The sweep of the local agents' journal. See the module documentation.
#[derive(Debug, Clone)]
pub struct JournalSweep {
    agents: Arc<LocalAgents>,
    days: Option<u32>,
    interval: Duration,
}

impl JournalSweep {
    /// A sweep over `agents` that keeps a finished run for `days` after its last change (`None` is
    /// `forever`) and waits `interval` between two passes.
    pub fn new(agents: Arc<LocalAgents>, days: Option<u32>, interval: Duration) -> Self {
        JournalSweep {
            agents,
            days,
            interval,
        }
    }

    /// Runs until `stop` is cancelled: a pass now, then one every interval.
    pub async fn run(&self, stop: CancellationToken) {
        while !stop.is_cancelled() {
            self.pass_at(Timestamp::now()).await;
            tokio::select! {
                () = stop.cancelled() => break,
                () = tokio::time::sleep(self.interval) => {}
            }
        }
    }

    /// One pass as of `now`; returns how many runs it removed. [`run`](Self::run) is this in a
    /// loop; a test calls it with a chosen `now`.
    pub async fn pass_at(&self, now: Timestamp) -> u64 {
        let Some(days) = self.days else {
            return 0;
        };
        let Ok(before) = now.checked_sub(jiff::SignedDuration::from_hours(24 * i64::from(days)))
        else {
            return 0;
        };
        match self.agents.purge_finished(before).await {
            Ok(0) => 0,
            Ok(runs) => {
                tracing::info!(
                    retention_days = days,
                    runs,
                    "the local agents' journal was swept"
                );
                runs
            }
            Err(e) => {
                tracing::warn!(error = %report(&e), "the local agents' journal sweep failed");
                0
            }
        }
    }
}
