//! The stream mapper: the state one stream keeps (held-back artifact, collected reasoning, what it has said).

use a2a::{Message, Part, Role, StreamResponse, TaskArtifactUpdateEvent};
use orch_core::{
    AccessTier, AgentTaskState, AgentUpdate, LiveChunk, LiveEnd, LiveKind, MAX_REASONING_BYTES,
    NetworkTier, TRUSTED_COMPONENTS_EXTENSION, TrustedRequestData,
};
use orch_ports::{AgentEnvelope, AgentError, IdemKey};

use crate::artifacts::{
    answer_envelope, answer_text, artifact_envelopes, plain_text, task_envelopes_echoing,
};
use crate::common::{Metadata, state_of, text_of};
use crate::parts::{split_ui, ui_envelopes};
use crate::sessions::{digest, sessions_entry, sessions_envelope};
use crate::status::status_envelopes;
use crate::text_stream::{Chunk, live_chunk_of, live_envelope};
use crate::tier::{Echoes, TierNews, revision_of, tier_rejected_envelope};
use crate::usage::{usage_call_envelope, usage_entry};

/// An artifact held back because more chunks may follow.
pub(super) struct Pending {
    pub(super) task_id: String,
    pub(super) context_id: String,
    pub(super) artifact_id: String,
    pub(super) name: Option<String>,
    pub(super) parts: Vec<Part>,
    pub(super) revision: Option<String>,
    /// Its text when it may be the turn's answer (`answer_text`): the chunks as written.
    pub(super) answer: Option<String>,
}

impl Pending {
    fn into_envelopes(self) -> Vec<AgentEnvelope> {
        artifact_envelopes(
            &self.task_id,
            &self.context_id,
            &self.artifact_id,
            self.name.as_deref(),
            &self.parts,
            self.revision,
        )
    }
}

/// What the unnamed text artifacts a turn kept say when the task completes with nothing said:
/// one answer message of their texts, in order (ADR 0031, amendment of 2026-10-07). `None` when
/// none is kept.
pub(super) fn held_answer(
    task_id: &str,
    context_id: &str,
    held: Vec<Pending>,
    revision: Option<String>,
) -> Option<Vec<AgentEnvelope>> {
    let first = held.first()?.artifact_id.clone();
    let text = held
        .into_iter()
        .filter_map(|p| p.answer)
        .collect::<Vec<_>>()
        .join("\n\n");
    Some(vec![answer_envelope(
        task_id, context_id, &first, text, revision,
    )])
}

/// The most reasoning streams followed at once by one mapper; a stream beyond that is relayed and not logged.
pub(super) const MAX_OPEN_REASONING: usize = 8;

/// The reasoning of one stream, collected from its chunks while they pass (ADR 0044).
pub(super) struct Collected {
    pub(super) id: String,
    pub(super) text: String,
    /// Where the next chunk is expected to begin, in UTF-8 bytes.
    pub(super) next: u64,
    /// The text is not the whole reasoning: it was cut at the bound or a piece was lost.
    pub(super) truncated: bool,
}

impl Collected {
    /// Takes the part of the chunk that continues the text; an overlap is trimmed, and a gap or a
    /// chunk past the bound makes the text a truncated one (nothing more is added to it).
    fn add(&mut self, offset: u64, piece: &str) {
        let (offset, piece) = if offset < self.next {
            let skip = usize::try_from(self.next - offset).unwrap_or(usize::MAX);
            match piece.get(skip..) {
                Some(rest) => (self.next, rest),
                None if skip >= piece.len() => (self.next, ""),
                // The cut is not on a character: the pieces do not agree with each other.
                None => {
                    self.truncated = true;
                    return;
                }
            }
        } else {
            (offset, piece)
        };
        if offset > self.next {
            // A piece was lost: what is held is the beginning, and it is said to be so.
            self.truncated = true;
            return;
        }
        self.next = offset + piece.len() as u64;
        if self.truncated {
            return;
        }
        let room = MAX_REASONING_BYTES.saturating_sub(self.text.len());
        if piece.len() <= room {
            self.text.push_str(piece);
        } else {
            let mut cut = room;
            while !piece.is_char_boundary(cut) {
                cut -= 1;
            }
            self.text.push_str(&piece[..cut]);
            self.truncated = true;
        }
    }
}

