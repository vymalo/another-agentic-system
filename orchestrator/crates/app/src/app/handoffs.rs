//! The person answers a team's hand-off (ADR 0074 decision 10, amended 2026-12-12): `decideHandoff`.
//!
//! # Who may
//!
//! **The thread's owner**, and nobody else: the thread is read for writing (`thread.write` over a
//! thread that is the person's own, ADR 0039), so another person's thread, a shared reader's
//! included, is a 404 and not a 403. A hand-off is the owner's to approve because it spends their
//! tokens and their access tier. In a chat of a shared project it is **the person whose question the team answers**
//! (ADR 0139): 403 for the others, and 409 while the project is paused, unless the answer is to stop.
//!
//! # The order of the checks
//!
//! The thread (404), whether it is a team's (422 `not_team_thread`), then the ledger the log gives:
//! whether a hand-off waits (409 `no_pending_handoff`) and is the number the person answered (409
//! `stale_handoff`), then the answer itself (400, or 422 `bad_redirect`). Nothing is written for a
//! refusal. The answer is written with the idempotency key `handoff-decided:<n>`, so a second answer
//! to one hand-off, and a timer that decided it first, are a `stale_handoff` as well.
//!
//! The text of a note is never logged here, and the number is the only thing the metric of a
//! refusal could name.

use orch_core::{
    EventKind, HandoffDecision, Input, MemberName, Pending, TeamEvent, TeamLedger, TeamRefusal,
    ThreadId, Timer,
};
use orch_ports::{InboxLease, Ports, ThreadStore};

use super::team_turns::Settle;
use super::{App, ApplyOutcome};
use crate::{AppError, Requester};

/// The kinds of a team's log, the ten the ledger folds.
const TEAM_KINDS: [EventKind; 10] = [
    EventKind::TeamFormed,
    EventKind::TeamMemberAdded,
    EventKind::TeamMemberRemoved,
    EventKind::TurnStarted,
    EventKind::TurnFinished,
    EventKind::HandoffProposed,
    EventKind::HandoffDecided,
    EventKind::FanIn,
    EventKind::TeamCapped,
    EventKind::TeamCheckpoint,
];

/// How many times a write that holds only if the thread has not moved is tried again.
pub(super) const ATTEMPTS: usize = 16;

/// How many events one read of a kind takes.
const PAGE: u32 = 500;

/// What a person's answer to a hand-off did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffAnswered {
    /// The number of the hand-off.
    pub proposal: u32,
    /// What was written: the person's decision as the ledger took it.
    pub decision: HandoffDecision,
    /// The members the hand-off goes to now: the proposal's, or the redirect's; none for a stop.
    pub to: Vec<MemberName>,
    /// Whether the answer ran into the cap, and the floor is the person's (`team_capped` follows).
    pub capped: bool,
}

