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
    AgentTaskState, AgentUpdate, HandoffFate, Input, MemberName, RoutedTurn, TeamCommand,
    TeamLedger, TeamRefusal, ThreadId, TransitionError, TurnEnd, TurnRefusal, routed_turns,
};
use orch_ports::{Lease, Ports, ThreadStore};

use super::{App, ApplyOutcome};
use crate::AppError;

/// The longest turn id the key takes.
const MAX_TURN_ID_BYTES: usize = 128;

/// What a deployment says of its teams (`teams` of the configuration, ADR 0074).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamSettings {
    /// How long a hand-off waits for the person before it expires and the floor goes back to them
    /// (`teams.approvalExpiry`), in seconds, 60 to 86400 (the configuration checks it). Default 1800.
    pub approval_expiry_seconds: u32,
}

impl Default for TeamSettings {
    fn default() -> Self {
        TeamSettings {
            approval_expiry_seconds: orch_core::DEFAULT_APPROVAL_EXPIRY_SECONDS,
        }
    }
}

/// Why a thread is settled: the floor goes back to the person (ADR 0074 decision 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Settle {
    /// The last turn ended and nothing is routed, proposed or paused: the work is over.
    Finished,
    /// The last turn failed and nothing else runs.
    Failed,
    /// The person refused a hand-off.
    Stopped,
    /// A hand-off was not answered in time.
    Expired,
    /// The person continued a checkpoint.
    Continued,
    /// A hand-off went over the cap: nothing was sent.
    Capped,
}

impl Settle {
    /// Whether the thread rests as `idle` (ADR 0074, amended 2026-12-15) and not as a job that
    /// ended: the person stopped the team, a hand-off expired or went over the cap, or a
    /// checkpoint was continued. The work did not end, and the person's next message resumes it. The
    /// person gets a push, and the core runs the gate instead of resting when the job pushed work.
    fn rests(self) -> bool {
        match self {
            Settle::Stopped | Settle::Expired | Settle::Continued | Settle::Capped => true,
            Settle::Finished | Settle::Failed => false,
        }
    }

    /// The state the thread's job ends in when it is not [`rests`](Self::rests).
    fn state(self) -> AgentTaskState {
        match self {
            Settle::Failed => AgentTaskState::Failed,
            Settle::Finished
            | Settle::Stopped
            | Settle::Expired
            | Settle::Continued
            | Settle::Capped => AgentTaskState::Completed,
        }
    }