/// Stream-local state: the task the stream belongs to, the artifact held back (if any), the
/// reasoning being collected, and what the stream has said so far (ADR 0031, amendment of
/// 2026-10-07).
#[derive(Default)]
pub struct StreamMapper {
    task_id: Option<String>,
    context_id: Option<String>,
    pub(crate) pending: Option<Pending>,
    reasoning: Vec<Collected>,
    /// Finished unnamed text artifacts, kept until the turn ends: they are the answer when the
    /// task completes with nothing said, and artifacts otherwise.
    held: Vec<Pending>,
    /// The stream has stated a message (a streamed text, a plain A2A `Message`): the agent says
    /// its words that way, so its text artifacts are artifacts.
    said: bool,
    /// The latest access tier the agent echoed on this stream (`access-tier/v1`, ADR 0061).
    echoed: Option<AccessTier>,
    /// The latest network tier it echoed (`network-tier/v1`, ADR 0062).
    echoed_network: Option<NetworkTier>,
    /// The tier a status of this stream already carried: the next status carries one only when it
    /// differs.
    reported: Option<AccessTier>,
    /// The network tier a status of this stream already carried, as for `reported`.
    reported_network: Option<NetworkTier>,
    /// How many times a status of this stream carried a tier: the key of the nth differs from the
    /// key of the one before it, even when the tier went back to an earlier one.
    reports: u32,
    /// The last listing or round session this stream said (as JSON) and its key.
    sessions_said: Option<(String, IdemKey)>,
    /// How many listings or round sessions this stream said that differed from the one before:
    /// the count in their keys, so that a return to an earlier state is news.
    session_changes: u32,
    /// The stream carried a `child-sessions/v1` event.
    saw_session_events: bool,
}

impl StreamMapper {
    /// Whether the stream has carried a `child-sessions/v1` event: an agent that sends them does not
    /// need its task read again and again to learn its sessions.
    pub fn has_session_events(&self) -> bool {
        self.saw_session_events
    }

    /// What a read of the task says of sessions (the adapter's `GetTask`), counted as the stream's
    /// own news is: a listing or a round's session that differs from the last one the stream said is
    /// news under the next key, one that does not is `None` (`repeat_ok` keeps it, under the key it
    /// repeats, for the read before the status that ends the turn, which always says the newest
    /// truth). An envelope that is not that passes as it is.
    pub fn sessions_read(&mut self, env: AgentEnvelope, repeat_ok: bool) -> Option<AgentEnvelope> {
        let Some(AgentUpdate::ChildSessions(news)) = &env.update else {
            return Some(env);
        };
        if matches!(news, orch_core::SessionNews::Event(..)) {
            self.saw_session_events = true;
            return Some(env);
        }
        let said = serde_json::to_string(news).unwrap_or_default();
        if let Some((last, key)) = &self.sessions_said
            && *last == said
        {
            let key = key.clone();
            return repeat_ok.then_some(AgentEnvelope { key, ..env });
        }
        self.session_changes = self.session_changes.saturating_add(1);
        let key = IdemKey::Turn(format!(
            "{}:sessions:{}:{:016x}",
            env.task_id,
            self.session_changes,
            digest(&said)
        ));
        self.sessions_said = Some((said, key.clone()));
        Some(AgentEnvelope { key, ..env })
    }

    /// The task the stream belongs to, once an event has named it.
    pub fn task_id(&self) -> Option<&str> {
        self.task_id.as_deref()
    }

    fn learn(&mut self, task_id: &str, context_id: &str) {
        if !task_id.is_empty() {
            self.task_id = Some(task_id.to_owned());
        }
        if !context_id.is_empty() {
            self.context_id = Some(context_id.to_owned());
        }
    }

    /// Reads the echoes of the metadata of a `Task` or a status update (ADR 0061, ADR 0062) and
    /// remembers the tiers they say.
    fn note_echo(&mut self, metadata: &Metadata) -> Echoes {
        let echoes = Echoes::of(metadata);
        self.echoed = echoes.access.tier().or(self.echoed);
        self.echoed_network = echoes.network.tier().or(self.echoed_network);
        echoes
    }