impl<P: Ports> App<P> {
    /// The person approves, edits, redirects or stops the hand-off numbered `proposal` of the team
    /// thread `thread`. See the module's notes for the order of the checks.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not the person's, [`AppError::Forbidden`] without
    /// `thread.write`, [`AppError::Block`] for a blocked person who does not stop it, [`AppError::Arrangement`] `not_team_thread` and `bad_redirect`,
    /// [`AppError::Blocked`] `no_pending_handoff` and `stale_handoff`, [`AppError::Invalid`] for an
    /// answer a person cannot give or a note that is blank or over 8 KiB.
    pub async fn decide_handoff(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        proposal: u32,
        decision: HandoffDecision,
    ) -> Result<HandoffAnswered, AppError> {
        let access = self.access(who);
        for _ in 0..ATTEMPTS {
            // what sends the hand-off on starts an agent's work; a blocked person may still stop it
            let goes_on = !matches!(decision, HandoffDecision::Stop);
            let (record, user) = self.answerable(who, thread, goes_on).await?;
            if goes_on {
                self.check_block(&access, who).await?;
            }
            // The version is read before the log: the write below holds only if nobody committed
            // since, so a message of the person that raced this answer is never missed.
            let seen = record.version;
            let log = self.team_log(thread, true).await?;
            // A person's message ends a hand-off that waits (decision 4); the replay folds each
            // `user_message` so, and says `no_pending_handoff` for it.
            let ledger =
                TeamLedger::replay_for_writing(&log, self.cfg.teams.approval_expiry_seconds)
                    .map_err(|e| match e {
                        TeamRefusal::NotFormed => AppError::arrangement("not_team_thread"),
                        other => {
                            AppError::internal(format!("a team's log does not replay: {other}"))
                        }
                    })?;
            let to = match (ledger.pending(), &decision) {
                (Some(Pending::Handoff { .. }), HandoffDecision::Redirect { to: other }) => {
                    other.clone()
                }
                (Some(Pending::Handoff { .. }), HandoffDecision::Stop) => Vec::new(),
                (Some(Pending::Handoff { to, .. }), _) => to.clone(),
                _ => Vec::new(),
            };
            // the decision and, when it sends the hand-off on, the turns it starts: one commit
            let written = ledger
                .decide_and_route(proposal, decision.clone())
                .map_err(refused)?;
            let capped = written
                .iter()
                .any(|e| matches!(e, TeamEvent::Capped { .. }));
            let input = Input::TeamDecided {
                user,
                events: written,
            };
            let key = format!("handoff-decided:{proposal}");
            match self.apply_unmoved(thread, seen, input, key, None).await? {
                None => continue,
                Some(ApplyOutcome::Applied { .. }) => {}
                // somebody answered, or a timer decided, between the replay and the write
                Some(ApplyOutcome::Duplicate) => {
                    return Err(AppError::blocked(
                        "stale_handoff",
                        "that hand-off was answered already",
                    ));
                }
                Some(ApplyOutcome::Fenced) => {
                    return Err(AppError::internal(
                        "a commit without a lease was reported as fenced",
                    ));
                }
            }
            // the number and how it ended: never a note, which is the member's or the person's text
            tracing::info!(
                thread = %thread,
                proposal,
                capped,
                "a person answered a team's hand-off"
            );
            // a hand-off that went nowhere gives the floor back: the thread is settled, with a note
            // (the owner's decision of 2026-12-13); one that went on starts turns, and nothing is
            // settled while they run
            let how = match (&decision, capped) {
                (_, true) => Some(Settle::Capped),
                (HandoffDecision::Stop, false) => Some(Settle::Stopped),
                _ => None,
            };
            if let Some(how) = how {
                self.settle_after(thread, how, format!("hand-off:{proposal}"))
                    .await;
            }
            return Ok(HandoffAnswered {
                proposal,
                decision,
                to: if capped { Vec::new() } else { to },
                capped,
            });
        }
        Err(AppError::Contended)
    }

