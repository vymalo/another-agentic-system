//! `schedules/v1` on the A2A client side (ADR 0008, `docs/api/schedules-v1.md`): the three
//! operations as messages that **activate** the extension and start no run, and the firings the
//! agent leaves as tasks of the caller's in the context `schedule/<id>@<due>`.
//!
//! Every call reads the live card first: a card that does not list the exact URI is
//! [`AgentScheduleError::NotOffered`] and nothing is sent. The agent's answer is read strictly: a
//! `completed` task whose `schedules` artifact holds one `data` part of the shape its operation
//! names; anything else is `Malformed`, and the row the orchestrator keeps is not touched on it.

use std::collections::HashMap;

use a2a::{Message, Part, PartContent, Role, Task};
use orch_core::{SCHEDULES_EXTENSION, Timestamp};
use orch_ports::{
    AgentScheduleError, AgentScheduleRecord, AgentWhen, MAX_FIRING_ANSWER_BYTES, ScheduleAnswer,
    ScheduleCall, ScheduledFiring,
};
use serde_json::{Value, json};

/// The member of the message's metadata under the extension's URI.
pub(crate) fn entry(call: &ScheduleCall) -> Value {
    match call {
        ScheduleCall::Create { when, prompt } => {
            let mut v = match when {
                AgentWhen::Cron { expr, zone } => json!({ "cron": expr, "timezone": zone }),
                AgentWhen::At(at) => json!({ "at": at.to_string() }),
            };
            v["op"] = json!("create");
            v["prompt"] = json!(prompt);
            v
        }
        ScheduleCall::List => json!({ "op": "list" }),
        ScheduleCall::Delete { id } => json!({ "op": "delete", "id": id }),
        ScheduleCall::Pause { id } => json!({ "op": "pause", "id": id }),
        ScheduleCall::Resume { id } => json!({ "op": "resume", "id": id }),
    }
}

/// Whether the card's `schedules/v1` entry declares `pause: true` in its `params`: the agent takes
/// `pause` and `resume` (draft amendment). Any other value, or no `params`, is not a declaration.
pub fn pause_from_card(card: &a2a::AgentCard) -> bool {
    card.capabilities
        .extensions
        .iter()
        .flatten()
        .filter(|e| e.uri == SCHEDULES_EXTENSION)
        .any(|e| {
            e.params
                .as_ref()
                .and_then(|p| p.get("pause"))
                .and_then(Value::as_bool)
                == Some(true)
        })
}

/// The message that carries `call`: one text part, the extension activated.
pub(crate) fn message(call: &ScheduleCall, message_id: String) -> Message {
    let words = match call {
        ScheduleCall::Create { .. } => "create a schedule",
        ScheduleCall::List => "list the schedules",
        ScheduleCall::Delete { .. } => "delete a schedule",
        ScheduleCall::Pause { .. } => "pause a schedule",
        ScheduleCall::Resume { .. } => "resume a schedule",
    };
    let mut message = Message::new(Role::User, vec![Part::text(words)]);
    message.message_id = message_id;
    let mut metadata: HashMap<String, Value> = HashMap::new();
    metadata.insert(SCHEDULES_EXTENSION.to_owned(), entry(call));
    message.metadata = Some(metadata);
    message.extensions = Some(vec![SCHEDULES_EXTENSION.to_owned()]);
    message
}

fn time(value: Option<&Value>) -> Option<Timestamp> {
    value?.as_str()?.parse().ok()
}

fn record(value: &Value) -> Result<AgentScheduleRecord, AgentScheduleError> {
    let id = value
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| AgentScheduleError::malformed("a schedule has no id"))?;
    Ok(AgentScheduleRecord {
        id: id.to_owned(),
        next: time(value.get("next")),
        last_fired: time(value.get("last_fired")),
        paused: value.get("paused").and_then(Value::as_bool) == Some(true),
    })
}

/// The data part of the `schedules` artifact of the answer to `call`, read as the operation says.
pub(crate) fn answer(
    call: &ScheduleCall,
    task: &Task,
) -> Result<ScheduleAnswer, AgentScheduleError> {
    let data = task
        .artifacts
        .iter()
        .flatten()
        .filter(|a| a.name.as_deref() == Some("schedules"))
        .flat_map(|a| a.parts.iter())
        .find_map(|p| match &p.content {
            PartContent::Data(v) => Some(v),
            _ => None,
        })
        .ok_or_else(|| AgentScheduleError::malformed("the answer has no `schedules` data part"))?;
    match call {
        ScheduleCall::Create { .. } => {
            let made = data
                .get("schedule")
                .ok_or_else(|| AgentScheduleError::malformed("a create answers `schedule`"))?;
            Ok(ScheduleAnswer::Created(record(made)?))
        }
        ScheduleCall::List => {
            let all = data
                .get("schedules")
                .and_then(Value::as_array)
                .ok_or_else(|| AgentScheduleError::malformed("a list answers `schedules`"))?;
            Ok(ScheduleAnswer::Listed(
                all.iter().map(record).collect::<Result<_, _>>()?,
            ))
        }
        ScheduleCall::Delete { id } => match data.get("deleted").and_then(Value::as_str) {
            Some(deleted) if deleted == id => Ok(ScheduleAnswer::Deleted(deleted.to_owned())),
            _ => Err(AgentScheduleError::malformed(
                "a delete answers the id it deleted",
            )),
        },
        ScheduleCall::Pause { id } => match data.get("paused").and_then(Value::as_str) {
            Some(paused) if paused == id => Ok(ScheduleAnswer::Paused(paused.to_owned())),
            _ => Err(AgentScheduleError::malformed(
                "a pause answers the id it paused",
            )),
        },
        ScheduleCall::Resume { id } => match data.get("resumed").and_then(Value::as_str) {
            Some(resumed) if resumed == id => Ok(ScheduleAnswer::Resumed(resumed.to_owned())),
            _ => Err(AgentScheduleError::malformed(
                "a resume answers the id it resumed",
            )),
        },
    }
}

