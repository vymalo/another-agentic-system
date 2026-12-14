//! The checkpoints of a team (ADR 0074 decision 11, amended 2026-12-13): a member asks for one
//! while its turn runs, and the person answers it.
//!
//! # Who may
//!
//! **Asking** is the member's agent, through the `checkpoint` thread tool: the call carries the
//! token of one turn, so it can ask for the thread of that token and nothing else. **Answering** is
//! the thread's owner and nobody else, as for a hand-off: the thread is read for writing
//! (`thread.write` over a thread that is the person's own, ADR 0039), so another person's thread,
//! a shared reader's included, is a 404 and not a 403.
//!
//! # The order of the checks (an answer)
//!
//! The thread (404), whether it is a team's (422 `not_team_thread`), then the ledger the log
//! gives: whether a checkpoint waits (409 `no_pending_checkpoint`) and is the number the person
//! answered (409 `stale_checkpoint`). Nothing is written for a refusal. The answer is written with
//! the key `checkpoint-decided:<n>`, so a second answer is a `stale_checkpoint` as well. An answer
//! starts no turn and carries no tier.
//!
//! The reason of a checkpoint is the member's text. It is never logged here, and never echoed in a
//! refusal.

use orch_core::{
    AgentId, CheckpointAskRefusal, CheckpointDecision, CheckpointRefusal, Input, MemberName,
    TeamLedger, TeamRefusal, ThreadId,
};
use orch_ports::{Ports, ThreadStore};

use super::team_turns::Settle;
use super::{App, ApplyOutcome};
use crate::{AppError, Requester};

/// The longest message id the key takes.
const MAX_MESSAGE_ID_BYTES: usize = 128;

/// What a person's answer to a checkpoint did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointAnswered {
    /// The number of the checkpoint.
    pub checkpoint: u32,
    /// What was written.
    pub decision: CheckpointDecision,
}

/// What a member's request for a checkpoint did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointAsked {
    /// The member whose turn asked.
    pub member: MemberName,
    /// The number of the checkpoint, from 1. A repeat of the same call answers the same number.
    pub checkpoint: u32,
}

impl<P: Ports> App<P> {
    /// The person continues the checkpoint numbered `checkpoint` of the team thread `thread`. See
    /// the module's notes for the order of the checks.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not the person's, [`AppError::Forbidden`]
    /// without `thread.write`, [`AppError::Arrangement`] `not_team_thread`,
    /// [`AppError::Blocked`] `no_pending_checkpoint` and `stale_checkpoint`.
    pub async fn decide_checkpoint(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        checkpoint: u32,
        decision: CheckpointDecision,
    ) -> Result<CheckpointAnswered, AppError> {
        for _ in 0..super::handoffs::ATTEMPTS {
            let record = self.writable_thread(&self.access(who), thread).await?;
            // `for_writing` is the owner's scope; this says it again where the rule is stated.
            if &record.owner != who.user() {
                return Err(AppError::NotFound);
            }
            // The version is read before the log: the write below holds only if nobody committed
            // since, so a message of the person that raced this answer is never missed.
            let seen = record.version;
            let log = self.team_log(thread, true).await?;
            let ledger =
                TeamLedger::replay_for_writing(&log, self.cfg.teams.approval_expiry_seconds)
                    .map_err(|e| match e {
                        TeamRefusal::NotFormed => AppError::arrangement("not_team_thread"),
                        other => {
                            AppError::internal(format!("a team's log does not replay: {other}"))
                        }
                    })?;
            let events = ledger
                .decide_checkpoint(checkpoint, decision)
                .map_err(refused)?;
            let input = Input::TeamDecided {
                user: who.user().clone(),
                events,
            };
            let key = format!("checkpoint-decided:{checkpoint}");
            match self.apply_unmoved(thread, seen, input, key, None).await? {
                None => continue,
                Some(ApplyOutcome::Applied { .. }) => {}
                // somebody answered between the replay and the write
                Some(ApplyOutcome::Duplicate) => {
                    return Err(AppError::blocked(
                        "stale_checkpoint",
                        "that checkpoint was answered already",
                    ));
                }
                Some(ApplyOutcome::Fenced) => {
                    return Err(AppError::internal(
                        "a commit without a lease was reported as fenced",
                    ));
                }
            }
            // the number only: never the reason, which is the member's text
            tracing::info!(thread = %thread, checkpoint, "a person continued a team's checkpoint");
            // the pause ended and starts no turn: the floor is the person's, and the thread is
            // settled with a note (the owner's decision of 2026-12-13)
            self.settle_after(
                thread,
                Settle::Continued,
                format!("checkpoint:{checkpoint}"),
            )
            .await;
            return Ok(CheckpointAnswered {
                checkpoint,
                decision,
            });
        }
        Err(AppError::Contended)
    }

