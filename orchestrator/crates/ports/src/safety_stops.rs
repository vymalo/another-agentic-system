//! The runs a safety check stopped, kept for the operators: who, in which thread, with which agent and when.
//!
//! The thread's log says to the person that the run was stopped. This record is the operators' and outlives the
//! thread: it names the thread by an id with no foreign key, so erasing the thread does not erase it. It holds no word
//! of the thread, no command and no figure. It is deleted [`SAFETY_STOP_KEEP_DAYS`] days after the stop, and with the
//! account.

use jiff::Timestamp;
use orch_core::{AgentId, SafetyCheck, ThreadId, UserId};
use uuid::Uuid;

/// How long the record of a stop is kept, in days.
pub const SAFETY_STOP_KEEP_DAYS: i64 = 90;
/// The most records a read gives.
pub const MAX_SAFETY_STOPS_LISTED: u32 = 500;

/// One run a safety check stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetyStop {
    /// A function of the thread, the task and the check, so the same stop is kept once.
    pub id: Uuid,
    /// The person whose thread it was.
    pub owner: UserId,
    /// The thread.
    pub thread_id: ThreadId,
    /// The agent whose run was stopped.
    pub agent: AgentId,
    /// The check that stopped it.
    pub check: SafetyCheck,
    /// When the orchestrator heard of it.
    pub stopped_at: Timestamp,
    /// When the record is deleted.
    pub delete_after: Timestamp,
}