/// `schedule/<id>@<due>`: the id of the schedule and the due time as the context spells it. The id
/// may not hold `@`; the due time is the rest.
pub(crate) fn parse_context(context: &str) -> Option<(&str, &str)> {
    let rest = context.strip_prefix("schedule/")?;
    let (id, due) = rest.split_once('@')?;
    (!id.is_empty() && !due.is_empty() && !id.contains('/')).then_some((id, due))
}

fn answer_text(task: &Task) -> String {
    let mut text = String::new();
    let status = task.status.message.iter().flat_map(|m| m.parts.iter());
    let artifacts = task.artifacts.iter().flatten().flat_map(|a| a.parts.iter());
    for part in status.chain(artifacts) {
        if let PartContent::Text(t) = &part.content {
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            text.push_str(t);
        }
    }
    if text.len() > MAX_FIRING_ANSWER_BYTES {
        let mut cut = MAX_FIRING_ANSWER_BYTES;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
    }
    text
}

/// The firing a task is, when its context says so and its state is one this build reads.
pub(crate) fn firing(task: &Task) -> Option<ScheduledFiring> {
    let (remote_id, due) = parse_context(&task.context_id)?;
    let state = orch_a2a_mapping::snapshot(task).ok()?.state;
    Some(ScheduledFiring {
        remote_id: remote_id.to_owned(),
        due: due.to_owned(),
        task_id: task.id.clone(),
        state,
        answer: answer_text(task),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn the_context_of_a_firing_names_the_schedule_and_the_due_time() {
        assert_eq!(
            parse_context("schedule/r-1@2026-12-06T09:00:00Z"),
            Some(("r-1", "2026-12-06T09:00:00Z"))
        );
        for bad in [
            "",
            "schedules",
            "schedule/",
            "schedule/r-1",
            "schedule/@x",
            "schedule/r-1@",
            "schedule/a/b@x",
            "other/r-1@x",
        ] {
            assert_eq!(parse_context(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_message_activates_the_extension_and_carries_the_operation() {
        let call = ScheduleCall::Create {
            when: AgentWhen::Cron {
                expr: "0 9 * * *".into(),
                zone: "UTC".into(),
            },
            prompt: "news".into(),
        };
        let m = message(&call, "m1".into());
        assert_eq!(m.extensions, Some(vec![SCHEDULES_EXTENSION.to_owned()]));
        let v = &m.metadata.unwrap()[SCHEDULES_EXTENSION];
        assert_eq!(v["op"], "create");
        assert_eq!(v["cron"], "0 9 * * *");
        assert_eq!(v["timezone"], "UTC");
        assert_eq!(v["prompt"], "news");
        assert_eq!(
            entry(&ScheduleCall::Delete { id: "r-1".into() })["id"],
            "r-1"
        );
    }

    #[test]
    fn pause_and_resume_name_the_schedule_and_the_card_must_declare_pause() {
        let pause = entry(&ScheduleCall::Pause { id: "r-1".into() });
        assert_eq!(
            (pause["op"].as_str(), pause["id"].as_str()),
            (Some("pause"), Some("r-1"))
        );
        let resume = entry(&ScheduleCall::Resume { id: "r-1".into() });
        assert_eq!(
            (resume["op"].as_str(), resume["id"].as_str()),
            (Some("resume"), Some("r-1"))
        );
        let card = |params: Option<serde_json::Value>| {
            let mut card: a2a::AgentCard = serde_json::from_value(json!({
                "name": "a", "description": "d", "version": "1",
                "supportedInterfaces": [], "capabilities": {},
                "defaultInputModes": [], "defaultOutputModes": [], "skills": []
            }))
            .unwrap();
            card.capabilities.extensions = Some(vec![a2a::AgentExtension {
                uri: SCHEDULES_EXTENSION.to_owned(),
                description: None,
                required: None,
                params: params.map(|p| serde_json::from_value(p).unwrap()),
            }]);
            card
        };
        assert!(pause_from_card(&card(Some(json!({"pause": true})))));
        for not in [
            None,
            Some(json!({})),
            Some(json!({"pause": false})),
            Some(json!({"pause": "yes"})),
        ] {
            assert!(!pause_from_card(&card(not.clone())), "{not:?}");
        }
    }
}
