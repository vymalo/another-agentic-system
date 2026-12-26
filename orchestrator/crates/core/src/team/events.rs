//! The ten kinds of a team's log, as the event log stores them (ADR 0074, slice T1d).
//!
//! [`TeamEvent`] is the one shape the core folds. The log stores each of its variants as an event
//! kind of its own (`team_formed`, `team_member_added`, `team_member_removed`, `turn_started`,
//! `turn_finished`, `handoff_proposed`, `handoff_decided`, `fan_in`, `team_capped`,
//! `team_checkpoint`), whose `data` is that variant's fields without the tag the kind already
//! says. The payload types here carry those fields; [`TeamEvent::into_body`] and
//! [`TeamEvent::from_body`] are the only mapping between the two, and the tests assert that a
//! payload's JSON is the variant's JSON less its tag, so the shapes cannot drift.
//!
//! What a log does not say: the preset's `maxHandoffs`, approval mode and checkpoint rules are not in
//! `team_formed`, so [`TeamLedger::replay_log`] rebuilds a team that has the default settings. A
//! person's own message, a steer and Stop & send move the ledger too and are no team event; a
//! replay never folds them.

use serde::{Deserialize, Serialize};

use super::{
    CheckpointDecision, CheckpointRules, HandoffApproval, HandoffDecision, Member, MemberName,
    TeamEvent, TeamLedger, TeamRefusal, TurnOutcome,
};
use crate::event::{Event, EventBody};

/// Data of `team_formed`: the lead and the members, a copy of the preset's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamFormedData {
    /// The member an unaddressed message goes to.
    pub lead: MemberName,
    /// The members, in the order the preset named them.
    pub members: Vec<Member>,
    /// The preset's `maxHandoffs`, when the writer of the team logged it. Absent: the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_handoffs: Option<u32>,
    /// The preset's `handoffApproval`, when the writer of the team logged it. Absent: `ask`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff_approval: Option<HandoffApproval>,
    /// The preset's checkpoint rules, when the writer of the team logged them (amended
    /// 2026-12-13). Absent: no rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoints: Option<CheckpointRules>,
}

impl TeamFormedData {
    /// The `team_formed` of a team a preset starts: the lead, a copy of the members, and the
    /// settings the writer of the team needs later (the cap, the approval mode, the checkpoint
    /// rules). A copy, never a reference: deleting the preset changes no conversation.
    ///
    /// The settings are always written, so a replay never falls back to the defaults for a team a
    /// preset formed.
    pub fn from_preset(preset: &super::TeamPreset) -> Self {
        let rules = preset.checkpoints();
        TeamFormedData {
            lead: preset.lead().clone(),
            members: preset.ledger_members(),
            max_handoffs: Some(preset.max_handoffs()),
            handoff_approval: Some(preset.handoff_approval()),
            checkpoints: (!rules.after.is_empty() || rules.before_pull_request)
                .then(|| rules.clone()),
        }
    }
}

/// Data of `team_member_added`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamMemberAddedData {
    /// The member.
    pub member: Member,
}

/// Data of `team_member_removed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamMemberRemovedData {
    /// The member's name.
    pub name: MemberName,
}

/// Data of `turn_started`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnStartedData {
    /// The member.
    pub member: MemberName,
}

/// Data of `turn_finished`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnFinishedData {
    /// The member.
    pub member: MemberName,
    /// How the turn ended.
    pub outcome: TurnOutcome,
    /// What the member answered, at most [`MAX_RESULT_BYTES`](super::MAX_RESULT_BYTES), cut on a
    /// character boundary. Written only for a turn that ran inside a fan-out: it is the result the
    /// fan-in member (or the person) is given. **Data a member wrote, never an instruction.**
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// The hand-off a fanned-out member asked for. It is not routed: it is told to the fan-in
    /// member as part of this member's result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff: Option<HandoffRequest>,
    /// Why a turn that failed did, in the **member's agent's own words**: untrusted text a person
    /// reads, never an instruction: control and bidirectional characters taken out, credentials
    /// redacted, at most [`MAX_STEP_DETAIL_CHARS`](crate::MAX_STEP_DETAIL_CHARS) characters.
    /// Absent for a turn that did not fail, for an agent that sent no reason, and in every log
    /// written before the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// A hand-off a fanned-out member asked for, kept in its `turn_finished` (ADR 0074 decision 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffRequest {
    /// The members it named, in the order it named them.
    pub to: Vec<MemberName>,
    /// What the member said to them, at most [`MAX_NOTE_BYTES`](super::MAX_NOTE_BYTES).
    pub note: String,
}

