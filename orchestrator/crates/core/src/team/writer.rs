//! The writer of a team's hand-offs (ADR 0074 decisions 5, 6 and 10, amended 2026-12-13): what the
//! log gains when a member's turn ends, and where the notes and the results of a team are kept.
//!
//! # Where notes and results live
//!
//! In the log, and nowhere else (invariant 3). The member's note is in its `handoff_proposed`, the
//! person's edit is in the `handoff_decided` that follows, and the result of a member that ran
//! inside a fan-out is in its own `turn_finished` (`result`, and the `handoff` it asked for, which
//! is told to the fan-in member and never routed). [`routed_note`] and [`member_results`] read
//! them back; each is a pure fold over events.
//!
//! # What the writer does
//!
//! [`TeamLedger::end_turn`] takes the end of one member's turn and answers the events to append, in
//! order, and the command the fold asked for:
//!
//! * a turn that ran inside a fan-out writes `turn_finished` with its result and any hand-off it
//!   asked for, and **never** a `handoff_proposed` (decision 6);
//! * any other completed turn that ends in a hand-off (the `hand_off` tool, else the trailing
//!   `@member` line) writes `turn_finished`, then `handoff_proposed` with its number, its note and
//!   the timers' seconds ([`TeamLedger::proposed_body`]); under `auto` it also writes the
//!   `handoff_decided` the preset's mode means, by the system, so that every reader agrees;
//! * a hand-off over the cap writes `team_capped` and no proposal;
//! * a completed turn that asks for a **checkpoint** (the `checkpoint` tool, which wrote it while the
//!   turn ran, else the trailing `[checkpoint: <reason>]` line, else the preset's "pause after")
//!   writes `team_checkpoint` after `turn_finished`, and **wins over a hand-off** the same turn
//!   asked for: nothing is proposed, so nothing routes past the pause (amended 2026-12-13). A
//!   fanned-out member never pauses the team: its words are part of its result;
//! * a hand-off to a stranger, to the member itself, or with a note over 8 KiB writes no proposal,
//!   and the floor is the person's.
//!
//! It routes only what no person decides: under `auto` the members the hand-off goes to get a
//! `turn_started`, and the last member of a fan-out to end writes `fan_in`. Timers are armed by the
//! commit, and a person's or a timer's decision routes in its own commit (`route.rs`). **A hand-off carries no tier**: no type here has a
//! field for one, so the member that receives it runs at the tier the thread has.

use super::{
    HandOff, HandOffRefusal, HandoffApproval, HandoffDecision, MAX_RESULT_BYTES, MemberName,
    Pending, TeamCommand, TeamEvent, TeamLedger, TeamRefusal, TeamState, TurnOutcome, cut_bytes,
    cut_reason, trailing_checkpoint, turn_handoff,
};
use crate::event::{Actor, Delivery, Event, EventBody};
use crate::project_chat::WaitingOutcome;
use crate::prompt::is_bidi;
use crate::redact::redact_text;
use crate::step::{MAX_STEP_DETAIL_CHARS, cut_chars};
use crate::team::events::{HandoffRequest, TurnFinishedData};

/// The reason a failed turn's agent gave, as the log may keep it: untrusted text. Control
/// characters (line breaks and tabs stay) and the characters that reorder text are taken out,
/// credential-shaped text is redacted as a step's is, and it is cut to the length of a step's
/// detail. `None` when nothing is left to say.
fn failure_words(raw: &str) -> Option<String> {
    let clean: String = raw
        .chars()
        .filter(|c| (!c.is_control() || matches!(c, '\n' | '\t')) && !is_bidi(*c))
        .collect();
    let redacted = redact_text(clean.trim());
    let kept = redacted.trim();
    (!kept.is_empty()).then(|| cut_chars(kept, MAX_STEP_DETAIL_CHARS))
}

/// The end of one member's turn, as the dispatcher reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnEnd {
    /// The member whose turn ended.
    pub member: MemberName,
    /// How it ended.
    pub outcome: TurnOutcome,
    /// The member's final message: data it wrote.
    pub final_message: String,
    /// The `hand_off` tool calls of the turn; the first one counts.
    pub tool_handoffs: Vec<HandOff>,
    /// The words of the status that ended a turn that failed, as the agent sent them.
    pub reason: Option<String>,
}

/// One event to append, with who it is the act of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenEvent {
    /// The member's agent for what the member did, the system for what the core decided.
    pub actor: Actor,
    /// The body.
    pub body: EventBody,
}