    /// The tier the next status carries: the one the agent echoed, once, on the first status that is
    /// not `submitted` after it said so, and again after it changed.
    fn take_echo(&mut self, state: Option<AgentTaskState>) -> Option<TierNews> {
        if matches!(state, None | Some(AgentTaskState::Submitted)) {
            return None;
        }
        let tier = self.echoed.filter(|tier| self.reported != Some(*tier));
        let network = self
            .echoed_network
            .filter(|tier| self.reported_network != Some(*tier));
        let news = TierNews::new(tier, network, self.reports.saturating_add(1))?;
        self.reported = tier.or(self.reported);
        self.reported_network = network.or(self.reported_network);
        self.reports = news.report;
        Some(news)
    }

    /// Maps one stream item to zero or more envelopes (or an error).
    pub fn map(&mut self, item: StreamResponse) -> Vec<Result<AgentEnvelope, AgentError>> {
        if let StreamResponse::ArtifactUpdate(u) = item {
            self.learn(&u.task_id, &u.context_id);
            if let Some(read) = live_chunk_of(&u) {
                // Not an artifact, and an event like any other for one that was held back.
                let mut out: Vec<Result<AgentEnvelope, AgentError>> =
                    self.finish_pending().into_iter().map(Ok).collect();
                if let Chunk::Piece(chunk) = read {
                    let logged = self.collect_reasoning(&u, &chunk);
                    out.push(Ok(live_envelope(&u, chunk)));
                    out.extend(logged.into_iter().map(Ok));
                }
                return out;
            }
            return self.artifact_update(u).into_iter().map(Ok).collect();
        }
        // Any other event ends a held-back artifact: nothing more is appended to it.
        let mut out: Vec<Result<AgentEnvelope, AgentError>> =
            self.finish_pending().into_iter().map(Ok).collect();
        match item {
            StreamResponse::Task(task) => {
                self.learn(&task.id, &task.context_id);
                out.extend(self.release_held().into_iter().map(Ok));
                let echoes = self.note_echo(&task.metadata);
                let tier = self.take_echo(state_of(&task.status.state));
                out.extend(
                    task_envelopes_echoing(&task, tier, &echoes)
                        .into_iter()
                        .map(Ok),
                );
            }
            StreamResponse::StatusUpdate(u) => {
                self.learn(&u.task_id, &u.context_id);
                let state = state_of(&u.status.state);
                let revision = revision_of(&u.metadata);
                match state {
                    // The turn goes on: what is held waits for its end.
                    None | Some(AgentTaskState::Submitted | AgentTaskState::Working) => {}
                    Some(AgentTaskState::Completed) => {
                        let words = u
                            .status
                            .message
                            .as_ref()
                            .and_then(|m| text_of(&m.parts))
                            .is_some();
                        let held = std::mem::take(&mut self.held);
                        if self.said || words {
                            out.extend(held.into_iter().flat_map(Pending::into_envelopes).map(Ok));
                        } else if let Some(answer) =
                            held_answer(&u.task_id, &u.context_id, held, revision.clone())
                        {
                            out.extend(answer.into_iter().map(Ok));
                        }
                    }
                    // It ends or waits without completing: what it handed over is artifacts.
                    Some(
                        AgentTaskState::Failed
                        | AgentTaskState::Canceled
                        | AgentTaskState::InputRequired
                        | AgentTaskState::Rejected
                        | AgentTaskState::AuthRequired,
                    ) => out.extend(self.release_held().into_iter().map(Ok)),
                }
                // usage/v1 (ADR 0056): a call report on a `working` update, which without a message
                // is all the update says (the totals are the task's, read by the adapter)
                let report_only = match (state, usage_entry(&u.metadata)) {
                    (Some(AgentTaskState::Working), Some(entry)) => {
                        out.push(Ok(usage_call_envelope(
                            &u.task_id,
                            &u.context_id,
                            entry,
                            revision.clone(),
                        )));
                        u.status.message.is_none()
                    }
                    _ => false,
                };
                // child-sessions/v1 (ADR 0072): an event of the parent's, or the object of a round
                // that ends, rides on the event's metadata; an update that says only that, while
                // working with no message, is the news and nothing else
                let news = sessions_entry(&u.metadata).and_then(|entry| {
                    sessions_envelope(&u.task_id, &u.context_id, state, entry, revision.clone())
                });
                let report_only = report_only
                    || (news.is_some()
                        && state == Some(AgentTaskState::Working)
                        && u.status.message.is_none());
                out.extend(news.map(Ok));
                // access-tier/v1 (ADR 0061): what the agent says of its tier rides on the event's
                // metadata, and on the status that follows it
                out.extend(self.note_echo(&u.metadata).refused().map(|refused| {
                    Ok(tier_rejected_envelope(
                        &u.task_id,
                        &u.context_id,
                        revision.clone(),
                        refused,
                    ))
                }));
                if !report_only {
                    let tier = self.take_echo(state);
                    out.extend(
                        status_envelopes(&u.task_id, &u.context_id, &u.status, revision, tier)
                            .into_iter()
                            .map(Ok),
                    );
                }
            }
            StreamResponse::Message(m) => {
                out.extend(self.release_held().into_iter().map(Ok));
                out.extend(self.message(&m));
            }
            StreamResponse::ArtifactUpdate(_) => {}
        }
        self.said |= out.iter().any(|e| {
            matches!(
                e,
                Ok(AgentEnvelope {
                    update: Some(AgentUpdate::Message { .. }),
                    ..
                })
            )
        });
        // what this stream says of sessions is counted, and a repeat of the last is not said again
        out.into_iter()
            .filter_map(|item| match item {
                Ok(env) if matches!(env.update, Some(AgentUpdate::ChildSessions(_))) => {
                    self.sessions_read(env, false).map(Ok)
                }
                other => Some(other),
            })
            .collect()
    }