    /// A timer of a hand-off fired (`Timer::HandoffAuto`, `Timer::HandoffExpiry`): decides the
    /// hand-off if the log says it still waits, and does nothing otherwise.
    ///
    /// The timer is only a wake-up: it holds a proposal number and no state. The ledger is
    /// replayed from the log, as the person's answer is, and `TeamLedger::due` says whether that
    /// proposal still waits. A hand-off the person answered, that expired, that a message of the
    /// person ended, or that a later proposal replaced is stale: the row is completed and nothing
    /// is written. Otherwise the system writes `handoff_decided{auto}` or `{expired}` under the key
    /// `handoff-decided:<n>`, the key of the person's answer, so a timer, a second timer, a
    /// replica that fires the same row, and a person racing them write once, and the one that
    /// lost finds its key taken and completes its row. A restart loses nothing: the row is in the
    /// inbox, and a row that was applied already replays to a stale timer.
    ///
    /// A decision of `auto` also writes the `turn_started` of the members it goes to, in the same
    /// commit, and the write holds only if the thread has not moved since the log was read: a message
    /// of the person that raced the timer is seen on the next read, and the decision is not written
    /// over it. An expiry routes nothing and leaves the thread blocked for the person.
    pub(crate) async fn fire_handoff_timer(
        &self,
        thread: ThreadId,
        timer: Timer,
        lease: &InboxLease,
    ) -> Result<super::ApplyOutcome, AppError> {
        for _ in 0..ATTEMPTS {
            let Some(record) = self.ports.store().get_thread(None, thread).await? else {
                // a deleted thread: the inbox worker handles the `NotFound`
                return self
                    .apply_from_inbox(thread, Input::TimerFired(timer), lease)
                    .await;
            };
            let seen = record.version;
            let log = self.team_log(thread, true).await?;
            let due = match TeamLedger::replay_for_writing(
                &log,
                self.cfg.teams.approval_expiry_seconds,
            ) {
                Ok(ledger) => ledger
                    .due_and_route(timer)
                    .map(|events| (ledger.proposal(), events)),
                // not a team's thread, or one that was deleted: the timer is stale
                Err(TeamRefusal::NotFormed) => None,
                Err(other) => {
                    return Err(AppError::internal(format!(
                        "a team's log does not replay: {other}"
                    )));
                }
            };
            let Some((proposal, events)) = due else {
                // stale: the core folds a hand-off timer to nothing, and the row is completed.
                return self
                    .apply_from_inbox(thread, Input::TimerFired(timer), lease)
                    .await;
            };
            let how = match events.first() {
                Some(TeamEvent::HandoffDecided {
                    decision: HandoffDecision::Expired,
                }) => "expired",
                _ => "auto",
            };
            let key = format!("handoff-decided:{proposal}");
            // the write holds only if nobody committed since the log was read
            let outcome = match self
                .apply_unmoved(thread, seen, Input::TeamTimed { events }, key, Some(lease))
                .await?
            {
                None => continue,
                Some(outcome) => outcome,
            };
            // the number and how it ended: never a note, which is the member's or the person's text
            tracing::info!(
                thread = %thread,
                proposal,
                how,
                repeat = matches!(outcome, super::ApplyOutcome::Duplicate),
                "a timer decided a team's hand-off"
            );
            // an expiry gives the floor back to the person: the thread is settled, with a note
            if how == "expired" {
                self.settle_after(thread, Settle::Expired, format!("hand-off:{proposal}"))
                    .await;
            }
            return Ok(outcome);
        }
        Err(AppError::Contended)
    }

    /// The events of `thread`'s log a team is folded from, in order of `seq`: one indexed read of
    /// each of the ten team kinds, and of `user_message` when `with_messages` (the person's
    /// message starts the count again, so the writer reads it), with `message_waited` where there are
    /// shared projects: a message that waits in a chat there is the person's at its turn.
    pub(super) async fn team_log(
        &self,
        thread: ThreadId,
        with_messages: bool,
    ) -> Result<Vec<orch_core::Event>, AppError> {
        let store = self.ports.store();
        let mut found: Vec<orch_core::Event> = Vec::new();
        let messages = with_messages.then_some(EventKind::UserMessage);
        let waited = (with_messages && self.has_projects()).then_some(EventKind::MessageWaited);
        for kind in TEAM_KINDS.into_iter().chain(messages).chain(waited) {
            let mut after = 0;
            loop {
                let page = store.list_events_of_kind(thread, kind, after, PAGE).await?;
                let full = page.len() == PAGE as usize;
                if let Some(last) = page.last() {
                    after = last.seq;
                }
                found.extend(page);
                if !full {
                    break;
                }
            }
        }
        found.sort_by_key(|e| e.seq);
        Ok(found)
    }
}

/// What a person is told for an answer the ledger did not take.
fn refused(refusal: orch_core::DecideRefusal) -> AppError {
    use orch_core::DecideRefusal as R;
    match refusal {
        R::NothingPending => AppError::blocked(
            "no_pending_handoff",
            "no hand-off waits for an answer: it was answered, it expired, or you wrote to the team",
        ),
        R::Stale { .. } => AppError::blocked(
            "stale_handoff",
            "that is not the hand-off that waits: read the thread again",
        ),
        R::BadRedirect => AppError::arrangement("bad_redirect"),
        R::NotAPersonDecision | R::BlankNote | R::NoteTooLong(_) => {
            AppError::Invalid(refusal.to_string())
        }
    }
}
