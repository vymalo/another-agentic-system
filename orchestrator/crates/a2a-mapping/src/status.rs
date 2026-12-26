//! Statuses: a status update or a task status as envelopes, with the questions and requests its message carries.

use a2a::{Message, PartContent, TaskStatus};
use orch_core::{
    AgentTaskState, AgentUpdate, MessagePurpose, ProjectStop, SafetyCheck,
    TRUSTED_COMPONENTS_EXTENSION, TrustedRequestData,
};
use orch_ports::{AgentEnvelope, IdemKey};
use serde_json::Value;

use crate::common::{slug, state_of, text_of};
use crate::parts::{Split, split_ui, ui_envelopes};
use crate::steps::{step_envelope, step_of};
use crate::text_stream::stream_of;
use crate::tier::TierNews;

/// The envelopes of a status: the A2UI parts of its message first, then the status itself.
pub(super) fn status_envelopes(
    task_id: &str,
    context_id: &str,
    status: &TaskStatus,
    revision: Option<String>,
    tier: Option<TierNews>,
) -> Vec<AgentEnvelope> {
    let message = status.message.as_ref();
    let split = message.map(|m| split_ui(&m.parts)).unwrap_or(Split {
        rest: Vec::new(),
        ui: Vec::new(),
        files: Vec::new(),
        uploads: Vec::new(),
    });
    let state = state_of(&status.state);
    let mut out = match message.filter(|m| !m.message_id.is_empty()) {
        Some(m) => ui_envelopes(task_id, context_id, &revision, split.ui, |i| {
            IdemKey::Task(format!("a2a:{task_id}:status-msg:{}:ui:{i}", m.message_id))
        }),
        None => ui_envelopes(task_id, context_id, &revision, split.ui, |i| {
            IdemKey::Turn(format!(
                "{task_id}:status-ui:{}:{i}",
                state.map_or("unspecified", slug)
            ))
        }),
    };
    // A trusted component asked from the status message of an `input-required` task (ADR 0083,
    // amended 2026-11-27): adam parks a turn only through its question, and that question is the
    // status message, so the request rides there. A status message is the agent's by A2A's own
    // definition, so no role is read here, unlike a stream `Message`.
    //
    // One request per **status message**, keyed by its id as the status's own key and its UI parts
    // are: a reconnect or a `GetTask` re-read gives the same message back and collapses, while a
    // task that returns to `input-required` with a new question asks again — keying by the state
    // alone would drop that second form. A message with no id falls back to a turn-scoped key.
    if state == Some(AgentTaskState::InputRequired) {
        let trusted = message
            .and_then(|m| m.metadata.as_ref())
            .and_then(|metadata| metadata.get(TRUSTED_COMPONENTS_EXTENSION))
            .and_then(TrustedRequestData::from_metadata_value);
        if let Some(request) = trusted {
            let key = match message {
                Some(m) if !m.message_id.is_empty() => {
                    IdemKey::Task(format!("a2a:{task_id}:status-msg:{}:trusted", m.message_id))
                }
                _ => IdemKey::Turn(format!(
                    "{task_id}:status-trusted:{}",
                    state.map_or("unspecified", slug)
                )),
            };
            out.push(AgentEnvelope {
                task_id: task_id.to_owned(),
                context_id: context_id.to_owned(),
                task_state: None,
                revision: revision.clone(),
                key,
                update: Some(AgentUpdate::TrustedRequest(request)),
                live: None,
            });
        }
    }
    // A question set asked from the status message of an `input-required` task (`questions/v1`,
    // ADR 0129): the data part of `application/vnd.vymalo.questions+json`, read with the crate and
    // refused as a whole when it breaks a rule (the status's words are then the person's one text
    // question). It comes before the status, so the projection holds the set when the status makes
    // the interrupt. Keyed by the status message, as the trusted request is.
    if state == Some(AgentTaskState::InputRequired)
        && let Some(asked) = message.and_then(questions_of)
    {
        let key = match message {
            Some(m) if !m.message_id.is_empty() => IdemKey::Task(format!(
                "a2a:{task_id}:status-msg:{}:questions",
                m.message_id
            )),
            _ => IdemKey::Turn(format!("{task_id}:status-questions")),
        };
        out.push(AgentEnvelope {
            task_id: task_id.to_owned(),
            context_id: context_id.to_owned(),
            task_state: None,
            revision: revision.clone(),
            key,
            update: Some(AgentUpdate::QuestionsAsked(asked)),
            live: None,
        });
    }
    // A tool call the agent holds for the person's yes (`approvals/v1`, ADR 0135): the data part of
    // [`orch_core::TOOL_APPROVAL_MEDIA_TYPE`] in the status message of an `input-required` task,
    // read as a whole or not at all (the status's words are then the ask). It comes before the
    // status. Keyed by the call, not by the message: a reconnect and a re-read of the task say the
    // same call again, and it is asked once. Whether the request activated the extension is the
    // client's to check, which drops an ask nobody asked for.
    if state == Some(AgentTaskState::InputRequired)
        && let Some(asked) = message.and_then(approval_of)
    {
        out.push(AgentEnvelope {
            task_id: task_id.to_owned(),
            context_id: context_id.to_owned(),
            task_state: None,
            revision: revision.clone(),
            key: IdemKey::Task(format!("a2a:{task_id}:approval:{}", asked.call_id)),
            update: Some(AgentUpdate::ToolApprovalAsked(asked)),
            live: None,
        });
    }
    // A wait on a busy model (adam's `adam.wait: "model_busy"` on the `working` status message,
    // with the wait it was asked for): the run goes on by itself, and the person is told why it
    // is slow. One for each turn: the key is the turn's, so the next attempt of the same wait, a
    // replay and a poll collapse into it. Before the status, whose words say it too.
    if state == Some(AgentTaskState::Working)
        && let Some(retry_after_secs) = message.and_then(busy_wait)
    {
        out.push(AgentEnvelope {
            task_id: task_id.to_owned(),
            context_id: context_id.to_owned(),
            task_state: None,
            revision: revision.clone(),
            key: IdemKey::Turn(format!("{task_id}:model-busy")),
            update: Some(AgentUpdate::ModelBusy { retry_after_secs }),
            live: None,
        });
    }
    // A run that a limit of its shared project stopped (`adam.wait` on the `input-required` status message). It may be
    // stopped again after it went on, by a message with the same id, so it is news of the turn, and so is its status.
    let stopped = message
        .filter(|_| state == Some(AgentTaskState::InputRequired))
        .and_then(project_stop);
    if let (Some((why, word)), Some(m)) = (stopped, message) {
        out.push(AgentEnvelope {
            task_id: task_id.to_owned(),
            context_id: context_id.to_owned(),
            task_state: None,
            revision: revision.clone(),
            key: IdemKey::Turn(format!("{task_id}:project-stop:{word}:{}", m.message_id)),
            update: Some(AgentUpdate::ProjectStopped { why }),
            live: None,
        });
    }
    // A run a safety check of the agent stopped (adam's `adam.stop: "cpu_guard"` on the `canceled`
    // status message): said before the status, which ends the run. Once for the task: a replay and a
    // poll collapse into it.
    if state == Some(AgentTaskState::Canceled)
        && let Some(check) = message.and_then(safety_check)
    {
        out.push(AgentEnvelope {
            task_id: task_id.to_owned(),
            context_id: context_id.to_owned(),
            task_state: None,
            revision: revision.clone(),
            key: IdemKey::Task(format!("a2a:{task_id}:safety-stop:{}", check.as_str())),
            update: Some(AgentUpdate::SafetyStopped { check }),
            live: None,
        });
    }
    // A step is a `working` status whose message says so; anything else is a plain status.
    let step = message
        .filter(|_| state == Some(AgentTaskState::Working))
        .and_then(|m| step_of(task_id, m));
    match step {
        Some(report) => out.push(step_envelope(
            task_id,
            context_id,
            message.map(|m| m.message_id.as_str()).unwrap_or_default(),
            report,
            revision,
        )),
        None => {
            // The whole text of a stream, stated once (`text-stream/v1`): it is a message of
            // the reply's own id, and the status that carries it says no more than that.
            let streamed = message.and_then(stream_of);
            if let Some((stream_id, text)) = &streamed {
                out.push(AgentEnvelope {
                    task_id: task_id.to_owned(),
                    context_id: context_id.to_owned(),
                    task_state: None,
                    revision: revision.clone(),
                    key: IdemKey::Task(format!("a2a:msg:{stream_id}")),
                    update: Some(AgentUpdate::Message {
                        message_id: stream_id.clone(),
                        text: text.clone(),
                        is_final: true,
                        purpose: purpose_of(state),
                    }),
                    live: None,
                });
            }
            let mut envelope = status_envelope(task_id, context_id, status, revision, tier);
            if streamed.is_some()
                && state == Some(AgentTaskState::Working)
                && let Some(AgentUpdate::Status { detail, .. }) = &mut envelope.update
            {
                *detail = None;
            }
            out.push(envelope);
        }
    }
    out
}