    /// What the thread says of how it ended: plain words of the orchestrator, never a member's.
    /// `None` for the end of the work itself, which the last message already says.
    fn note(self) -> Option<&'static str> {
        match self {
            Settle::Finished => None,
            Settle::Failed => Some("A member of the team failed, and no other turn is running."),
            Settle::Stopped => {
                Some("You stopped the hand-off, so the team is idle. The floor is yours.")
            }
            Settle::Expired => Some(
                "The hand-off was not answered in time, so the team is idle. The floor is yours.",
            ),
            Settle::Continued => {
                Some("You continued the checkpoint, so the team is idle. The floor is yours.")
            }
            Settle::Capped => Some(
                "The hand-off went over the team's limit, so nothing was sent and the team is idle. The floor is yours.",
            ),
        }
    }
}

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
    /// Whether the team is idle after the turn: nothing runs, nothing is routed and nothing waits
    /// for the person. The caller then settles the thread ([`App::settle_team`]).
    pub idle: bool,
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
        let mut idle = false;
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
                TeamLedger::replay_for_writing(&log, self.cfg.teams.approval_expiry_seconds)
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
                    idle = ledger.is_idle();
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
            idle,
        })
    }

    /// Whether `thread` is a team's: one indexed read of its `team_formed`.
    ///
    /// # Errors
    /// The store's.
    pub async fn is_team_thread(&self, thread: ThreadId) -> Result<bool, AppError> {
        Ok(!self
            .ports
            .store()
            .list_events_of_kind(thread, orch_core::EventKind::TeamFormed, 0, 1)
            .await?
            .is_empty())
    }

    /// The ledger of the team of `thread`, as the log gives it (a person's message folded).
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not there, [`AppError::Arrangement`]
    /// `not_team_thread` for one without a team.
    pub async fn team_ledger(&self, thread: ThreadId) -> Result<TeamLedger, AppError> {
        self.ports
            .store()
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        let log = self.team_log(thread, true).await?;
        TeamLedger::replay_for_writing(&log, self.cfg.teams.approval_expiry_seconds).map_err(|e| {
            match e {
                TeamRefusal::NotFormed => AppError::arrangement("not_team_thread"),
                other => AppError::internal(format!("a team's log does not replay: {other}")),
            }
        })
    }

    /// The dispatcher began the turn of `member`, whom a person's message went to: writes its
    /// `turn_started` under the claim of the row that carries the message, once (`key`), and the
    /// thread works. A thread that is over takes none ([`ApplyOutcome::Duplicate`] is the repeat).
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Arrangement`] `not_team_thread`, and the transition's
    /// refusal for a thread that is over.
    pub(crate) async fn begin_team_turn(
        &self,
        thread: ThreadId,
        member: MemberName,
        key: String,
        lease: &Lease,
    ) -> Result<ApplyOutcome, AppError> {
        let ledger = self.team_ledger(thread).await?;
        if ledger.member(&member).is_none() {
            return Err(AppError::arrangement("not_team_member"));
        }
        self.apply(
            thread,
            Input::TeamTurnBegan { member },
            Some(key),
            None,
            Some(lease),
        )
        .await
    }

    /// [`settle_team`](Self::settle_team) after a write that already succeeded: a failure is
    /// logged and nothing else, because the decision is written and a second try would be refused
    /// as stale.
    pub(crate) async fn settle_after(&self, thread: ThreadId, how: Settle, key: String) {
        if let Err(e) = self.settle_team(thread, how, key).await {
            tracing::error!(
                thread = %thread,
                error = %orch_core::report(&e),
                "a team's thread could not be settled; the person's next message starts the next job"
            );
        }
    }

    /// Settles the thread of a team whose floor went back to the person (ADR 0074 decision 15,
    /// the owner's decision of 2026-12-13): the thread's job ends with a note that says what
    /// happened, so the thread is not left `blocked` or `working` with nobody to answer. It is
    /// `idle` after a stop, an expired or capped hand-off and a continued checkpoint (the owner's
    /// decision of 2026-12-15), `done` when the work ended and `failed` when the last turn failed. A thread whose team is not idle is left alone: a turn still runs, or something
    /// still waits. A `done` or `failed` thread ends the way an
    /// agent's own completion does, so the gate, the title and the notification of a finished job
    /// are those of any other; an `idle` one gets its own push, and runs the gate when the job pushed
    /// work (the core decides, in `TeamIdle`).
    ///
    /// The write is its own commit under `key`, after the one that put the floor back: a crash
    /// between the two leaves the thread as it was, and the person's next message starts the next
    /// job as it does for any thread.
    ///
    /// # Errors
    /// The store's, and the log's when it does not replay. A thread that is over already, or gone,
    /// is not an error.
    pub(crate) async fn settle_team(
        &self,
        thread: ThreadId,
        how: Settle,
        key: String,
    ) -> Result<(), AppError> {
        let ledger = match self.team_ledger(thread).await {
            Ok(ledger) => ledger,
            Err(AppError::NotFound | AppError::Arrangement { .. }) => return Ok(()),
            Err(e) => return Err(e),
        };
        if !ledger.is_idle() {
            return Ok(());
        }
        let Some(lead) = ledger.member(ledger.lead()) else {
            return Ok(());
        };
        let input = if how.rests() {
            Input::TeamIdle {
                agent: lead.agent.clone(),
                detail: how.note().map(str::to_owned),
            }
        } else {
            Input::Agent {
                agent: lead.agent.clone(),
                revision: None,
                update: AgentUpdate::Status {
                    network_tier: None,
                    state: how.state(),
                    detail: how.note().map(str::to_owned),
                    tier: None,
                },
            }
        };
        match self
            .apply(
                thread,
                input,
                Some(format!("team-settled:{key}")),
                None,
                None,
            )
            .await
        {
            Ok(_) | Err(AppError::NotFound) => Ok(()),
            Err(AppError::Transition(TransitionError::InvalidInState { state, .. })) => {
                tracing::debug!(thread = %thread, ?state, "a team's thread was over already");
                Ok(())
            }
            Err(e) => Err(e),
        }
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
        routed_turns(&log, self.cfg.teams.approval_expiry_seconds).map_err(|e| match e {
            TeamRefusal::NotFormed => AppError::arrangement("not_team_thread"),
            other => AppError::internal(format!("a team's log does not replay: {other}")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stop, an expiry, a cap and a continue rest as `idle`; only the end of the work and a
    /// failed turn end the job (ADR 0074, the owner's decision of 2026-12-15). A new variant must
    /// be placed here: the match has no wildcard.
    #[test]
    fn the_four_floor_returns_rest_and_the_two_ends_do_not() {
        for (how, rests) in [
            (Settle::Finished, false),
            (Settle::Failed, false),
            (Settle::Stopped, true),
            (Settle::Expired, true),
            (Settle::Continued, true),
            (Settle::Capped, true),
        ] {
            assert_eq!(how.rests(), rests, "{how:?}");
        }
    }
}
