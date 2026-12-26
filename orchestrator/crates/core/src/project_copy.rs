//! Copying a person's chat into a shared project (ADR 0139): what of its log goes along. Pure.
//!
//! The copy is read by other people, so it is made of a short list and not of the log: the words people and agents said, the
//! files people sent, and what agents handed over. No thought of a model, no step, tool, usage, signature or account goes
//! along, and nothing in the copy names the chat it was made from. Its turns are those of an import
//! ([`ThreadImportedData`]): said before, by nobody's device, and told to an agent as a record.

use std::collections::BTreeSet;

use crate::fork::safe_name;
use crate::gate::{Recognised, recognise_artifact};
use crate::import::{ImportedRole, ImportedTurn, ThreadImportedData};
use crate::title::agent_words;
use crate::{Actor, Delivery, Event, EventBody, EventDraft, ProjectPersonId, WaitingOutcome};

/// The `source` of a chat copied into a project.
pub const SOURCE_COPY: &str = "copy";
/// Most turns one event of a copy holds. A longer chat is copied whole, in more events.
pub const MAX_COPIED_TURNS: usize = 100;
/// Most bytes of words one event of a copy holds, but for a single turn that is longer.
pub const MAX_COPIED_BYTES: usize = 256 * 1024;

/// The events of `events` up to and with the message that the stream calls `until`. `None` when no message has that id.
pub fn copied_until<'a>(events: &'a [Event], until: &str) -> Option<&'a [Event]> {
    let mut found = None;
    for (at, event) in events.iter().enumerate() {
        let named = match &event.body {
            EventBody::UserMessage(said) => match &said.message_id {
                Some(id) => id == until,
                None => until == format!("evt-{}", event.seq),
            },
            // the pieces of one answer share an id, and the stream says a repeated one as `<id>~<seq>`
            EventBody::AgentMessage(said) => {
                said.message_id == until || until == format!("{}~{}", said.message_id, event.seq)
            }
            EventBody::ThreadImported(said) => said
                .turns
                .iter()
                .enumerate()
                .any(|(n, _)| until == format!("imported-{}-{n}", event.seq)),
            _ => false,
        };
        if named {
            found = Some(at);
        }
    }
    found.map(|at| &events[..=at])
}

/// The messages that waited in a chat of a project and never had their turn.
fn unsaid(events: &[Event]) -> BTreeSet<&str> {
    let mut waiting = BTreeSet::new();
    for event in events {
        match &event.body {
            EventBody::UserMessage(said) if said.delivery == Some(Delivery::Wait) => {
                waiting.extend(said.message_id.as_deref());
            }
            EventBody::MessageWaited(waited) if waited.outcome == WaitingOutcome::Started => {
                waiting.remove(waited.message_id.as_str());
            }
            _ => {}
        }
    }
    waiting
}

/// The turns of a copy on their way into events.
struct Copy<'a> {
    person: Actor,
    title: &'a str,
    turns: Vec<ImportedTurn>,
    bytes: usize,
    log: Vec<EventDraft>,
}

impl Copy<'_> {
    fn say(&mut self, turn: ImportedTurn) {
        if turn.text.is_empty() && turn.parts.is_empty() {
            return;
        }
        if self.turns.len() == MAX_COPIED_TURNS || self.bytes + turn.text.len() > MAX_COPIED_BYTES {
            self.close();
        }
        self.bytes += turn.text.len();
        self.turns.push(turn);
    }

    fn close(&mut self) {
        self.bytes = 0;
        let turns = std::mem::take(&mut self.turns);
        if turns.is_empty() {
            return;
        }
        self.log.push(EventDraft {
            actor: self.person.clone(),
            body: EventBody::ThreadImported(ThreadImportedData {
                source: SOURCE_COPY.to_owned(),
                title: self.title.to_owned(),
                turns,
                omitted: 0,
                cut: 0,
                truncated: false,
            }),
        });
    }
}

/// What the log of a copy of `events` starts with, made by `person`, whose chat it is: everything they said is theirs. Empty
/// when nothing was said.
pub fn copy_into_project(
    events: &[Event],
    title: &str,
    person: ProjectPersonId,
) -> Vec<EventDraft> {
    let unsaid = unsaid(events);
    let mut copy = Copy {
        person: Actor::user(&crate::UserId::new(&person.to_string())),
        title,
        turns: Vec::new(),
        bytes: 0,
        log: Vec::new(),
    };
    let agent = |event: &Event, text: &str| ImportedTurn {
        role: ImportedRole::Agent,
        name: Some(safe_name(&event.actor.name)),
        text: text.to_owned(),
        at: Some(event.at.to_string()),
        parts: Vec::new(),
    };
    let mut last_final: Option<&str> = None;
    for event in events {
        match &event.body {
            EventBody::UserMessage(said) => {
                last_final = None;
                if said
                    .message_id
                    .as_deref()
                    .is_some_and(|id| unsaid.contains(id))
                {
                    continue;
                }
                let files = said.parts.iter().filter(|p| p.file_sha256().is_some());
                copy.say(ImportedTurn {
                    role: ImportedRole::Person,
                    name: None,
                    text: said.text.clone(),
                    at: Some(event.at.to_string()),
                    parts: files.cloned().collect(),
                });
            }
            EventBody::AgentMessage(said) if said.is_final => {
                last_final = Some(said.text.as_str());
                copy.say(agent(event, &said.text));
            }
            // the words of a status that ends or interrupts a turn, when the agent did not say them already
            EventBody::AgentStatus(_) => {
                if let Some(words) = agent_words(&event.body)
                    && last_final.map(str::trim) != Some(words.trim())
                {
                    copy.say(agent(event, words));
                }
            }
            EventBody::ThreadImported(said) => {
                last_final = None;
                for turn in &said.turns {
                    copy.say(turn.clone());
                }
            }
            EventBody::JobStarted(_) | EventBody::UiAction(_) => last_final = None,
            EventBody::Artifact(made) => {
                let known =
                    recognise_artifact(&made.name, made.uri.as_deref(), made.text.as_deref());
                // what a gate reads is no gate's here, and sources name a message the copy does not have
                let handed_over = matches!(
                    known,
                    Recognised::Other | Recognised::PullRequest(_) | Recognised::FilesChanged(_)
                );
                if handed_over {
                    copy.close();
                    copy.log.push(EventDraft {
                        actor: Actor {
                            revision: None,
                            ..event.actor.clone()
                        },
                        body: event.body.clone(),
                    });
                }
            }
            _ => {}
        }
    }
    copy.close();
    copy.log
}

/// The hashes of the files a copy's turns name, once each: those people sent.
pub fn copied_person_files(log: &[EventDraft]) -> BTreeSet<String> {
    log.iter()
        .filter_map(|draft| match &draft.body {
            EventBody::ThreadImported(said) => Some(said),
            _ => None,
        })
        .flat_map(ThreadImportedData::file_hashes)
        .map(str::to_owned)
        .collect()
}

/// The hashes of the files agents handed over that a copy holds, once each.
pub fn copied_artifacts(log: &[EventDraft]) -> BTreeSet<String> {
    log.iter()
        .filter_map(|draft| match &draft.body {
            EventBody::Artifact(made) => made.file.as_ref(),
            _ => None,
        })
        .map(|file| file.sha256.clone())
        .collect()
}