/// What became of the hand-off a turn ended with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandoffFate {
    /// The turn asked for none.
    NoneAsked,
    /// The member ran inside a fan-out: its request is part of its result.
    InResult,
    /// Proposed, with this number.
    Proposed(u32),
    /// Over `maxHandoffs`: `team_capped` was written and nothing was routed.
    Capped,
    /// Not a hand-off: a name that is no member, or the member itself. The floor is the person's.
    NotATeammate,
    /// The hand-off was not read (a note over the bound). The floor is the person's.
    Refused(HandOffRefusal),
    /// The turn also asked for a checkpoint, which wins: nothing was proposed, and the floor is the
    /// person's at the checkpoint.
    PausedByCheckpoint,
}

/// What [`TeamLedger::end_turn`] answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenTurn {
    /// The events to append, in order, in one commit.
    pub events: Vec<WrittenEvent>,
    /// What the fold asks of the caller: arm the timers, route, or fan in.
    pub command: Option<TeamCommand>,
    /// What became of the hand-off.
    pub fate: HandoffFate,
    /// Whether a hand-off or a checkpoint now waits for the person, which blocks the thread.
    pub waits: bool,
    /// The number of the checkpoint the turn left waiting, if it did (the one the `checkpoint` tool
    /// wrote while the turn ran, or the one this commit writes).
    pub checkpoint: Option<u32>,
}

/// Why a member could not ask for a checkpoint while its turn runs.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CheckpointAskRefusal {
    /// The name is no member of the team.
    #[error("no such member in the team")]
    NotAMember,
    /// The member's turn is not running: it never started, or it ended already.
    #[error("the member has no turn running")]
    NotRunning,
    /// The member runs inside a fan-out: it does not pause the team, its words are its result.
    #[error("a member inside a fan-out does not pause the team")]
    FannedOut,
    /// The reason has no words in it.
    #[error("a checkpoint has a reason")]
    BlankReason,
}

/// Why the end of a turn was not written. Nothing was written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TurnRefusal {
    /// The name is no member of the team.
    #[error("no such member in the team")]
    NotAMember,
    /// The member's turn is not running: it never started, or it ended or was stopped already.
    /// A turn that is over proposes nothing.
    #[error("the member has no turn running")]
    NotRunning,
}

/// Whether `body` is a person's words to the team, which take the floor (decision 4). In a chat of a shared project a
/// message that waits is none until its turn (ADR 0139).
pub(super) fn speaks(body: &EventBody) -> bool {
    match body {
        EventBody::UserMessage(said) => said.delivery != Some(Delivery::Wait),
        EventBody::MessageWaited(waited) => waited.outcome == WaitingOutcome::Started,
        _ => false,
    }
}

impl TeamLedger {
    /// A person spoke: the count starts again and nothing waits (ADR 0074 decision 4). The log
    /// says it as a `user_message`, which [`TeamLedger::replay_for_writing`] folds with this.
    pub fn person_spoke(&mut self) {
        self.count = 0;
        self.pending = None;
        self.state = if self.fan_in.is_some() {
            TeamState::FanningIn
        } else if self.running.is_empty() {
            TeamState::Idle
        } else {
            TeamState::Working
        };
    }

    /// Rebuilds the ledger a writer needs from a thread's log: the settings `team_formed` carries
    /// (`maxHandoffs`, `handoffApproval`; the defaults when it does not), every team event in order,
    /// and each message of a person at its turn as [`TeamLedger::person_spoke`]. `expiry_seconds` is the deployment's
    /// approval expiry. Events before `team_formed` are skipped.
    ///
    /// A person's own fan-out is not in the log, so a replay does not know it: see the ADR's note.
    ///
    /// # Errors
    /// [`TeamRefusal::NotFormed`] when the log has no `team_formed`, and what
    /// [`TeamLedger::formed`] refuses.
    pub fn replay_for_writing(events: &[Event], expiry_seconds: u32) -> Result<Self, TeamRefusal> {
        let mut ledger: Option<TeamLedger> = None;
        for event in events {
            match (&event.body, ledger.as_mut()) {
                (EventBody::TeamFormed(d), None) => {
                    ledger = Some(
                        TeamLedger::formed(d.lead.clone(), d.members.clone(), d.max_handoffs)?
                            .with_approval(d.handoff_approval.unwrap_or_default(), expiry_seconds)
                            .with_checkpoints(d.checkpoints.clone().unwrap_or_default()),
                    );
                }
                (body, Some(ledger)) if speaks(body) => ledger.person_spoke(),
                (body, Some(ledger)) => {
                    if let Some(team) = TeamEvent::from_body(body) {
                        ledger.apply(team);
                    }
                }
                (_, None) => {}
            }
        }
        ledger.ok_or(TeamRefusal::NotFormed)
    }