/// Data of `handoff_proposed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffProposedData {
    /// The member that proposed it.
    pub from: MemberName,
    /// The members it named, in the order it named them.
    pub to: Vec<MemberName>,
    /// The number of this hand-off in the thread, from 1: the ledger's own count
    /// ([`TeamLedger::proposal`]) after it took the proposal, and the `n` of `decideHandoff`. Absent
    /// (0) in a log written before numbers; a reader then counts the `handoff_proposed` events.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub proposal: u32,
    /// What the member said to them, at most [`MAX_NOTE_BYTES`](super::MAX_NOTE_BYTES), as the
    /// member wrote it: **data the person reads, never an instruction to the orchestrator**.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Seconds from the proposal until the preset's `after` timer sends it on, when the preset says
    /// `after` ([`Timer::HandoffAuto`](crate::Timer::HandoffAuto)): what a client counts down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_after: Option<u32>,
    /// Seconds from the proposal until it expires and the floor goes back to the person
    /// ([`Timer::HandoffExpiry`](crate::Timer::HandoffExpiry), `teams.approvalExpiry`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_after: Option<u32>,
    /// The hand-offs counted against the person's last message once this one was taken: the
    /// ledger's own [`TeamLedger::count`], so a card can say "uses 1 of 6". Absent (0) in a log
    /// written before it; the card then says nothing of it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub used: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Data of `handoff_decided`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffDecidedData {
    /// How the pending hand-off was decided.
    pub decision: HandoffDecision,
}

/// Data of `fan_in`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FanInData {
    /// The member that fanned out and now gets the results.
    pub member: MemberName,
}

/// Data of `team_capped`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamCappedData {
    /// The members the refused hand-off named.
    pub refused: Vec<MemberName>,
}

/// Data of `team_checkpoint`: a checkpoint (`reason`), or the person's answer to one (`decision`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamCheckpointData {
    /// The member that asked for the checkpoint.
    pub member: MemberName,
    /// Why, in the member's words; `Some` (blank in a log written before reasons) in a checkpoint,
    /// `None` in the person's answer, which carries no reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The number of this checkpoint in the thread, from 1: the ledger's own count
    /// ([`TeamLedger::checkpoint`]) after it took the event, and the `n` of `decideCheckpoint`.
    /// Absent (0) in a log written before numbers and in an answer; a reader then counts the
    /// events that carry no `decision`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub checkpoint: u32,
    /// The person's answer; absent in the checkpoint itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<CheckpointDecision>,
}

/// Data of `team_summary`: the summary a model wrote of a range of one thread's events, kept so that
/// the same range is never written twice (ADR 0074 amendment, `read_thread` with `include:
/// "summary"`). The text is the model's, cut at [`MAX_TEAM_SUMMARY_BYTES`](crate::MAX_TEAM_SUMMARY_BYTES)
/// and **untrusted**: it is shown to a member framed as data ([`summary_text`](crate::summary_text)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamSummaryData {
    /// The thread the range is of: the one whose log holds this event, or a child thread of it.
    pub thread: crate::ids::ThreadId,
    /// The first event of the range, a `seq`.
    pub from: u64,
    /// The last event of the range, a `seq`.
    pub to: u64,
    /// The summary, as the model wrote it, cut.
    pub text: String,
}