    /// The artifact held back, now that nothing more is appended to it: kept for the end of the
    /// turn when it may be the answer, an artifact otherwise.
    fn finish_pending(&mut self) -> Vec<AgentEnvelope> {
        match self.pending.take() {
            Some(p) => self.keep_or_say(p),
            None => Vec::new(),
        }
    }

    fn keep_or_say(&mut self, p: Pending) -> Vec<AgentEnvelope> {
        if p.answer.as_deref().is_some_and(|t| !t.trim().is_empty()) {
            self.held.push(p);
            Vec::new()
        } else {
            p.into_envelopes()
        }
    }

    /// The unnamed text artifacts kept for the end of the turn, as the artifacts they are.
    fn release_held(&mut self) -> Vec<AgentEnvelope> {
        std::mem::take(&mut self.held)
            .into_iter()
            .flat_map(Pending::into_envelopes)
            .collect()
    }

    /// Collects the chunks of a reasoning stream and, when the stream ends, the envelope that logs it
    /// whole (ADR 0044): `AgentUpdate::Reasoning`, under the key `a2a:<task>:reasoning:<stream>`, so a
    /// repeat collapses. A stream whose beginning this mapper did not see (a resubscribe joined it
    /// mid-way) is not logged, and nor is one that says nothing but blanks; one the agent gave up is
    /// logged as far as it went, marked truncated.
    fn collect_reasoning(
        &mut self,
        u: &TaskArtifactUpdateEvent,
        chunk: &LiveChunk,
    ) -> Option<AgentEnvelope> {
        if chunk.kind != LiveKind::Reasoning {
            return None;
        }
        let at = self.reasoning.iter().position(|c| c.id == chunk.message_id);
        let at = match at {
            Some(at) => at,
            None if chunk.offset == 0 => {
                if self.reasoning.len() == MAX_OPEN_REASONING {
                    self.reasoning.remove(0);
                }
                self.reasoning.push(Collected {
                    id: chunk.message_id.clone(),
                    text: String::new(),
                    next: 0,
                    truncated: false,
                });
                self.reasoning.len() - 1
            }
            // Joined mid-way: the beginning is not held, so the whole is not either.
            None => return None,
        };
        self.reasoning[at].add(chunk.offset, &chunk.text);
        if chunk.end == LiveEnd::Open {
            return None;
        }
        let done = self.reasoning.remove(at);
        if done.text.trim().is_empty() {
            return None;
        }
        Some(AgentEnvelope {
            task_id: u.task_id.clone(),
            context_id: u.context_id.clone(),
            task_state: None,
            revision: revision_of(&u.metadata),
            key: IdemKey::Task(format!("a2a:{}:reasoning:{}", u.task_id, done.id)),
            update: Some(AgentUpdate::Reasoning {
                message_id: done.id,
                text: done.text,
                truncated: done.truncated || chunk.end == LiveEnd::Abandoned,
            }),
            live: None,
        })
    }

