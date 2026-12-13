//! The end of a team member's turn is written (ADR 0074, amended 2026-12-13): the writer of
//! `handoff_proposed`, and of the results of a fan-out.
//!
//! The caller is the orchestrator's own dispatcher, never a person: there is no requester, and no
//! route serves this. The checks are the ledger's, which the thread's log gives: the thread is a
//! team's, the member is one, and its turn runs. The events are written in **one commit** under
//! the key `team-turn:<member>:<turn>`, so a repeat, and two calls at once, write once. A member's
//! hand-off carries no tier: the input has no field for one.
//!
//! What routes is written in the same commit: under `auto` the `turn_started` of the members the
//! hand-off goes to, and, when the last member of a fan-out ends, the `fan_in` of the member that
//! fanned out. The turns themselves are started by the dispatcher, which asks
//! [`App::routed_team_turns`]; the command the ledger asked for is handed back with the fate.

use orch_core::{
    HandoffFate, Input, RoutedTurn, TeamCommand, TeamLedger, TeamRefusal, ThreadId, TurnEnd,
    TurnRefusal, routed_turns,
};
use orch_ports::{Ports, ThreadStore};

use super::{App, ApplyOutcome};
use crate::AppError;

/// The longest turn id the key takes.
const MAX_TURN_ID_BYTES: usize = 128;

/// What the writer wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamTurnWritten {
    /// What became of the hand-off the turn ended with.
    pub fate: HandoffFate,
    /// What the fold asks of the caller: arm the timers, route, or fan in.
    pub command: Option<TeamCommand>,
    /// Whether a hand-off or a checkpoint now waits for the person.
    pub waits: bool,
    /// The number of the checkpoint left waiting, if one is.
    pub checkpoint: Option<u32>,
}

impl<P: Ports> App<P> {
    /// Writes the end of `end.member`'s turn `turn` in the team thread `thread`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not there, [`AppError::Arrangement`]
    /// `not_team_thread` and `not_team_member`, [`AppError::Blocked`] `turn_not_running` (the turn
    /// is over, or was written already), [`AppError::Invalid`] for a turn id that is empty, too
    /// long or has a control character.
    pub async fn end_team_turn(
        &self,
        thread: ThreadId,
        turn: &str,
        end: TurnEnd,
    ) -> Result<TeamTurnWritten, AppError> {
        if turn.is_empty() || turn.len() > MAX_TURN_ID_BYTES || turn.chars().any(char::is_control) {
            return Err(AppError::Invalid(
                "a turn id is 1 to 128 plain characters".into(),
            ));
        }
        // The thread must exist; the dispatcher, not a person, is the caller.
        self.ports
            .store()
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        let member = end.member.clone();
        // The write holds only if nobody committed since the log was read: two members that end
        // at once each see the other's `turn_finished`, so exactly one writes the `fan_in`, and a
        // message of the person that came first is never routed over.
        let mut written = None;
        for _ in 0..super::handoffs::ATTEMPTS {
            let record = self
                .ports
                .store()
                .get_thread(None, thread)
                .await?
                .ok_or(AppError::NotFound)?;
            let seen = record.version;
            let log = self.team_log(thread, true).await?;
            let mut ledger =
                TeamLedger::replay_for_writing(&log, orch_core::DEFAULT_APPROVAL_EXPIRY_SECONDS)
                    .map_err(|e| match e {
                        TeamRefusal::NotFormed => AppError::arrangement("not_team_thread"),
                        other => {
                            AppError::internal(format!("a team's log does not replay: {other}"))
                        }
                    })?;
            let turn_written = ledger.end_turn(end.clone()).map_err(|e| match e {
                TurnRefusal::NotAMember => AppError::arrangement("not_team_member"),
                TurnRefusal::NotRunning => AppError::blocked(
                    "turn_not_running",
                    "that member has no turn running: it ended, or it was written already",
                ),
            })?;
            let input = Input::TeamTurnEnded {
                events: turn_written.events.clone(),
                waits: turn_written.waits,
            };
            let key = format!("team-turn:{member}:{turn}");
            match self.apply_unmoved(thread, seen, input, key, None).await? {
                None => continue,
                Some(ApplyOutcome::Applied { .. }) => {
                    written = Some(turn_written);
                    break;
                }
                Some(ApplyOutcome::Duplicate) => {
                    return Err(AppError::blocked(
                        "turn_not_running",
                        "that turn was written already",
                    ));
                }
                Some(ApplyOutcome::Fenced) => {
                    return Err(AppError::internal(
                        "a commit without a lease was reported as fenced",
                    ));
                }
            }
        }
        let written = written.ok_or(AppError::Contended)?;
        // names and numbers only: never a note or a result, which are members' text
        tracing::info!(
            thread = %thread,
            member = %member,
            waits = written.waits,
            "a team member's turn was written"
        );
        Ok(TeamTurnWritten {
            fate: written.fate,
            command: written.command,
            waits: written.waits,
            checkpoint: written.checkpoint,
        })
    }

    /// The turns the log says were routed and have not ended, each with what its member is told:
    /// the note of the hand-off that went to it (the person's edit, else the member's), or the
    /// results of the fan-out it started. The dispatcher starts these turns; nothing here does.
    ///
    /// It reads the log of `thread` and nothing else, so a member is told only what was written for
    /// it in this conversation. A turn carries no tier: the member runs at the thread's own.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not there, [`AppError::Arrangement`]
    /// `not_team_thread` for one without a team.
    pub async fn routed_team_turns(&self, thread: ThreadId) -> Result<Vec<RoutedTurn>, AppError> {
        self.ports
            .store()
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        let log = self.team_log(thread, true).await?;
        routed_turns(&log, orch_core::DEFAULT_APPROVAL_EXPIRY_SECONDS).map_err(|e| match e {
            TeamRefusal::NotFormed => AppError::arrangement("not_team_thread"),
            other => AppError::internal(format!("a team's log does not replay: {other}")),
        })
    }
}
