//! `memory/v1` on the A2A client side (ADR 0008): what an agent learned, as a message that **activates** the
//! extension and starts no run. The assertion on the same message says who asks and, for a project, what they
//! are in it; the agent refuses a call without one. The operations the orchestrator uses:
//! `docs/api/memory-v1/lessons.md`, and `forgetAll` for a deleted project
//! (`docs/api/shared-projects-v1/memory.md`).

use std::collections::HashMap;

use a2a::{AgentCard, Message, Part, PartContent, Role, Task};
use jiff::Timestamp;
use orch_core::{IDENTITY_EXTENSION, MEMORY_EXTENSION, ProjectId};
use orch_ports::{
    AgentError, LESSON_PAGE, Lesson, LessonAnswer, LessonCall, LessonPlace, LessonSource,
    LessonTier,
};
use serde::Deserialize;
use serde_json::{Value, json};

/// What the live card offers under the exact URI.
#[derive(Debug, Clone, Default)]
pub(crate) struct MemoryOffer {
    ops: Vec<String>,
    /// The agent's own name for the place it keeps for itself and a person (`params.agent`).
    agent: Option<String>,
}

impl MemoryOffer {
    pub(crate) fn of(card: &AgentCard) -> Self {
        let params = card
            .capabilities
            .extensions
            .iter()
            .flatten()
            .find(|e| e.uri == MEMORY_EXTENSION)
            .and_then(|e| e.params.as_ref());
        let Some(params) = params else {
            return MemoryOffer::default();
        };
        let ops = params.get("ops").and_then(Value::as_array);
        MemoryOffer {
            ops: ops
                .into_iter()
                .flatten()
                .filter_map(|op| op.as_str().map(str::to_owned))
                .collect(),
            agent: params
                .get("agent")
                .and_then(Value::as_str)
                .map(str::to_owned),
        }
    }

    fn takes(&self, op: &str) -> bool {
        self.ops.iter().any(|o| o == op)
    }

    /// Whether the agent forgets a whole place.
    pub(crate) fn forgets_all(&self) -> bool {
        self.takes("forgetAll")
    }

    /// `call` as the agent takes it; `None` when it does not offer it, and for its own place when the card
    /// does not name that: a guess could be another agent's.
    pub(crate) fn request(&self, call: &LessonCall) -> Option<Value> {
        let place = |place: &LessonPlace| match place {
            LessonPlace::Person => Some(json!({ "kind": "person" })),
            LessonPlace::Own => Some(json!({ "kind": "agent", "id": self.agent.as_ref()? })),
            LessonPlace::Project(id) => Some(json!({ "kind": "project", "id": id })),
        };
        let request = match call {
            LessonCall::Counts => json!({ "op": "places" }),
            LessonCall::List {
                place: at,
                search,
                cursor,
            } => {
                // no `limit`: metadata is a protobuf `Value`, which writes 100 as `100.0`, and an agent that
                // reads a whole number refuses that. Its own page size serves as well.
                let mut request = json!({ "op": "list", "place": place(at)? });
                if let Some(search) = search {
                    request["search"] = json!(search);
                }
                if let Some(cursor) = cursor {
                    request["cursor"] = json!(cursor);
                }
                request
            }
            LessonCall::Forget { place: at, id } => {
                json!({ "op": "forget", "place": place(at)?, "id": id })
            }
            LessonCall::ForgetAll { place: at } => {
                json!({ "op": "forgetAll", "place": place(at)? })
            }
        };
        self.takes(request["op"].as_str()?).then_some(request)
    }

    /// What the agent answered to `call`.
    ///
    /// # Errors
    /// [`AgentError::Protocol`] for an answer that is not the contract's: nobody is told that a memory is
    /// empty, or gone, when the agent did not say so.
    pub(crate) fn read(&self, call: &LessonCall, task: &Task) -> Result<LessonAnswer, AgentError> {
        let data = answer(task).ok_or_else(|| wrong("no answer"))?;
        match call {
            LessonCall::Counts => self.counts(data),
            LessonCall::List { .. } => page(data),
            LessonCall::Forget { .. } => match data.get("forgotten") {
                Some(Value::Bool(gone)) => Ok(LessonAnswer::Forgotten(u64::from(*gone))),
                _ => Err(wrong("whether it forgot")),
            },
            LessonCall::ForgetAll { .. } => forgotten(task).map(LessonAnswer::Forgotten),
        }
    }

