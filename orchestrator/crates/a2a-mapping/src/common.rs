//! Small helpers every part of the mapping shares: the neutral state of an A2A state, its slug, text of parts.
use std::collections::HashMap;

use a2a::{Part, PartContent, TaskState};
use orch_core::AgentTaskState;
use serde_json::Value;

pub(super) type Metadata = Option<HashMap<String, Value>>;

/// The neutral state of an A2A state; `None` for `Unspecified`.
pub(super) fn state_of(state: &TaskState) -> Option<AgentTaskState> {
    match state {
        TaskState::Unspecified => None,
        TaskState::Submitted => Some(AgentTaskState::Submitted),
        TaskState::Working => Some(AgentTaskState::Working),
        TaskState::Completed => Some(AgentTaskState::Completed),
        TaskState::Failed => Some(AgentTaskState::Failed),
        TaskState::Canceled => Some(AgentTaskState::Canceled),
        TaskState::InputRequired => Some(AgentTaskState::InputRequired),
        TaskState::Rejected => Some(AgentTaskState::Rejected),
        TaskState::AuthRequired => Some(AgentTaskState::AuthRequired),
    }
}

pub(super) fn slug(state: AgentTaskState) -> &'static str {
    match state {
        AgentTaskState::Submitted => "submitted",
        AgentTaskState::Working => "working",
        AgentTaskState::InputRequired => "input_required",
        AgentTaskState::AuthRequired => "auth_required",
        AgentTaskState::Completed => "completed",
        AgentTaskState::Failed => "failed",
        AgentTaskState::Canceled => "canceled",
        AgentTaskState::Rejected => "rejected",
    }
}

/// Text parts joined by newlines; `None` when there is no text.
pub(super) fn text_of(parts: &[Part]) -> Option<String> {
    let texts: Vec<&str> = parts
        .iter()
        .filter_map(|p| match &p.content {
            PartContent::Text(t) => Some(t.as_str()),
            PartContent::Raw(_) | PartContent::Url(_) | PartContent::Data(_) => None,
        })
        .collect();
    let joined = texts.join("\n");
    (!joined.trim().is_empty()).then_some(joined)
}

/// `Some` only for text that is not empty.
pub(super) fn nonempty(text: &Option<String>) -> Option<String> {
    text.as_ref().filter(|t| !t.trim().is_empty()).cloned()
}
