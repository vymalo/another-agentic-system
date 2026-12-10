//! Steps (`steps/v1`, ADR 0025): the entry a status message carries and the envelope it makes.

use a2a::Message;
use orch_core::{
    AgentTaskState, AgentUpdate, STEPS_EXTENSION, StepKind, StepOutput, StepReport, StepState,
};
use orch_ports::{AgentEnvelope, IdemKey};
use serde_json::Value;

/// The longest step id an agent may send, in bytes (`docs/api/steps-v1.md`); the task id and a
/// slash go in front of it, and the core cuts what is still too long for the log.
pub(super) const MAX_AGENT_STEP_ID_BYTES: usize = 128;

/// An optional string member: absent or `null` is none, a string is itself, anything else is not
/// usable (the entry is then not a step).
pub(super) fn optional_text<'a>(
    entry: &'a serde_json::Map<String, Value>,
    key: &str,
) -> Result<Option<&'a str>, ()> {
    match entry.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(()),
    }
}

/// What a step reports it was called with: an object. Anything else (absent, `null`, a string, a
/// list) is no input, and the step stays: `input` and `output` are **lenient** on purpose
/// (ADR 0030), unlike the members that identify the step, so that an agent that sends them badly
/// loses only them.
pub(super) fn input_of(
    entry: &serde_json::Map<String, Value>,
) -> Option<serde_json::Map<String, Value>> {
    entry.get("input")?.as_object().cloned()
}

/// What a step reports it returned: `{text, truncated?, bytes?, error?}`. Without a string
/// `text` there is no output; an optional member of the wrong type is read as absent.
pub(super) fn output_of(entry: &serde_json::Map<String, Value>) -> Option<StepOutput> {
    let output = entry.get("output")?.as_object()?;
    Some(StepOutput {
        text: output.get("text")?.as_str()?.to_owned(),
        truncated: output
            .get("truncated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        bytes: output.get("bytes").and_then(Value::as_u64),
        error: output
            .get("error")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

/// The step a status message reports under `steps/v1`, or `None` when it reports none: no entry
/// under the URI, or one that does not validate (no usable `id`, no `label`, a `state` that is not
/// one of the five, a member of the wrong type). The ids carry the task id, so they are unique
/// within the thread. `input` and `output` are read leniently ([`input_of`], [`output_of`]): a
/// bad one is dropped and the step is kept. What is left to the core's door
/// ([`StepReport::sanitize`]) is the cutting of long text, the icon vocabulary, the control
/// characters and the redaction.
pub(super) fn step_of(task_id: &str, message: &Message) -> Option<StepReport> {
    let entry = message
        .metadata
        .as_ref()?
        .get(STEPS_EXTENSION)?
        .as_object()?;
    let id = optional_text(entry, "id").ok()??;
    if id.is_empty() || id.len() > MAX_AGENT_STEP_ID_BYTES || id.chars().any(char::is_control) {
        return None;
    }
    let label = optional_text(entry, "label").ok()??;
    if label.trim().is_empty() {
        return None;
    }
    let state = StepState::parse(optional_text(entry, "state").ok()??)?;
    let kind = match optional_text(entry, "kind").ok()? {
        Some(kind) => StepKind::parse(kind).unwrap_or(StepKind::Tool),
        None => StepKind::Tool,
    };
    let parent = optional_text(entry, "parentId")
        .ok()?
        .filter(|p| !p.is_empty())
        .map(|p| format!("{task_id}/{p}"));
    Some(StepReport {
        id: format!("{task_id}/{id}"),
        parent,
        kind,
        label: label.to_owned(),
        state,
        icon: optional_text(entry, "icon").ok()?.map(str::to_owned),
        detail: optional_text(entry, "detail").ok()?.map(str::to_owned),
        input: input_of(entry),
        output: output_of(entry),
    })
}

/// The envelope of a step: a `working` task with the step as its update. Its key names the step
/// and the status message it came in, so a replay, a resubscribe and a poll collapse into one.
pub(super) fn step_envelope(
    task_id: &str,
    context_id: &str,
    message_id: &str,
    report: StepReport,
    revision: Option<String>,
) -> AgentEnvelope {
    // the key names the agent's own id: the task is in it already
    let own = report
        .id
        .strip_prefix(task_id)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(&report.id);
    let key = if message_id.is_empty() {
        IdemKey::Turn(format!("{task_id}:step:{own}:{}", report.state.as_str()))
    } else {
        IdemKey::Task(format!("a2a:{task_id}:step:{own}:{message_id}"))
    };
    AgentEnvelope {
        task_id: task_id.to_owned(),
        context_id: context_id.to_owned(),
        task_state: Some(AgentTaskState::Working),
        revision,
        key,
        update: Some(AgentUpdate::Step(report)),
        live: None,
    }
}