    /// The `team_checkpoint` a running member asks for with the `checkpoint` tool (amended
    /// 2026-12-13): the event to append, as the member's own, and the ledger moves as the log will
    /// when it is read back. The reason is cut at [`MAX_REASON_BYTES`](super::MAX_REASON_BYTES).
    ///
    /// # Errors
    /// [`CheckpointAskRefusal`]: the member is unknown, has no turn running, runs inside a
    /// fan-out, or the reason is blank. Nothing changed.
    pub fn ask_checkpoint(
        &mut self,
        member: &MemberName,
        reason: &str,
    ) -> Result<WrittenEvent, CheckpointAskRefusal> {
        let agent = self
            .member(member)
            .ok_or(CheckpointAskRefusal::NotAMember)?
            .agent
            .clone();
        if !self.running.contains(member) {
            return Err(CheckpointAskRefusal::NotRunning);
        }
        if self.is_fanned_out(member) {
            return Err(CheckpointAskRefusal::FannedOut);
        }
        if reason.trim().is_empty() {
            return Err(CheckpointAskRefusal::BlankReason);
        }
        self.apply(TeamEvent::Checkpoint {
            member: member.clone(),
            reason: cut_reason(reason.trim()),
        });
        Ok(WrittenEvent {
            actor: Actor::agent(&agent, None),
            body: self.checkpoint_body(member.clone(), reason.trim()),
        })
    }

    /// Folds the end of `turn` and answers the events it writes (see the module's notes). The
    /// ledger moves as the log will when it is read back: the caller appends `events` in one
    /// commit, or drops the ledger.
    ///
    /// # Errors
    /// [`TurnRefusal`]: the member is unknown, or has no turn running. Nothing changed.
    pub fn end_turn(&mut self, turn: TurnEnd) -> Result<WrittenTurn, TurnRefusal> {
        let agent = self
            .member(&turn.member)
            .ok_or(TurnRefusal::NotAMember)?
            .agent
            .clone();
        if !self.running.contains(&turn.member) {
            return Err(TurnRefusal::NotRunning);
        }
        let by_member = Actor::agent(&agent, None);
        let by_system = Actor::system();
        let fanned = self.is_fanned_out(&turn.member);

        // A hand-off is read from a turn that completed; a failed or stopped one asks for none.
        let (asked, unread) = match turn.outcome {
            TurnOutcome::Completed => {
                match turn_handoff(&turn.tool_handoffs, &turn.final_message) {
                    Ok(asked) => (asked, None),
                    Err(refusal) => (None, Some(refusal)),
                }
            }
            TurnOutcome::Failed | TurnOutcome::Stopped => (None, None),
        };

        let result = (fanned && !turn.final_message.trim().is_empty())
            .then(|| cut_result(&turn.final_message));
        let handoff = if fanned {
            asked.as_ref().map(|h| HandoffRequest {
                to: h.to.clone(),
                note: h.note.clone(),
            })
        } else {
            None
        };
        let reason = match turn.outcome {
            TurnOutcome::Failed => turn.reason.as_deref().and_then(failure_words),
            TurnOutcome::Completed | TurnOutcome::Stopped => None,
        };
        let mut events = vec![WrittenEvent {
            actor: by_member.clone(),
            body: EventBody::TurnFinished(TurnFinishedData {
                member: turn.member.clone(),
                outcome: turn.outcome,
                result,
                handoff,
                reason,
            }),
        }];
        let mut command = self.apply(TeamEvent::TurnFinished {
            member: turn.member.clone(),
            outcome: turn.outcome,
        });

        // The last member of a fan-out to end hands the floor to the member that fanned out: its
        // `fan_in` is written in the commit of this `turn_finished`, so no replica can miss it.
        if let Some(TeamCommand::FanIn { from, .. }) = &command
            && self.member(from).is_some()
        {
            let event = TeamEvent::FanIn {
                member: from.clone(),
            };
            self.apply(event.clone());
            events.push(WrittenEvent {
                actor: by_system.clone(),
                body: event.into_body(),
            });
        }

        // A checkpoint pauses the team (decision 11): the member asked while it ran (the tool wrote
        // it, and the ledger holds it), or in the last line of its answer, or its preset says
        // "pause after". Only a completed turn that is not inside a fan-out pauses.
        let mut paused = false;
        if !fanned && turn.outcome == TurnOutcome::Completed {
            let own = matches!(
                &self.pending,
                Some(Pending::Checkpoint { member, .. }) if member == &turn.member
            );
            let (reason, actor) = match trailing_checkpoint(&turn.final_message) {
                Some(reason) => (Some(reason), by_member.clone()),
                None => (
                    match self.checkpoint_after(&turn.member, turn.outcome) {
                        Some(TeamEvent::Checkpoint { reason, .. }) => Some(reason),
                        _ => None,
                    },
                    by_system.clone(),
                ),
            };
            paused = own || reason.is_some();
            if let (false, Some(reason)) = (own, reason) {
                self.apply(TeamEvent::Checkpoint {
                    member: turn.member.clone(),
                    reason: reason.clone(),
                });
                events.push(WrittenEvent {
                    actor,
                    body: self.checkpoint_body(turn.member.clone(), &reason),
                });
            }
        }

        let fate = if fanned {
            if asked.is_some() {
                HandoffFate::InResult
            } else {
                HandoffFate::NoneAsked
            }
        } else if paused && asked.is_some() {
            // the checkpoint wins: nothing is proposed, so nothing routes past the pause
            HandoffFate::PausedByCheckpoint
        } else if let Some(refusal) = unread {
            HandoffFate::Refused(refusal)
        } else if let Some(asked) = asked {
            let before = self.proposal;
            let proposed = self.apply(TeamEvent::HandoffProposed {
                from: turn.member.clone(),
                to: asked.to.clone(),
            });
            if self.proposal > before {
                // `asked.note` is within the bound: `HandOff` was built under it.
                let body = self
                    .proposed_body(turn.member.clone(), asked.to.clone(), &asked.note)
                    .map_err(|_| TurnRefusal::NotAMember)?;
                events.push(WrittenEvent {
                    actor: by_member,
                    body,
                });
                if matches!(self.approval, HandoffApproval::Auto) {
                    // The ledger decided it by itself; the log says so for every other reader,
                    // and the members it goes to start their turns in the same commit.
                    events.push(WrittenEvent {
                        actor: by_system.clone(),
                        body: TeamEvent::HandoffDecided {
                            decision: HandoffDecision::Auto,
                        }
                        .into_body(),
                    });
                    if let Some(TeamCommand::Route { to, .. }) = &proposed {
                        for member in to {
                            let started = TeamEvent::TurnStarted {
                                member: member.clone(),
                            };
                            self.apply(started.clone());
                            events.push(WrittenEvent {
                                actor: by_system.clone(),
                                body: started.into_body(),
                            });
                        }
                    }
                }
                command = proposed;
                HandoffFate::Proposed(self.proposal)
            } else if let Some(TeamCommand::Capped { refused }) = proposed {
                events.push(WrittenEvent {
                    actor: by_system,
                    body: TeamEvent::Capped {
                        refused: refused.clone(),
                    }
                    .into_body(),
                });
                command = Some(TeamCommand::Capped { refused });
                HandoffFate::Capped
            } else {
                HandoffFate::NotATeammate
            }
        } else {
            HandoffFate::NoneAsked
        };

        let waits = matches!(
            self.pending,
            Some(Pending::Handoff { .. } | Pending::Checkpoint { .. })
        );
        let checkpoint = match &self.pending {
            Some(Pending::Checkpoint { checkpoint, .. }) => Some(*checkpoint),
            _ => None,
        };
        Ok(WrittenTurn {
            events,
            command,
            fate,
            waits,
            checkpoint,
        })
    }
}

