//! What a person asks of the schedules.

use orch_core::{AgentId, ScheduleSource, Timestamp};

/// What a person asks a schedule's timetable to be, before it is checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimetableInput {
    /// A five-field cron expression, in `zone` (`UTC` when the person gave none).
    Cron {
        /// The expression.
        expr: String,
        /// `UTC` or an IANA zone name.
        zone: String,
    },
    /// One instant, which must be in the future.
    At(Timestamp),
}

/// A request to make a schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSchedule {
    /// The agent the prompt is sent to.
    pub agent: AgentId,
    /// What is sent, as the person's message.
    pub prompt: String,
    /// When.
    pub timetable: TimetableInput,
    /// Who keeps the clock, when the person chose. `None`: the agent when its live card lists
    /// `schedules/v1`, the orchestrator otherwise. `Some(Agent)` of an agent that does not list it
    /// is refused ([`ScheduleRefusal::AgentSchedulesNotOffered`](orch_core::ScheduleRefusal)),
    /// never quietly kept here.
    pub source: Option<ScheduleSource>,
}