    /// Whether the `checkpoint` tool is offered to `agent` on `thread`: the thread is a team's and
    /// exactly one member of that agent has a turn running that is not inside a fan-out. One
    /// indexed read answers a thread that is no team's; the log is replayed only for a team's.
    ///
    /// # Errors
    /// The store's: a caller that cannot tell leaves the tool out of its list.
    pub async fn checkpoint_offered(
        &self,
        thread: ThreadId,
        agent: &AgentId,
    ) -> Result<bool, AppError> {
        let formed = self
            .ports
            .store()
            .list_events_of_kind(thread, orch_core::EventKind::TeamFormed, 0, 1)
            .await?;
        if formed.is_empty() {
            return Ok(false);
        }
        let log = self.team_log(thread, true).await?;
        let Ok(ledger) =
            TeamLedger::replay_for_writing(&log, self.cfg.teams.approval_expiry_seconds)
        else {
            return Ok(false);
        };
        let mut running = ledger
            .members()
            .iter()
            .filter(|m| &m.agent == agent && ledger.running().contains(&m.name));
        Ok(matches!(
            (running.next(), running.next()),
            (Some(member), None) if !ledger.is_fanned_out(&member.name)
        ))
    }

    /// The member of `thread` that `agent` runs asks for a checkpoint with the `checkpoint` tool
    /// while its turn `message_id` runs: one `team_checkpoint` event, by the member's agent, under
    /// the key `team-checkpoint:<member>:<message_id>`, so the same call twice is one checkpoint.
    /// The turn goes on; its end blocks the thread, and the ledger holds the pause meanwhile.
    ///
    /// The caller is the thread-tools endpoint, which verified the token: there is no requester,
    /// and the agent can ask only for the thread its token names. The agent names no member. The
    /// member is the one running turn of that agent, so an agent that runs two members at once is
    /// refused (`member_ambiguous`) rather than guessed.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not there, [`AppError::Arrangement`]
    /// `not_team_thread`, [`AppError::Blocked`] `turn_not_running` (no member of this agent runs
    /// a turn), `member_ambiguous` and `member_in_fan_out` (a member inside a fan-out does not
    /// pause the team), [`AppError::Invalid`] for a blank reason or a message id that is empty,
    /// too long or has a control character.
    pub async fn ask_checkpoint(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        message_id: &str,
        reason: &str,
    ) -> Result<CheckpointAsked, AppError> {
        if message_id.is_empty()
            || message_id.len() > MAX_MESSAGE_ID_BYTES
            || message_id.chars().any(char::is_control)
        {
            return Err(AppError::Invalid(
                "a turn id is 1 to 128 plain characters".into(),
            ));
        }
        if reason.trim().is_empty() {
            return Err(AppError::Invalid("a checkpoint has a reason".into()));
        }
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
            let mut running = ledger
                .members()
                .iter()
                .filter(|m| &m.agent == agent && ledger.running().contains(&m.name))
                .map(|m| m.name.clone());
            let (Some(member), None) = (running.next(), running.next()) else {
                let none = ledger
                    .members()
                    .iter()
                    .all(|m| &m.agent != agent || !ledger.running().contains(&m.name));
                return Err(if none {
                    AppError::blocked(
                        "turn_not_running",
                        "no member of this agent has a turn running",
                    )
                } else {
                    AppError::blocked(
                        "member_ambiguous",
                        "this agent runs two members at once; one of them asks",
                    )
                });
            };
            let written = ledger
                .ask_checkpoint(&member, reason)
                .map_err(|e| match e {
                    CheckpointAskRefusal::NotAMember | CheckpointAskRefusal::NotRunning => {
                        AppError::blocked("turn_not_running", "that member has no turn running")
                    }
                    CheckpointAskRefusal::FannedOut => AppError::blocked(
                        "member_in_fan_out",
                        "a member inside a fan-out does not pause the team: say it in your result",
                    ),
                    CheckpointAskRefusal::BlankReason => {
                        AppError::Invalid("a checkpoint has a reason".into())
                    }
                })?;
            let number = ledger.checkpoint();
            let input = Input::TeamCheckpointAsked {
                events: vec![written],
            };
            let key = format!("team-checkpoint:{member}:{message_id}");
            match self.apply_unmoved(thread, seen, input, key, None).await? {
                None => continue,
                Some(ApplyOutcome::Applied { .. }) => {
                    // names and numbers only: never the reason, which is the member's text
                    tracing::info!(
                        thread = %thread,
                        member = %member,
                        checkpoint = number,
                        "a team member asked for a checkpoint"
                    );
                    return Ok(CheckpointAsked {
                        member,
                        checkpoint: number,
                    });
                }
                // the same call again: the checkpoint it made stays the one it made
                Some(ApplyOutcome::Duplicate) => {
                    let checkpoint = log
                        .iter()
                        .rev()
                        .find_map(|e| match &e.body {
                            orch_core::EventBody::TeamCheckpoint(d)
                                if d.decision.is_none() && d.member == member =>
                            {
                                Some(d.checkpoint)
                            }
                            _ => None,
                        })
                        .unwrap_or(number);
                    return Ok(CheckpointAsked { member, checkpoint });
                }
                Some(ApplyOutcome::Fenced) => {
                    return Err(AppError::internal(
                        "a commit without a lease was reported as fenced",
                    ));
                }
            }
        }
        Err(AppError::Contended)
    }
}

/// What a person is told for an answer the ledger did not take.
fn refused(refusal: CheckpointRefusal) -> AppError {
    match refusal {
        CheckpointRefusal::NothingPending => AppError::blocked(
            "no_pending_checkpoint",
            "no checkpoint waits for an answer: it was answered, something replaced it, or you wrote to the team",
        ),
        CheckpointRefusal::Stale { .. } => AppError::blocked(
            "stale_checkpoint",
            "that is not the checkpoint that waits: read the thread again",
        ),
    }
}