    fn artifact_update(&mut self, u: TaskArtifactUpdateEvent) -> Vec<AgentEnvelope> {
        let revision = revision_of(&u.metadata);
        let append = u.append.unwrap_or(false);
        let last = u.last_chunk == Some(true);
        let same_artifact = self
            .pending
            .as_ref()
            .is_some_and(|p| p.artifact_id == u.artifact.artifact_id);

        let mut out: Vec<AgentEnvelope> = Vec::new();
        let held = if same_artifact && append {
            let mut p = self.pending.take();
            if let Some(p) = p.as_mut() {
                // the chunks of a text are one text, as written
                p.answer = p
                    .answer
                    .take()
                    .and_then(|t| plain_text(&u.artifact.parts).map(|more| t + &more));
                p.parts.extend(u.artifact.parts);
                p.revision = revision.or(p.revision.take());
            }
            p
        } else {
            // A different artifact, or the same id sent whole again (which replaces it).
            if !same_artifact {
                out.extend(self.finish_pending());
            } else {
                self.pending = None;
            }
            Some(Pending {
                task_id: u.task_id,
                context_id: u.context_id,
                artifact_id: u.artifact.artifact_id,
                answer: answer_text(u.artifact.name.as_deref(), &u.artifact.parts),
                name: u.artifact.name,
                parts: u.artifact.parts,
                revision,
            })
        };
        match held {
            Some(p) if last => out.extend(self.keep_or_say(p)),
            other => self.pending = other,
        }
        out
    }

    fn message(&mut self, m: &Message) -> Vec<Result<AgentEnvelope, AgentError>> {
        match m.role {
            Role::Agent => {}
            Role::User | Role::Unspecified => return Vec::new(),
        }
        let text = text_of(&m.parts);
        let split = split_ui(&m.parts);
        // A trusted component the agent asks the client to draw (`trusted-components/v1`, ADR
        // 0083): a request in the message's metadata, read strictly here and checked again at the
        // core's door. The adapter drops one for a component the card did not offer.
        let trusted = m
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get(TRUSTED_COMPONENTS_EXTENSION))
            .and_then(TrustedRequestData::from_metadata_value);
        if text.is_none() && split.ui.is_empty() && trusted.is_none() {
            return Vec::new();
        }
        let task_id = m.task_id.clone().filter(|t| !t.is_empty());
        let Some(task_id) = task_id.or_else(|| self.task_id.clone()) else {
            return vec![Err(AgentError::Unsupported(
                "the agent answered with a message but no task; only task-based agents are supported"
                    .to_owned(),
            ))];
        };
        let context_id = m
            .context_id
            .clone()
            .filter(|c| !c.is_empty())
            .or_else(|| self.context_id.clone())
            .unwrap_or_default();
        self.learn(&task_id, &context_id);
        let revision = revision_of(&m.metadata);
        let mut out: Vec<Result<AgentEnvelope, AgentError>> = Vec::new();
        if let Some(text) = text {
            out.push(Ok(AgentEnvelope {
                task_id: task_id.clone(),
                context_id: context_id.clone(),
                task_state: None,
                revision: revision.clone(),
                key: IdemKey::Task(format!("a2a:msg:{}", m.message_id)),
                update: Some(AgentUpdate::Message {
                    message_id: m.message_id.clone(),
                    text,
                    is_final: true,
                    // a plain A2A `Message` says nothing about what its words are for
                    purpose: None,
                }),
                live: None,
            }));
        }
        out.extend(
            ui_envelopes(&task_id, &context_id, &revision, split.ui, |i| {
                IdemKey::Task(format!("a2a:msg:{}:ui:{i}", m.message_id))
            })
            .into_iter()
            .map(Ok),
        );
        if let Some(request) = trusted {
            out.push(Ok(AgentEnvelope {
                task_id: task_id.clone(),
                context_id: context_id.clone(),
                task_state: None,
                revision: revision.clone(),
                key: IdemKey::Task(format!("a2a:msg:{}:trusted", m.message_id)),
                update: Some(AgentUpdate::TrustedRequest(request)),
                live: None,
            }));
        }
        out
    }
}
