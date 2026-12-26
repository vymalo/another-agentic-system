//! `memory/v1` on the A2A client side (ADR 0008, `docs/api/shared-projects-v1/memory.md`): one operation,
//! `forgetAll` for a project, as a message that **activates** the extension and starts no run. The
//! assertion on the same message says who asks and what they are in the project; the agent refuses a
//! call without one.

use std::collections::HashMap;

use a2a::{AgentCard, Message, Part, PartContent, Role, Task};
use orch_core::{IDENTITY_EXTENSION, MEMORY_EXTENSION, ProjectId};
use orch_ports::AgentError;
use serde_json::{Value, json};

/// Whether the live card offers `forgetAll`: it lists the exact URI, and `params.ops` names it.
pub(crate) fn forgets_all(card: &AgentCard) -> bool {
    card.capabilities
        .extensions
        .iter()
        .flatten()
        .filter(|e| e.uri == MEMORY_EXTENSION)
        .filter_map(|e| e.params.as_ref()?.get("ops")?.as_array())
        .flatten()
        .any(|op| op == "forgetAll")
}

/// The message that forgets `project`, with the `identity` entry of the same message.
pub(crate) fn message(project: ProjectId, message_id: &str, identity: Value) -> Message {
    let mut message = Message::new(Role::User, vec![Part::text("forget the project")]);
    message.message_id = message_id.to_owned();
    message.metadata = Some(HashMap::from([
        (
            MEMORY_EXTENSION.to_owned(),
            json!({ "op": "forgetAll", "place": { "kind": "project", "id": project } }),
        ),
        (IDENTITY_EXTENSION.to_owned(), identity),
    ]));
    message.extensions = Some(extensions());
    message
}

/// What the call activates.
pub(crate) fn extensions() -> Vec<String> {
    vec![MEMORY_EXTENSION.to_owned(), IDENTITY_EXTENSION.to_owned()]
}

/// How many entries went: `forgotten` of the `memory` artifact. Anything else is no answer, so nobody is
/// told that a memory is gone when the agent did not say so.
pub(crate) fn forgotten(task: &Task) -> Result<u64, AgentError> {
    task.artifacts
        .iter()
        .flatten()
        .filter(|a| a.name.as_deref() == Some("memory"))
        .flat_map(|a| a.parts.iter())
        .find_map(|p| match &p.content {
            PartContent::Data(data) => count(data.get("forgotten")?),
            _ => None,
        })
        .ok_or_else(|| AgentError::protocol("the agent did not say how much it forgot"))
}

/// A count as JSON writes it: a protobuf `Value` holds every number as a double, so `3` may come as `3.0`.
fn count(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| {
        let n = value.as_f64()?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // checked: whole, 0 to 2^53
        (n.fract() == 0.0 && (0.0..=9_007_199_254_740_992.0).contains(&n)).then_some(n as u64)
    })
}