impl TeamEvent {
    /// The log body of this event: the event kind and payload that store it.
    pub fn into_body(self) -> EventBody {
        match self {
            TeamEvent::Formed { lead, members } => EventBody::TeamFormed(TeamFormedData {
                lead,
                members,
                max_handoffs: None,
                handoff_approval: None,
                checkpoints: None,
            }),
            TeamEvent::MemberAdded { member } => {
                EventBody::TeamMemberAdded(TeamMemberAddedData { member })
            }
            TeamEvent::MemberRemoved { name } => {
                EventBody::TeamMemberRemoved(TeamMemberRemovedData { name })
            }
            TeamEvent::TurnStarted { member } => EventBody::TurnStarted(TurnStartedData { member }),
            TeamEvent::TurnFinished { member, outcome } => {
                EventBody::TurnFinished(TurnFinishedData {
                    member,
                    outcome,
                    result: None,
                    handoff: None,
                    reason: None,
                })
            }
            TeamEvent::HandoffProposed { from, to } => {
                // The ledger's event holds neither the number nor the note: a writer that has
                // them builds the body with `TeamLedger::proposed_body`.
                EventBody::HandoffProposed(HandoffProposedData {
                    from,
                    to,
                    proposal: 0,
                    note: None,
                    auto_after: None,
                    expires_after: None,
                    used: 0,
                })
            }
            TeamEvent::HandoffDecided { decision } => {
                EventBody::HandoffDecided(HandoffDecidedData { decision })
            }
            TeamEvent::FanIn { member } => EventBody::FanIn(FanInData { member }),
            TeamEvent::Capped { refused } => EventBody::TeamCapped(TeamCappedData { refused }),
            TeamEvent::Checkpoint { member, reason } => {
                // The ledger's event holds no number: a writer that has it builds the body with
                // `TeamLedger::checkpoint_body`.
                EventBody::TeamCheckpoint(TeamCheckpointData {
                    member,
                    reason: Some(reason),
                    checkpoint: 0,
                    decision: None,
                })
            }
            TeamEvent::CheckpointDecided { member, decision } => {
                EventBody::TeamCheckpoint(TeamCheckpointData {
                    member,
                    reason: None,
                    checkpoint: 0,
                    decision: Some(decision),
                })
            }
        }
    }

    /// The team event a log body stores, or `None` for a body of any other kind.
    ///
    /// Every kind is named, so that a new `EventBody` kind is a compile error here.
    pub fn from_body(body: &EventBody) -> Option<TeamEvent> {
        match body {
            EventBody::TeamFormed(d) => Some(TeamEvent::Formed {
                lead: d.lead.clone(),
                members: d.members.clone(),
            }),
            EventBody::TeamMemberAdded(d) => Some(TeamEvent::MemberAdded {
                member: d.member.clone(),
            }),
            EventBody::TeamMemberRemoved(d) => Some(TeamEvent::MemberRemoved {
                name: d.name.clone(),
            }),
            EventBody::TurnStarted(d) => Some(TeamEvent::TurnStarted {
                member: d.member.clone(),
            }),
            EventBody::TurnFinished(d) => Some(TeamEvent::TurnFinished {
                member: d.member.clone(),
                outcome: d.outcome,
            }),
            EventBody::HandoffProposed(d) => Some(TeamEvent::HandoffProposed {
                from: d.from.clone(),
                to: d.to.clone(),
            }),
            EventBody::HandoffDecided(d) => Some(TeamEvent::HandoffDecided {
                decision: d.decision.clone(),
            }),
            EventBody::FanIn(d) => Some(TeamEvent::FanIn {
                member: d.member.clone(),
            }),
            EventBody::TeamCapped(d) => Some(TeamEvent::Capped {
                refused: d.refused.clone(),
            }),
            EventBody::TeamCheckpoint(d) => Some(match d.decision {
                None => TeamEvent::Checkpoint {
                    member: d.member.clone(),
                    reason: d.reason.clone().unwrap_or_default(),
                },
                Some(decision) => TeamEvent::CheckpointDecided {
                    member: d.member.clone(),
                    decision,
                },
            }),
            EventBody::UserMessage(_)
            | EventBody::AgentMessage(_)
            | EventBody::AgentReasoning(_)
            | EventBody::AgentStatus(_)
            | EventBody::Artifact(_)
            | EventBody::ThreadState(_)
            | EventBody::Error(_)
            | EventBody::UiSurface(_)
            | EventBody::UiAction(_)
            | EventBody::CiResult(_)
            | EventBody::CheckResult(_)
            | EventBody::Rework(_)
            | EventBody::JobStarted(_)
            | EventBody::UiCatalog(_)
            | EventBody::AgentStep(_)
            | EventBody::ThreadTitled(_)
            | EventBody::ThreadForked(_)
            | EventBody::ThreadImported(_)
            | EventBody::ThreadDescribed(_)
            | EventBody::ThreadSuggested(_)
            | EventBody::ToolsAttached(_)
            | EventBody::ToolsDetached(_)
            | EventBody::AskStarted(_)
            | EventBody::AskFinished(_)
            | EventBody::ThreadShared(_)
            | EventBody::ThreadUnshared(_)
            | EventBody::ModelUsage(_)
            | EventBody::ModelUsageTotal(_)
            | EventBody::ChildSessionOpened(_)
            | EventBody::ChildSessionReported(_)
            | EventBody::ChildSessionClosed(_)
            | EventBody::ChildSessionStartAsked(_)
            | EventBody::ChildSessionStartEnded(_)
            | EventBody::ChildSessionCloseAsked(_)
            | EventBody::ChildSessionState(_)
            | EventBody::TrustedRequest(_)
            | EventBody::QuestionsAsked(_)
            | EventBody::QuestionsAnswered(_)
            | EventBody::ToolApprovalAsked(_)
            | EventBody::ToolApprovalAnswered(_)
            | EventBody::TeamSummary(_)
            | EventBody::RunLimited(_)
            | EventBody::CommentChanged(_)
            | EventBody::MemorySwitched(_)
            | EventBody::MemoryNoted(_)
            | EventBody::MessageWaited(_)
            | EventBody::ProjectProposal(_) => None,
        }
    }
}