/// The key of a `canceled` status message's metadata that names the safety check which stopped the run
/// (adam's A2A server, `adam.stop`).
const STOP_KEY: &str = "adam.stop";

/// The safety check that stopped the task, when `message` names one this build knows. Any other value is
/// no safety stop: the task is then cancelled as any other.
fn safety_check(message: &Message) -> Option<SafetyCheck> {
    SafetyCheck::parse(message.metadata.as_ref()?.get(STOP_KEY)?.as_str()?)
}

/// The key of a status message's metadata that says what the task waits on, and its value for a
/// busy model (adam's A2A server, `adam.wait`).
const WAIT_KEY: &str = "adam.wait";
const WAIT_MODEL_BUSY: &str = "model_busy";
/// The key that holds the wait the model asked for, in whole seconds.
const RETRY_AFTER_KEY: &str = "adam.retry_after_secs";
/// The longest wait read, in seconds: a day. A longer one is cut to it.
const MAX_WAIT_SECS: u64 = 86_400;

/// Whether `message` says its task waits on a busy model, and for how long: `Some(None)` is busy
/// with no usable wait (absent, not a whole non-negative number), `Some(Some(secs))` busy with one
/// (cut at [`MAX_WAIT_SECS`]), `None` is not a wait. Read as data, whatever the agent's extensions.
fn busy_wait(message: &Message) -> Option<Option<u32>> {
    let metadata = message.metadata.as_ref()?;
    if metadata.get(WAIT_KEY)?.as_str()? != WAIT_MODEL_BUSY {
        return None;
    }
    let secs = metadata
        .get(RETRY_AFTER_KEY)
        .and_then(Value::as_u64)
        .map(|s| u32::try_from(s.min(MAX_WAIT_SECS)).unwrap_or(u32::MAX));
    Some(secs)
}

