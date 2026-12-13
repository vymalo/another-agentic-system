//! The end of a team member's turn is written (ADR 0074, amended 2026-12-13): the writer of
//! `handoff_proposed`, and of the results of a fan-out.
//!
//! The caller is the orchestrator's own dispatcher, never a person: there is no requester, and no
//! route serves this. The checks are the ledger's, which the thread's log gives: the thread is a
//! team's, the member is one, and its turn runs. The events are written in **one commit** under
//! the key `team-turn:<member>:<turn>`, so a repeat, and two calls at once, write once. A member's
//! hand-off carries no tier: the input has no field for one.
//!
//! Nothing here routes: no turn starts, no timer is armed and no `fan_in` is written. The command
//! the ledger asked for is handed back for the slices that do.

use orch_core::{
    HandoffFate, Input, TeamCommand, TeamLedger, TeamRefusal, ThreadId, TurnEnd, TurnRefusal,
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
    /// Whether a hand-off now waits for the person.
    pub waits: bool,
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
        let log = self.team_log(thread, true).await?;
        let mut ledger =
            TeamLedger::replay_for_writing(&log, orch_core::DEFAULT_APPROVAL_EXPIRY_SECONDS)
                .map_err(|e| match e {
                    TeamRefusal::NotFormed => AppError::arrangement("not_team_thread"),
                    other => AppError::internal(format!("a team's log does not replay: {other}")),
                })?;
        let member = end.member.clone();
        let written = ledger.end_turn(end).map_err(|e| match e {
            TurnRefusal::NotAMember => AppError::arrangement("not_team_member"),
            TurnRefusal::NotRunning => AppError::blocked(
                "turn_not_running",
                "that member has no turn running: it ended, or it was written already",
            ),
        })?;
        let input = Input::TeamTurnEnded {
            events: written.events,
            waits: written.waits,
        };
        let key = format!("team-turn:{member}:{turn}");
        match self.apply(thread, input, Some(key), None, None).await? {
            ApplyOutcome::Applied { .. } => {}
            ApplyOutcome::Duplicate => {
                return Err(AppError::blocked(
                    "turn_not_running",
                    "that turn was written already",
                ));
            }
            ApplyOutcome::Fenced => {
                return Err(AppError::internal(
                    "a commit without a lease was reported as fenced",
                ));
            }
        }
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
        })
    }
}
