//! Artifacts and tasks as envelopes: files, uploads, answers given as artifacts, and the snapshot of a polled task.
use std::collections::HashMap;

use a2a::{Part, PartContent, Task, TaskState};
use orch_core::{AgentUpdate, MessagePurpose};
use orch_ports::{AgentEnvelope, AgentError, IdemKey, TaskSnapshot};

use crate::common::{state_of, text_of};
use crate::parts::{split_ui, ui_envelopes};
use crate::sessions::sessions_news;
use crate::status::status_envelopes;
use crate::text_stream::text_stream_entry;
use crate::tier::{Echo, TierNews, echo_of, revision_of, tier_rejected_envelope};
use crate::usage::usage_totals;

pub(super) fn artifact_update(
    artifact_id: &str,
    name: Option<&str>,
    parts: &[Part],
) -> AgentUpdate {
    let name = name
        .filter(|n| !n.is_empty())
        .unwrap_or(artifact_id)
        .to_owned();
    let uri = parts.iter().find_map(|p| match &p.content {
        PartContent::Url(u) => Some(u.clone()),
        PartContent::Text(_) | PartContent::Raw(_) | PartContent::Data(_) => None,
    });
    let mut pieces: Vec<String> = Vec::new();
    let mut only_data = true;
    for p in parts {
        match &p.content {
            PartContent::Text(t) => {
                only_data = false;
                pieces.push(t.clone());
            }
            PartContent::Data(v) => pieces.push(v.to_string()),
            PartContent::Url(_) | PartContent::Raw(_) => only_data = false,
        }
    }
    let mime_type = parts
        .iter()
        .find_map(|p| p.media_type.clone())
        .or_else(|| (only_data && !pieces.is_empty()).then(|| "application/json".to_owned()));
    let joined = pieces.join("\n");
    AgentUpdate::Artifact {
        name,
        mime_type,
        uri,
        text: (!joined.is_empty()).then_some(joined),
    }
}

/// The text of an artifact that is nothing but text: its parts, every one of them text, joined by
/// newlines. `None` for an artifact with no part, or with a part that is data, a file or a link.
pub(super) fn plain_text(parts: &[Part]) -> Option<String> {
    if parts.is_empty() {
        return None;
    }
    let mut texts: Vec<&str> = Vec::with_capacity(parts.len());
    for p in parts {
        match &p.content {
            PartContent::Text(t) => texts.push(t.as_str()),
            PartContent::Raw(_) | PartContent::Url(_) | PartContent::Data(_) => return None,
        }
    }
    Some(texts.join("\n"))
}

/// The text of an artifact that may be the turn's answer (ADR 0031, amendment of 2026-10-07): it
/// names nothing (an agent that names an artifact says it is a deliverable, not its words) and
/// is nothing but text.
pub(super) fn answer_text(name: Option<&str>, parts: &[Part]) -> Option<String> {
    if name.is_some_and(|n| !n.trim().is_empty()) {
        return None;
    }
    plain_text(parts)
}

/// The one message that is the answer of a turn that gave it as unnamed text artifacts: the
/// artifacts' texts, a blank line between them, under a message id that names the task and the first
/// artifact (so a turn continued on the same task, after a question, has a second answer of its own).
pub(super) fn answer_envelope(
    task_id: &str,
    context_id: &str,
    first_artifact: &str,
    text: String,
    revision: Option<String>,
) -> AgentEnvelope {
    let message_id = format!("{task_id}:artifact:{first_artifact}");
    AgentEnvelope {
        task_id: task_id.to_owned(),
        context_id: context_id.to_owned(),
        task_state: None,
        revision,
        key: IdemKey::Task(format!("a2a:msg:{message_id}")),
        update: Some(AgentUpdate::Message {
            message_id,
            text,
            is_final: true,
            purpose: Some(MessagePurpose::Answer),
        }),
        live: None,
    }
}