/// The limit of a shared project that `message` says stopped its task, with the word it says it by.
fn project_stop(message: &Message) -> Option<(ProjectStop, &str)> {
    let word = message.metadata.as_ref()?.get(WAIT_KEY)?.as_str()?;
    ProjectStop::parse(word).map(|why| (why, word))
}

/// The question set a status message carries (`questions/v1`): its data part of
/// [`QUESTIONS_SET_MEDIA_TYPE`], read and checked by the core's reading of the crate. `None` for a
/// message with no such part, and for a set that breaks a rule (fail closed: the text part stays
/// the question).
///
/// A2A carries a data part as a protobuf `Struct`, whose numbers are doubles (`docs/api/questions-v1.md`,
/// "The kinds"): an agent's `"v": 1` arrives as `1.0` (*verified 2026-12-07* against adam-rs v0.25.0,
/// `82e2a87`, whose coder sends its set's `v` as `1.0`). The set's whole numbers (`v`, a `multiple`'s
/// `min` and `max`, `maxLength`, `maxFiles`) are read back as the integers they were
/// ([`whole_doubles`]) before the crate reads the set, which takes integers only.
pub(super) fn questions_of(message: &Message) -> Option<orch_core::QuestionsAskedData> {
    message.parts.iter().find_map(|part| {
        if part.media_type.as_deref() != Some(orch_core::QUESTIONS_SET_MEDIA_TYPE) {
            return None;
        }
        match &part.content {
            PartContent::Data(value) => {
                orch_core::QuestionsAskedData::from_value(&whole_doubles(value)).ok()
            }
            PartContent::Text(_) | PartContent::Raw(_) | PartContent::Url(_) => None,
        }
    })
}

