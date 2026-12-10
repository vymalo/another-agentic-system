//! Child sessions (`child-sessions/v1`, ADR 0072) as envelopes: the news a task or a status update carries.

use a2a::Task;
use orch_core::{AgentTaskState, AgentUpdate, CHILD_SESSIONS_EXTENSION};
use orch_ports::{AgentEnvelope, IdemKey};
use serde_json::Value;

use crate::child_sessions;
use crate::common::{Metadata, state_of};
use crate::tier::revision_of;

/// The `child-sessions/v1` entry of a metadata map (ADR 0072).
pub(super) fn sessions_entry(metadata: &Metadata) -> Option<&Value> {
    metadata.as_ref()?.get(CHILD_SESSIONS_EXTENSION)
}

/// FNV-1a over the news as JSON: a key that is the same for the same news on every replica and
/// every run (`DefaultHasher` promises neither).
pub(super) fn digest(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The envelope of what an entry says of sessions, or of why it could not be read (a fixed text,
/// no value). `None` when the entry says nothing of sessions. The news implies no state: the status
/// that follows says it.
pub(super) fn sessions_envelope(
    task_id: &str,
    context_id: &str,
    state: Option<AgentTaskState>,
    entry: &Value,
    revision: Option<String>,
) -> Option<AgentEnvelope> {
    let (key, update) = match child_sessions::read(entry, task_id, context_id, state) {
        Ok(None) => return None,
        Ok(Some(news)) => {
            let said = serde_json::to_string(&news).unwrap_or_default();
            // a listing or a round's session is counted from 1 (a stream counts its changes from
            // there, `StreamMapper::sessions_read`); an event is a fact, keyed by what it says
            let key = match news {
                orch_core::SessionNews::Event(..) => {
                    format!("{task_id}:sessions-event:{:016x}", digest(&said))
                }
                _ => format!("{task_id}:sessions:1:{:016x}", digest(&said)),
            };
            (IdemKey::Turn(key), AgentUpdate::ChildSessions(news))
        }
        Err(why) => (
            IdemKey::Turn(format!("{task_id}:sessions-rejected")),
            AgentUpdate::ChildSessionsRejected(why.to_owned()),
        ),
    };
    Some(AgentEnvelope {
        task_id: task_id.to_owned(),
        context_id: context_id.to_owned(),
        task_state: None,
        revision,
        key,
        update: Some(update),
        live: None,
    })
}

/// What a task holds under `child-sessions/v1` (ADR 0072), as the envelope a stream would have said
/// it in: the `sessions` object of a parent task, or the session a round task belongs to (its state
/// is the task's own). `None` for a task that says nothing of sessions; a task whose entry cannot be
/// read gives a rejected one. A2A's task state is read as the task has it.
pub fn sessions_news(task: &Task) -> Option<AgentEnvelope> {
    let entry = sessions_entry(&task.metadata)?;
    sessions_envelope(
        &task.id,
        &task.context_id,
        state_of(&task.status.state),
        entry,
        revision_of(&task.metadata),
    )
}