/// The envelopes of a whole artifact: the artifact of its ordinary parts (none when every part
/// is A2UI), then one envelope per A2UI part.
pub(super) fn artifact_envelopes(
    task_id: &str,
    context_id: &str,
    artifact_id: &str,
    name: Option<&str>,
    parts: &[Part],
    revision: Option<String>,
) -> Vec<AgentEnvelope> {
    let split = split_ui(parts);
    let mut out = Vec::new();
    // The artifact itself, unless every part is a file or A2UI.
    if !split.rest.is_empty()
        || (split.ui.is_empty() && split.files.is_empty() && split.uploads.is_empty())
    {
        out.push(AgentEnvelope {
            task_id: task_id.to_owned(),
            context_id: context_id.to_owned(),
            task_state: None,
            revision: revision.clone(),
            key: IdemKey::Task(format!("a2a:{task_id}:artifact:{artifact_id}")),
            update: Some(artifact_update(artifact_id, name, &split.rest)),
            live: None,
        });
    }
    // One file per `raw` part, in order, each under its own key (the part's position).
    let name = name
        .filter(|n| !n.is_empty())
        .unwrap_or(artifact_id)
        .to_owned();
    for file in split.files {
        out.push(AgentEnvelope {
            task_id: task_id.to_owned(),
            context_id: context_id.to_owned(),
            task_state: None,
            revision: revision.clone(),
            key: IdemKey::Task(format!(
                "a2a:{task_id}:artifact:{artifact_id}:file:{}",
                file.index
            )),
            update: Some(AgentUpdate::File {
                name: name.clone(),
                media_type: file.media_type,
                filename: file.filename,
                bytes: file.bytes,
            }),
            live: None,
        });
    }
    // One upload per part that names one (ADR 0058), under its own key: a file the agent put in the
    // bucket, to be checked by the worker.
    for upload in split.uploads {
        out.push(AgentEnvelope {
            task_id: task_id.to_owned(),
            context_id: context_id.to_owned(),
            task_state: None,
            revision: revision.clone(),
            key: IdemKey::Task(format!(
                "a2a:{task_id}:artifact:{artifact_id}:upload:{}",
                upload.index
            )),
            update: Some(AgentUpdate::FileUploaded {
                name: name.clone(),
                media_type: upload.media_type,
                filename: upload.filename,
                upload_id: upload.upload_id,
            }),
            live: None,
        });
    }
    out.extend(ui_envelopes(
        task_id,
        context_id,
        &revision,
        split.ui,
        |i| IdemKey::Task(format!("a2a:{task_id}:artifact:{artifact_id}:ui:{i}")),
    ));
    out
}

/// An artifact of a task as a poll holds it: the entries that share its id, merged.
pub(super) struct Merged<'a> {
    pub(super) name: Option<&'a str>,
    pub(super) parts: Vec<Part>,
    /// Its text when it may be the answer: the entries' texts, concatenated as the stream does.
    pub(super) answer: Option<String>,
}

/// Every artifact of a task, merging entries that share an id (the server appends chunk by
/// chunk without merging), then the status. A task that is `completed` with no words of its own
/// and holds unnamed text artifacts says them as its answer instead of as artifacts (ADR 0031,
/// amendment of 2026-10-07): a poll cannot know what the stream said before it, and an agent
/// that stated its answer says it on the status, so the rule is the stream's, without the said
/// message.
pub(super) fn task_envelopes(task: &Task) -> Vec<AgentEnvelope> {
    match echo_of(&task.metadata) {
        Echo::Tier(tier) => task_envelopes_echoing(task, Some(TierNews::first(tier)), false),
        Echo::Invalid => task_envelopes_echoing(task, None, true),
        Echo::None => task_envelopes_echoing(task, None, false),
    }
}

