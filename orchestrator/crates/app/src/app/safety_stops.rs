//! A run that a safety check of the agent's host stopped (issue #295): the record the operators read.
//!
//! The agent says it in a word of a closed set ([`SafetyCheck`]) with the end of its task. The dispatcher records
//! the stop first and applies it to the thread's log after, where the person reads one plain line.
//!
//! | What | Where | Who reads it |
//! |---|---|---|
//! | The person, the thread, the agent, the check, the time | the table `safety_stops`, 90 days | an operator (`listSafetyStops`, `person.block` or `admin`) |
//! | A count per check | `orch_safety_stops_total{check}` | the metrics, and the alert of the chart |
//! | The thread and the check | one `WARN` line | the logs |
//!
//! Neither the metric nor the log line names the person. A stop is recorded once, whatever the number of times the
//! agent tells it, and the counter moves with the record. Nothing here blocks a person: an operator decides that.

use std::sync::atomic::{AtomicU64, Ordering};

use jiff::SignedDuration;
use orch_core::{AgentId, SafetyCheck, ThreadId, UserId};
use orch_ports::{
    Clock as _, MAX_SAFETY_STOPS_LISTED, Ports, SAFETY_STOP_KEEP_DAYS, SafetyStop, ThreadStore as _,
};
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

use super::App;
use crate::{AppError, Requester};

#[derive(Debug, Default)]
pub(crate) struct SafetyStopCounters {
    recorded: [AtomicU64; SafetyCheck::ALL.len()],
}

/// `orch_safety_stops_total{check}` for this process: one entry per check, in the order of [`SafetyCheck::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafetyStopStats {
    /// The stops recorded, by check.
    pub recorded: [(SafetyCheck, u64); SafetyCheck::ALL.len()],
}

/// The id of a stop: a pure function of the thread, the agent, its task and the check, a UUID of version 8 made
/// from the first 16 octets of a SHA-256. The variable parts are written with their length, so no two sets of
/// them read the same.
fn stop_id(thread: ThreadId, agent: &AgentId, task_id: &str, check: SafetyCheck) -> Uuid {
    let mut hash = Sha256::new();
    hash.update(b"orch.safety-stop.v1\0");
    hash.update(thread.0.as_bytes());
    for part in [agent.as_str(), task_id, check.as_str()] {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part.as_bytes());
    }
    let digest = hash.finalize();
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

impl<P: Ports> App<P> {
    /// Records that `check` stopped the run of `agent`'s task `task_id` in `thread`, once. A thread that is gone has
    /// no person to name: nothing is recorded.
    pub(crate) async fn record_safety_stop(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        task_id: &str,
        check: SafetyCheck,
    ) -> Result<(), AppError> {
        let store = self.ports().store();
        let Some(record) = store.get_thread(None, thread).await? else {
            return Ok(());
        };
        let now = self.ports().clock().now();
        let delete_after = now
            .checked_add(SignedDuration::from_hours(24 * SAFETY_STOP_KEEP_DAYS))
            .map_err(|_| AppError::Invalid("the clock is out of range".to_owned()))?;
        let fresh = store
            .record_safety_stop(&SafetyStop {
                id: stop_id(thread, agent, task_id, check),
                owner: self.run_by(&record).await?,
                thread_id: thread,
                agent: agent.clone(),
                check,
                stopped_at: now,
                delete_after,
            })
            .await?;
        if fresh {
            self.safety_stop_counters.recorded[check.index()].fetch_add(1, Ordering::Relaxed);
            tracing::warn!(thread = %thread.0, check = check.as_str(), "a safety check stopped a run");
        }
        Ok(())
    }

    /// The newest stops of everybody, newest first, at most [`MAX_SAFETY_STOPS_LISTED`]. Needs `person.block` or
    /// `admin`, as the kill switch does: who may stop a person reads why.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without either permission; [`AppError::Block`] for a holder of `person.block` who is
    /// blocked; [`AppError::Store`] when the store fails.
    pub async fn list_safety_stops(
        &self,
        who: &impl Requester,
    ) -> Result<Vec<SafetyStop>, AppError> {
        self.may_switch(who).await?;
        Ok(self
            .ports()
            .store()
            .safety_stops(MAX_SAFETY_STOPS_LISTED)
            .await?)
    }

    /// The stops this process recorded, by check (`orch_safety_stops_total{check}`).
    pub fn safety_stop_stats(&self) -> SafetyStopStats {
        SafetyStopStats {
            recorded: SafetyCheck::ALL.map(|check| {
                let n = self.safety_stop_counters.recorded[check.index()].load(Ordering::Relaxed);
                (check, n)
            }),
        }
    }

    /// Deletes the records that name `owner`, for the erasure of an account. How many.
    pub(super) async fn erase_safety_stops_of(&self, owner: &UserId) -> Result<u64, AppError> {
        Ok(self.ports().store().erase_safety_stops_of(owner).await?)
    }
}
