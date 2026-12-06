//! The schedules an agent keeps itself (`schedules/v1`, ADR 0008), as the [`AgentClient`] port
//! speaks them: three operations of the extension and the firings it leaves as tasks.
//!
//! The types hold no wire shape: an adapter turns them into its protocol's. Every call is made
//! against the agent's **live card** and answers [`AgentScheduleError::NotOffered`] when that card
//! does not list the extension (never cached, fail closed).
//!
//! [`AgentClient`]: crate::AgentClient

use orch_core::{AgentTaskState, Classify, ErrorClass, Timestamp};

use crate::AgentError;

/// When a schedule the agent keeps fires. The agent's `after` form is not used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentWhen {
    /// A five-field cron expression, in `zone` (`UTC` or an IANA name).
    Cron {
        /// The expression, as the orchestrator checked it.
        expr: String,
        /// The zone.
        zone: String,
    },
    /// One instant.
    At(Timestamp),
}

/// One operation of `schedules/v1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleCall {
    /// `create`.
    Create {
        /// When.
        when: AgentWhen,
        /// What the agent is sent each time.
        prompt: String,
    },
    /// `list`: every schedule of the caller (the orchestrator, for all its people).
    List,
    /// `delete`.
    Delete {
        /// The agent's id of the schedule.
        id: String,
    },
}

/// A schedule as the agent reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentScheduleRecord {
    /// The agent's id.
    pub id: String,
    /// When it fires next; `None` once spent.
    pub next: Option<Timestamp>,
    /// When it last fired.
    pub last_fired: Option<Timestamp>,
}

/// What the agent answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleAnswer {
    /// The schedule `create` made.
    Created(AgentScheduleRecord),
    /// The caller's schedules.
    Listed(Vec<AgentScheduleRecord>),
    /// The id `delete` removed.
    Deleted(String),
}

/// Why a call to the agent's schedules failed. None holds a prompt.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AgentScheduleError {
    /// The live card does not list `schedules/v1` (or the endpoint takes no extension): nothing
    /// was sent.
    #[error("the agent's card does not list schedules/v1")]
    NotOffered,
    /// The agent refused the request for good (`invalid params`): a timetable, an interval or a
    /// prompt it will not take, or an id that is not the caller's. The agent's words.
    #[error("the agent refused the schedule: {0}")]
    Refused(String),
    /// The agent holds as many schedules for the caller as it allows (`unsupported operation`).
    #[error("the agent holds as many schedules as it allows: {0}")]
    AtCap(String),
    /// The agent's answer was not what the extension says.
    #[error("the agent's schedules answer is not the contract's: {detail}")]
    Malformed {
        /// What was wrong, without a prompt.
        detail: String,
    },
    /// The call failed on the way (unreachable, credentials, protocol).
    #[error(transparent)]
    Agent(#[from] AgentError),
}

impl AgentScheduleError {
    /// A malformed answer.
    pub fn malformed(detail: impl Into<String>) -> Self {
        AgentScheduleError::Malformed {
            detail: detail.into(),
        }
    }
}

impl Classify for AgentScheduleError {
    fn class(&self) -> ErrorClass {
        match self {
            AgentScheduleError::NotOffered => ErrorClass::Unsupported,
            AgentScheduleError::Refused(_) => ErrorClass::Invalid,
            AgentScheduleError::AtCap(_) => ErrorClass::Rejected,
            AgentScheduleError::Malformed { .. } => ErrorClass::Transient,
            AgentScheduleError::Agent(e) => e.class(),
        }
    }
}

/// A task the agent started for one of the caller's schedules: the context is
/// `schedule/<remote_id>@<due>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledFiring {
    /// The agent's id of the schedule.
    pub remote_id: String,
    /// The due time as the context spells it (the dedupe key of the firing).
    pub due: String,
    /// The task.
    pub task_id: String,
    /// Where the task is.
    pub state: AgentTaskState,
    /// What the task answered in words, cut to a bound; empty when it said nothing.
    pub answer: String,
}

/// The bytes of a firing's answer an adapter keeps.
pub const MAX_FIRING_ANSWER_BYTES: usize = 16 * 1024;