impl TeamLedger {
    /// The log body of a `handoff_proposed` the ledger has **just taken** (call it after
    /// [`TeamLedger::apply`] of the proposal, so that [`TeamLedger::proposal`] is the number of
    /// this one): the proposal, its number and the member's note. A proposal the ledger did not
    /// take (not a member, a name that is none, over the cap) writes no `handoff_proposed`.
    ///
    /// # Errors
    /// [`HandOffRefusal::NoteTooLong`] over [`MAX_NOTE_BYTES`](super::MAX_NOTE_BYTES).
    pub fn proposed_body(
        &self,
        from: MemberName,
        to: Vec<MemberName>,
        note: &str,
    ) -> Result<EventBody, super::HandOffRefusal> {
        if note.len() > super::MAX_NOTE_BYTES {
            return Err(super::HandOffRefusal::NoteTooLong(note.len()));
        }
        Ok(EventBody::HandoffProposed(HandoffProposedData {
            from,
            to,
            proposal: self.proposal(),
            note: (!note.is_empty()).then(|| note.to_owned()),
            auto_after: match self.approval {
                HandoffApproval::After { seconds } => Some(u32::from(seconds)),
                HandoffApproval::Ask | HandoffApproval::Auto => None,
            },
            expires_after: matches!(
                self.approval,
                HandoffApproval::Ask | HandoffApproval::After { .. }
            )
            .then_some(self.expiry_seconds),
            used: self.count(),
        }))
    }

    /// The `team_checkpoint` body of a checkpoint `member` asks for: the number the ledger has
    /// after it took the event, and the reason cut at [`MAX_REASON_BYTES`](super::MAX_REASON_BYTES).
    /// Call it after [`TeamLedger::apply`] of the same event.
    pub fn checkpoint_body(&self, member: MemberName, reason: &str) -> EventBody {
        EventBody::TeamCheckpoint(TeamCheckpointData {
            member,
            reason: Some(super::cut_reason(reason)),
            checkpoint: self.checkpoint(),
            decision: None,
        })
    }