/// The held tool call a status message carries (`approvals/v1`): its data part of
/// [`TOOL_APPROVAL_MEDIA_TYPE`](orch_core::TOOL_APPROVAL_MEDIA_TYPE), checked by the core. `None`
/// for a message with no such part, for one with more than one (which call the words are about is
/// then unknown) and for an ask that breaks a bound (fail closed: the text part stays the ask).
fn approval_of(message: &Message) -> Option<orch_core::ToolApprovalAsked> {
    let mut asks = message
        .parts
        .iter()
        .filter(|part| part.media_type.as_deref() == Some(orch_core::TOOL_APPROVAL_MEDIA_TYPE));
    let (Some(ask), None) = (asks.next(), asks.next()) else {
        return None;
    };
    match &ask.content {
        PartContent::Data(value) => {
            orch_core::ToolApprovalAsked::from_value(&whole_doubles(value)).ok()
        }
        PartContent::Text(_) | PartContent::Raw(_) | PartContent::Url(_) => None,
    }
}

/// `value` with every number that is a whole double within 2^53 - 1 of zero written as that
/// integer (`1.0` is `1`, `-3.0` is `-3`), at any depth. A number with a fraction, one beyond
/// 2^53 - 1 (not exactly representable) and an integer stay as they are.
pub(super) fn whole_doubles(value: &Value) -> Value {
    const MAX_EXACT: f64 = 9_007_199_254_740_991.0;
    match value {
        Value::Number(n) if n.is_f64() => match n.as_f64() {
            #[allow(clippy::cast_possible_truncation)] // whole and within 2^53 - 1: exact
            Some(f) if f.fract() == 0.0 && f.abs() <= MAX_EXACT => Value::from(f as i64),
            _ => value.clone(),
        },
        Value::Array(items) => Value::Array(items.iter().map(whole_doubles).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), whole_doubles(v)))
                .collect(),
        ),
        Value::Null | Value::Bool(_) | Value::String(_) | Value::Number(_) => value.clone(),
    }
}

/// What the words an agent stated on a status in `state` are for (ADR 0031): working text on a
/// `working` status, the turn's answer on a status that ends the turn, and nothing said on any
/// other (a failure's words are its error, not an answer).
pub(super) fn purpose_of(state: Option<AgentTaskState>) -> Option<MessagePurpose> {
    match state? {
        AgentTaskState::Working => Some(MessagePurpose::Working),
        AgentTaskState::Completed
        | AgentTaskState::InputRequired
        | AgentTaskState::AuthRequired => Some(MessagePurpose::Answer),
        AgentTaskState::Submitted
        | AgentTaskState::Failed
        | AgentTaskState::Canceled
        | AgentTaskState::Rejected => None,
    }
}

pub(super) fn status_envelope(
    task_id: &str,
    context_id: &str,
    status: &TaskStatus,
    revision: Option<String>,
    tier: Option<TierNews>,
) -> AgentEnvelope {
    let state = state_of(&status.state);
    let (key, update) = match state {
        None | Some(AgentTaskState::Submitted) => {
            (IdemKey::Turn(format!("{task_id}:status:submitted")), None)
        }
        Some(state) => {
            let detail = status.message.as_ref().and_then(|m| text_of(&m.parts));
            let said = status.message.as_ref().filter(|m| !m.message_id.is_empty());
            let key = match said {
                // said again after a try to go on, it is news again
                Some(m) if state == AgentTaskState::InputRequired && project_stop(m).is_some() => {
                    IdemKey::Turn(format!("{task_id}:status-msg:{}", m.message_id))
                }
                Some(m) => IdemKey::Task(format!("a2a:{task_id}:status-msg:{}", m.message_id)),
                // a status that says the tier is not the one before it that did not: a change of
                // tier is news, and a replay of it is the same news
                None => match tier {
                    Some(news) => {
                        IdemKey::Turn(format!("{task_id}:status:{}:{}", slug(state), news.key()))
                    }
                    None => IdemKey::Turn(format!("{task_id}:status:{}", slug(state))),
                },
            };
            (
                key,
                Some(AgentUpdate::Status {
                    state,
                    detail,
                    tier: tier.and_then(|news| news.tier),
                    network_tier: tier.and_then(|news| news.network),
                }),
            )
        }
    };
    AgentEnvelope {
        task_id: task_id.to_owned(),
        context_id: context_id.to_owned(),
        task_state: state,
        revision,
        key,
        update,
        live: None,
    }
}