/// A result cut at [`MAX_RESULT_BYTES`] on a character boundary, with `…` after a cut, so that
/// whoever renders it sees that it was cut.
fn cut_result(text: &str) -> String {
    let (kept, cut) = cut_bytes(text, MAX_RESULT_BYTES);
    if cut {
        format!("{kept}…")
    } else {
        kept.to_owned()
    }
}

/// The note hand-off number `proposal` goes with: the person's edit when they made one, else the
/// member's own, else none. A log written before numbers is counted by its `handoff_proposed`
/// events.
pub fn routed_note(events: &[Event], proposal: u32) -> Option<String> {
    let mut counted = 0_u32;
    let mut found = false;
    let mut note = None;
    for event in events {
        match &event.body {
            EventBody::HandoffProposed(d) => {
                counted = counted.saturating_add(1);
                let number = if d.proposal > 0 { d.proposal } else { counted };
                found = number == proposal;
                note = if found { d.note.clone() } else { None };
            }
            EventBody::HandoffDecided(d) if found => {
                if let HandoffDecision::Edit { note: edited } = &d.decision {
                    note = Some(edited.clone());
                }
            }
            _ => {}
        }
    }
    note
}

/// The results of `members`, each from its latest `turn_finished`, in the order given: what a
/// fan-in member is given ([`fan_in_results`](super::fan_in_results)). A member with no finished
/// turn has none.
pub fn member_results(events: &[Event], members: &[MemberName]) -> Vec<super::MemberResult> {
    members
        .iter()
        .filter_map(|name| {
            events.iter().rev().find_map(|event| match &event.body {
                EventBody::TurnFinished(d) if &d.member == name => Some(super::MemberResult {
                    member: name.clone(),
                    outcome: d.outcome,
                    text: d.result.clone().unwrap_or_default(),
                    handoff: d.handoff.as_ref().map(|h| HandOff {
                        to: h.to.clone(),
                        note: h.note.clone(),
                    }),
                }),
                _ => None,
            })
        })
        .collect()
}