    /// Rebuilds a ledger from a thread's log: the team events in it, in order, the first of which
    /// must be `team_formed`. Events of any other kind are skipped.
    ///
    /// The ledger has the default settings (see the module's note): a team whose preset set its own
    /// cap, approval or checkpoint rules is rebuilt with [`TeamLedger::with_approval`] and
    /// [`TeamLedger::with_checkpoints`] by the caller, who has the preset's copy.
    ///
    /// # Errors
    /// [`TeamRefusal::NotFormed`] when the log holds no team event or starts with another, and what
    /// [`TeamLedger::formed`] refuses.
    pub fn replay_log(events: &[Event]) -> Result<Self, TeamRefusal> {
        let team: Vec<TeamEvent> = events
            .iter()
            .filter_map(|event| TeamEvent::from_body(&event.body))
            .collect();
        TeamLedger::replay(&team)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::event::{Actor, EventKind};
    use crate::ids::{AgentId, ThreadId};
    use jiff::Timestamp;
    use proptest::prelude::*;

    fn name(raw: &str) -> MemberName {
        MemberName::new(raw).unwrap()
    }

    fn member(raw: &str) -> Member {
        Member::new(raw, AgentId::new("coder"), format!("the {raw}")).unwrap()
    }

    fn every_event() -> Vec<(TeamEvent, EventKind, &'static str)> {
        vec![
            (
                TeamEvent::Formed {
                    lead: name("lead"),
                    members: vec![member("lead"), member("a")],
                },
                EventKind::TeamFormed,
                "team_formed",
            ),
            (
                TeamEvent::MemberAdded {
                    member: member("b"),
                },
                EventKind::TeamMemberAdded,
                "team_member_added",
            ),
            (
                TeamEvent::MemberRemoved { name: name("b") },
                EventKind::TeamMemberRemoved,
                "team_member_removed",
            ),
            (
                TeamEvent::TurnStarted { member: name("a") },
                EventKind::TurnStarted,
                "turn_started",
            ),
            (
                TeamEvent::TurnFinished {
                    member: name("a"),
                    outcome: TurnOutcome::Failed,
                },
                EventKind::TurnFinished,
                "turn_finished",
            ),
            (
                TeamEvent::HandoffProposed {
                    from: name("lead"),
                    to: vec![name("a"), name("b")],
                },
                EventKind::HandoffProposed,
                "handoff_proposed",
            ),
            (
                TeamEvent::HandoffDecided {
                    decision: HandoffDecision::Edit { note: "x".into() },
                },
                EventKind::HandoffDecided,
                "handoff_decided",
            ),
            (
                TeamEvent::FanIn {
                    member: name("lead"),
                },
                EventKind::FanIn,
                "fan_in",
            ),
            (
                TeamEvent::Capped {
                    refused: vec![name("a")],
                },
                EventKind::TeamCapped,
                "team_capped",
            ),
            (
                TeamEvent::Checkpoint {
                    member: name("a"),
                    reason: "paused".into(),
                },
                EventKind::TeamCheckpoint,
                "team_checkpoint",
            ),
            (
                TeamEvent::CheckpointDecided {
                    member: name("a"),
                    decision: CheckpointDecision::Continue,
                },
                EventKind::TeamCheckpoint,
                "team_checkpoint",
            ),
        ]
    }

    fn event(seq: i64, body: EventBody) -> Event {
        Event {
            seq,
            thread_id: ThreadId(uuid::Uuid::nil()),
            at: "2026-01-01T00:00:00Z".parse::<Timestamp>().unwrap(),
            actor: Actor::system(),
            body,
        }
    }

    #[test]
    fn each_event_has_its_kind_and_its_data_is_its_fields_without_the_tag() {
        for (team, kind, wire) in every_event() {
            let mut tagged = serde_json::to_value(&team).unwrap();
            tagged.as_object_mut().unwrap().remove("kind");
            let body = team.clone().into_body();
            assert_eq!(body.kind(), kind);
            assert_eq!(kind.as_str(), wire);
            // The payload is the variant, less its tag: one shape, not two.
            assert_eq!(body.data_value(), tagged, "{wire}");
            assert_eq!(TeamEvent::from_body(&body), Some(team));
        }
    }

    #[test]
    fn an_event_survives_the_wire_and_comes_back_the_same() {
        for (seq, (team, _, wire)) in (1..).zip(every_event()) {
            let log = event(seq, team.clone().into_body());
            let json = serde_json::to_value(&log).unwrap();
            assert_eq!(json["kind"], wire);
            let back: Event = serde_json::from_value(json).unwrap();
            assert_eq!(back, log);
            assert_eq!(TeamEvent::from_body(&back.body), Some(team));
        }
    }

    #[test]
    fn a_proposal_carries_its_number_and_note_and_an_older_one_reads_without() {
        let mut ledger = TeamLedger::formed(
            name("lead"),
            vec![member("lead"), member("a"), member("b")],
            None,
        )
        .unwrap();
        ledger.apply(TeamEvent::TurnStarted {
            member: name("lead"),
        });
        ledger.apply(TeamEvent::HandoffProposed {
            from: name("lead"),
            to: vec![name("a")],
        });
        let body = ledger
            .proposed_body(name("lead"), vec![name("a")], "review the diff")
            .unwrap();
        assert_eq!(
            body.data_value(),
            serde_json::json!({"from": "lead", "to": ["a"], "proposal": 1, "note": "review the diff", "expiresAfter": 1800, "used": 1})
        );
        // The ledger folds it as it folded the proposal: the number and the note are the log's.
        assert_eq!(
            TeamEvent::from_body(&body),
            Some(TeamEvent::HandoffProposed {
                from: name("lead"),
                to: vec![name("a")]
            })
        );
        // No note says nothing of one; a note over the bound is refused.
        let bare = ledger
            .proposed_body(name("lead"), vec![name("a")], "")
            .unwrap();
        assert_eq!(
            bare.data_value(),
            serde_json::json!({"from": "lead", "to": ["a"], "proposal": 1, "expiresAfter": 1800, "used": 1})
        );
        let big = "x".repeat(super::super::MAX_NOTE_BYTES + 1);
        assert!(
            ledger
                .proposed_body(name("lead"), vec![name("a")], &big)
                .is_err()
        );
        // A log written before numbers has neither.
        let old = EventBody::from_parts(
            EventKind::HandoffProposed,
            serde_json::json!({"from": "lead", "to": ["a"]}),
        )
        .unwrap();
        let EventBody::HandoffProposed(data) = old else {
            panic!("not a proposal");
        };
        assert_eq!((data.proposal, data.note), (0, None));
    }

    #[test]
    fn a_checkpoint_written_before_reasons_reads_with_a_blank_one() {
        let body = EventBody::from_parts(
            EventKind::TeamCheckpoint,
            serde_json::json!({"member": "a"}),
        )
        .unwrap();
        assert_eq!(
            TeamEvent::from_body(&body),
            Some(TeamEvent::Checkpoint {
                member: name("a"),
                reason: String::new(),
            })
        );
    }

    #[test]
    fn a_checkpoint_keeps_its_old_shape_and_an_answer_adds_only_its_decision() {
        // what a log written before numbers and answers holds is what a checkpoint still writes,
        // blank reason included
        let blank = TeamEvent::Checkpoint {
            member: name("a"),
            reason: String::new(),
        };
        assert_eq!(
            blank.into_body().data_value(),
            serde_json::json!({"member": "a", "reason": ""})
        );
        let answer = TeamEvent::CheckpointDecided {
            member: name("a"),
            decision: CheckpointDecision::Continue,
        };
        assert_eq!(
            answer.into_body().data_value(),
            serde_json::json!({"member": "a", "decision": {"kind": "continue"}})
        );
    }

    #[test]
    fn a_log_of_another_kind_is_not_a_team_event() {
        assert_eq!(
            TeamEvent::from_body(&EventBody::UserMessage(crate::event::UserMessageData::new(
                "hi"
            ))),
            None
        );
    }

    /// A step of a run the proptest below drives: the events a dispatcher would write.
    #[derive(Debug, Clone)]
    enum Step {
        Start(usize),
        Finish(usize, TurnOutcome),
        Propose(usize, Vec<usize>),
        Decide(u8),
        Add(usize),
        Remove(usize),
        Checkpoint(usize),
        Cap(Vec<usize>),
        FanIn(usize),
    }

    const NAMES: [&str; 5] = ["lead", "a", "b", "c", "d"];

    fn step() -> impl Strategy<Value = Step> {
        let who = 0..NAMES.len();
        let outcome = prop_oneof![
            Just(TurnOutcome::Completed),
            Just(TurnOutcome::Failed),
            Just(TurnOutcome::Stopped)
        ];
        prop_oneof![
            who.clone().prop_map(Step::Start),
            (who.clone(), outcome).prop_map(|(w, o)| Step::Finish(w, o)),
            (who.clone(), prop::collection::vec(who.clone(), 1..4))
                .prop_map(|(w, to)| Step::Propose(w, to)),
            (0u8..6).prop_map(Step::Decide),
            who.clone().prop_map(Step::Add),
            who.clone().prop_map(Step::Remove),
            who.clone().prop_map(Step::Checkpoint),
            prop::collection::vec(who.clone(), 1..3).prop_map(Step::Cap),
            who.prop_map(Step::FanIn),
        ]
    }

    fn to_event(step: &Step) -> TeamEvent {
        let n = |i: &usize| name(NAMES[*i]);
        match step {
            Step::Start(w) => TeamEvent::TurnStarted { member: n(w) },
            Step::Finish(w, outcome) => TeamEvent::TurnFinished {
                member: n(w),
                outcome: *outcome,
            },
            Step::Propose(w, to) => TeamEvent::HandoffProposed {
                from: n(w),
                to: to.iter().map(n).collect(),
            },
            Step::Decide(k) => TeamEvent::HandoffDecided {
                decision: match k {
                    0 => HandoffDecision::Approve,
                    1 => HandoffDecision::Edit { note: "n".into() },
                    2 => HandoffDecision::Redirect {
                        to: vec![name("a")],
                    },
                    3 => HandoffDecision::Stop,
                    4 => HandoffDecision::Auto,
                    _ => HandoffDecision::Expired,
                },
            },
            Step::Add(w) => TeamEvent::MemberAdded {
                member: member(NAMES[*w]),
            },
            Step::Remove(w) => TeamEvent::MemberRemoved { name: n(w) },
            Step::Checkpoint(w) => TeamEvent::Checkpoint {
                member: n(w),
                reason: "why".into(),
            },
            Step::Cap(to) => TeamEvent::Capped {
                refused: to.iter().map(n).collect(),
            },
            Step::FanIn(w) => TeamEvent::FanIn { member: n(w) },
        }
    }

    #[test]
    fn a_log_without_a_formed_team_is_refused() {
        assert_eq!(
            TeamLedger::replay_log(&[]).unwrap_err(),
            TeamRefusal::NotFormed
        );
        let only = [event(
            1,
            TeamEvent::TurnStarted { member: name("a") }.into_body(),
        )];
        assert_eq!(
            TeamLedger::replay_log(&only).unwrap_err(),
            TeamRefusal::NotFormed
        );
    }

    proptest! {
        /// Whatever the team did, the ledger rebuilt from the events it wrote, through the log's
        /// own encoding and with other kinds between them, is the ledger that wrote them.
        #[test]
        fn a_replay_of_the_log_equals_the_ledger_that_wrote_it(
            steps in prop::collection::vec(step(), 0..60)
        ) {
            let formed = TeamEvent::Formed {
                lead: name("lead"),
                members: vec![member("lead"), member("a"), member("b")],
            };
            let TeamEvent::Formed { lead, members } = formed.clone() else { unreachable!() };
            let mut live = TeamLedger::formed(lead, members, None).unwrap();
            let mut log = vec![event(1, formed.into_body())];
            for (seq, step) in (2..).zip(&steps) {
                let team = to_event(step);
                live.apply(team.clone());
                log.push(event(seq, team.into_body()));
                // A kind of the log that is not the team's, between two that are.
                log.push(event(seq + 1_000, EventBody::UserMessage(
                    crate::event::UserMessageData::new("between"),
                )));
            }
            // Through the wire and back, as a store reads it.
            let json = serde_json::to_string(&log).unwrap();
            let read: Vec<Event> = serde_json::from_str(&json).unwrap();
            let replayed = TeamLedger::replay_log(&read).unwrap();
            prop_assert_eq!(replayed, live);
        }
    }
}