    fn counts(&self, data: &Value) -> Result<LessonAnswer, AgentError> {
        let places = data.get("places").and_then(Value::as_array);
        let places = places.ok_or_else(|| wrong("its places"))?;
        // a place that holds nothing is left out
        let (mut person, mut own) = (0, self.agent.as_ref().map(|_| 0));
        for held in places {
            let place = &held["place"];
            let holds = held.get("count").and_then(count);
            let holds = holds.ok_or_else(|| wrong("how much a place holds"))?;
            match place["kind"].as_str() {
                Some("person") => person = holds,
                Some("agent") if own.is_some() && place["id"].as_str() == self.agent.as_deref() => {
                    own = Some(holds);
                }
                _ => {}
            }
        }
        Ok(LessonAnswer::Counts { person, own })
    }
}

fn wrong(what: &str) -> AgentError {
    AgentError::protocol(format!("the agent's memory did not say {what}"))
}

/// The data of the `memory` artifact.
fn answer(task: &Task) -> Option<&Value> {
    task.artifacts
        .iter()
        .flatten()
        .filter(|a| a.name.as_deref() == Some("memory"))
        .flat_map(|a| a.parts.iter())
        .find_map(|p| match &p.content {
            PartContent::Data(data) => Some(data),
            _ => None,
        })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    tier: String,
    root_cause: String,
    remedy: String,
    #[serde(default)]
    rationale: String,
    #[serde(default)]
    sources: Vec<Source>,
    conversations: Value,
    created: Timestamp,
    updated: Timestamp,
    can_forget: bool,
}

#[derive(Deserialize)]
struct Source {
    conversation: String,
    at: Timestamp,
}

fn page(data: &Value) -> Result<LessonAnswer, AgentError> {
    // serde's own words would quote the lesson
    let bad = || wrong("its lessons as the contract has them");
    let entries = data.get("entries").and_then(Value::as_array);
    let entries = entries.filter(|e| e.len() <= LESSON_PAGE).ok_or_else(bad)?;
    let lessons = entries
        .iter()
        .map(|entry| {
            let entry: Entry = Entry::deserialize(entry).ok()?;
            Some(Lesson {
                id: entry.id,
                tier: match entry.tier.as_str() {
                    "local" => LessonTier::Local,
                    "shared" => LessonTier::Shared,
                    _ => return None,
                },
                root_cause: entry.root_cause,
                remedy: entry.remedy,
                rationale: entry.rationale,
                sources: entry
                    .sources
                    .into_iter()
                    .map(|s| LessonSource {
                        context: s.conversation,
                        at: s.at,
                    })
                    .collect(),
                conversations: u32::try_from(count(&entry.conversations)?).ok()?,
                created: entry.created,
                updated: entry.updated,
                can_forget: entry.can_forget,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(bad)?;
    let next = match data.get("next") {
        None | Some(Value::Null) => None,
        Some(Value::String(next)) => Some(next.clone()),
        Some(_) => return Err(bad()),
    };
    Ok(LessonAnswer::Page { lessons, next })
}

/// The message that asks `request` of the agent, with the `identity` entry of the same message.
pub(crate) fn message(request: Value, message_id: &str, identity: Value) -> Message {
    let mut message = Message::new(Role::User, vec![Part::text("memory")]);
    message.message_id = message_id.to_owned();
    message.metadata = Some(HashMap::from([
        (MEMORY_EXTENSION.to_owned(), request),
        (IDENTITY_EXTENSION.to_owned(), identity),
    ]));
    message.extensions = Some(extensions());
    message
}

/// The request that forgets `project`.
pub(crate) fn forget_project(project: ProjectId) -> Value {
    json!({ "op": "forgetAll", "place": { "kind": "project", "id": project } })
}

/// What the call activates.
pub(crate) fn extensions() -> Vec<String> {
    vec![MEMORY_EXTENSION.to_owned(), IDENTITY_EXTENSION.to_owned()]
}

/// How many entries went: `forgotten` of the `memory` artifact. Anything else is no answer, so nobody is
/// told that a memory is gone when the agent did not say so.
pub(crate) fn forgotten(task: &Task) -> Result<u64, AgentError> {
    answer(task)
        .and_then(|data| count(data.get("forgotten")?))
        .ok_or_else(|| wrong("how much it forgot"))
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
