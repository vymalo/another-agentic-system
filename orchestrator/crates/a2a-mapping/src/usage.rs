//! Token usage (`usage/v1`, ADR 0056): call reports and the totals of a task.

use a2a::{StreamResponse, Task};
use orch_core::{
    AgentTaskState, AgentUpdate, USAGE_EXTENSION, UsageCall, UsageTotals, UsageUpdate,
};
use orch_ports::{AgentEnvelope, IdemKey};
use serde_json::Value;

use crate::common::{Metadata, slug, state_of};
use crate::tier::revision_of;

/// The `usage/v1` entry of a metadata map (ADR 0056).
pub(super) fn usage_entry(metadata: &Metadata) -> Option<&Value> {
    metadata.as_ref()?.get(USAGE_EXTENSION)
}

/// The envelope of a call report on a `working` status update: the call, under a key that names
/// it (a resubscribe that replays the update, a poll and another replica collapse into one), or
/// what was wrong with it.
pub(super) fn usage_call_envelope(
    task_id: &str,
    context_id: &str,
    entry: &Value,
    revision: Option<String>,
) -> AgentEnvelope {
    let (key, update) = match UsageCall::parse(task_id, entry) {
        Ok(call) => (
            IdemKey::Task(format!("a2a:{task_id}:usage:{}", call.call)),
            AgentUpdate::Usage(UsageUpdate::Call(call)),
        ),
        Err(why) => (
            IdemKey::Turn(format!("{task_id}:usage-rejected")),
            AgentUpdate::UsageRejected(why),
        ),
    };
    AgentEnvelope {
        task_id: task_id.to_owned(),
        context_id: context_id.to_owned(),
        task_state: Some(AgentTaskState::Working),
        revision,
        key,
        update: Some(update),
        live: None,
    }
}

/// The envelope of a task's totals as it reached `state` (one that ends or pauses the turn), or of
/// what was wrong with them. It implies no state: the status that follows says it.
pub(super) fn usage_totals_envelope(
    task_id: &str,
    context_id: &str,
    state: AgentTaskState,
    entry: &Value,
    revision: Option<String>,
) -> AgentEnvelope {
    let (key, update) = match UsageTotals::parse(task_id, entry) {
        Ok(totals) => (
            IdemKey::Turn(format!("{task_id}:usage-total:{}", slug(state))),
            AgentUpdate::Usage(UsageUpdate::Total(totals)),
        ),
        Err(why) => (
            IdemKey::Turn(format!("{task_id}:usage-rejected")),
            AgentUpdate::UsageRejected(why),
        ),
    };
    AgentEnvelope {
        task_id: task_id.to_owned(),
        context_id: context_id.to_owned(),
        task_state: None,
        revision,
        key,
        update: Some(update),
        live: None,
    }
}

/// The task a status update ends or pauses (ADR 0056): its `usage/v1` totals are in the task's own
/// metadata, which a streaming client never sees on a status update, so the A2A adapter reads the
/// task once (`GetTask`) and passes [`usage_totals`] on before the status, for an agent whose card
/// lists the extension. `None` for any other item.
pub fn wants_usage_totals(item: &StreamResponse) -> Option<&str> {
    wants_task_read(item)
}

/// The task a status update ends or pauses: the adapter reads it once (`GetTask`) for what only the
/// task holds, the `usage/v1` totals ([`usage_totals`]) and the sessions of `child-sessions/v1`
/// ([`sessions_news`]). `None` for any other item.
pub fn wants_task_read(item: &StreamResponse) -> Option<&str> {
    let StreamResponse::StatusUpdate(u) = item else {
        return None;
    };
    let ends = state_of(&u.status.state).is_some_and(AgentTaskState::ends_turn);
    (ends && !u.task_id.is_empty()).then_some(u.task_id.as_str())
}

/// The `usage/v1` totals a task holds in its own metadata, as the envelope a stream would have said
/// them in, when its state ends or pauses the turn (ADR 0056); `None` for a task that is still
/// working or holds none.
pub fn usage_totals(task: &Task) -> Option<AgentEnvelope> {
    let state = state_of(&task.status.state).filter(|s| s.ends_turn())?;
    let entry = usage_entry(&task.metadata)?;
    Some(usage_totals_envelope(
        &task.id,
        &task.context_id,
        state,
        entry,
        revision_of(&task.metadata),
    ))
}