/// [`task_envelopes`], with what the task says of its access tier decided by the caller: a stream
/// reports a tier once, a poll every time. `tier` goes on the status, and an `invalid` echo is said
/// first, as a rejected one.
pub(super) fn task_envelopes_echoing(
    task: &Task,
    tier: Option<TierNews>,
    invalid: bool,
) -> Vec<AgentEnvelope> {
    let revision = revision_of(&task.metadata);
    let mut order: Vec<&str> = Vec::new();
    let mut merged: HashMap<&str, Merged<'_>> = HashMap::new();
    // A chunk of streamed text is transient: a task that holds one (an agent that kept it) is not
    // showing an artifact.
    for a in task
        .artifacts
        .iter()
        .flatten()
        .filter(|a| text_stream_entry(a).is_none())
    {
        match merged.get_mut(a.artifact_id.as_str()) {
            Some(m) => {
                m.answer = m
                    .answer
                    .take()
                    .and_then(|t| plain_text(&a.parts).map(|more| t + &more));
                m.parts.extend(a.parts.iter().cloned());
            }
            None => {
                order.push(a.artifact_id.as_str());
                merged.insert(
                    a.artifact_id.as_str(),
                    Merged {
                        name: a.name.as_deref(),
                        parts: a.parts.clone(),
                        answer: answer_text(a.name.as_deref(), &a.parts),
                    },
                );
            }
        }
    }
    let words = task
        .status
        .message
        .as_ref()
        .and_then(|m| text_of(&m.parts))
        .is_some();
    let is_answer = |m: &Merged<'_>| {
        task.status.state == TaskState::Completed
            && !words
            && m.answer.as_deref().is_some_and(|t| !t.trim().is_empty())
    };
    let mut answer: Option<(&str, String)> = None;
    let mut out: Vec<AgentEnvelope> = Vec::new();
    // the session a round task belongs to comes first: the thread that follows it learns it before
    // anything the round did; a parent's listing is said just before its totals and status
    let sessions = sessions_news(task);
    let of_round = matches!(
        sessions.as_ref().and_then(|e| e.update.as_ref()),
        Some(AgentUpdate::ChildSessions(orch_core::SessionNews::OfRound(
            _
        )))
    );
    let (first, listing) = if of_round {
        (sessions, None)
    } else {
        (None, sessions)
    };
    out.extend(first);
    if invalid {
        out.push(tier_rejected_envelope(
            &task.id,
            &task.context_id,
            revision.clone(),
        ));
    }
    for id in order {
        let Some(m) = merged.get(id) else { continue };
        if is_answer(m) {
            let text = m.answer.clone().unwrap_or_default();
            answer = Some(match answer.take() {
                Some((first, said)) => (first, format!("{said}\n\n{text}")),
                None => (id, text),
            });
            continue;
        }
        out.extend(artifact_envelopes(
            &task.id,
            &task.context_id,
            id,
            m.name,
            &m.parts,
            revision.clone(),
        ));
    }
    if let Some((first, text)) = answer {
        out.push(answer_envelope(
            &task.id,
            &task.context_id,
            first,
            text,
            revision.clone(),
        ));
    }
    // the task's totals, before the status that ends or pauses it (ADR 0056), and after them the
    // parent's listing, the newest truth, in the order the adapter's read of the task says them
    out.extend(usage_totals(task));
    out.extend(listing);
    out.extend(status_envelopes(
        &task.id,
        &task.context_id,
        &task.status,
        revision,
        tier,
    ));
    out
}

/// A polled view of a task. An unspecified state is a protocol violation.
pub fn snapshot(task: &Task) -> Result<TaskSnapshot, AgentError> {
    let state = state_of(&task.status.state).ok_or_else(|| {
        AgentError::protocol(format!("task {} reports an unspecified state", task.id))
    })?;
    Ok(TaskSnapshot {
        task_id: task.id.clone(),
        context_id: task.context_id.clone(),
        state,
        revision: revision_of(&task.metadata),
        envelopes: task_envelopes(task),
    })
}
