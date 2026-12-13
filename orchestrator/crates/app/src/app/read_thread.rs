//! `read_thread`: a member of a team reads what its thread, or a child thread of it, has said (ADR
//! 0074 decision 9, amended 2026-12-13).
//!
//! # Who may read what
//!
//! The call carries the token of one turn, so the thread is the token's, and the agent is the
//! token's. **Reading** is allowed when, in order:
//!
//! 1. the token's thread is a team's (`not_team_thread`),
//! 2. the token's agent runs a member that is **still** on the team (`not_a_member`: a member that
//!    was removed reads nothing more),
//! 3. the thread asked for is the token's own thread or [`read_scope`]'s child of it (`not_readable`
//!    for every other: another person's, a sibling, a parent, a fork, a child of a child, or one
//!    that is not there, all one answer),
//! 4. the thread has at most [`MAX_READ_EVENTS`] events (`thread_too_long`), so that every page of
//!    one read is of the same entries,
//! 5. the cursor is one this thread's entries gave (`bad_cursor`).
//!
//! Nothing is written, no tier is read or given, and the text a call returns is **data that people
//! and agents wrote**: it is never logged here, and a refusal quotes none of it.

use orch_core::{
    AgentId, MAX_READ_EVENTS, ReadInclude, ReadRefusal, StepsCursor, StepsFold, StepsPage,
    TeamLedger, TeamRefusal, ThreadId, page_steps, read_scope,
};
use orch_ports::{Ports, ThreadStore};

use super::App;
use crate::AppError;

/// Events read from the store per page when a read folds the log.
const READ_PAGE: u32 = 500;

/// What one `read_thread` call gives back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadRead {
    /// The thread that was read: the caller's own, or its child.
    pub thread: ThreadId,
    /// The page of steps.
    pub page: StepsPage,
}

impl<P: Ports> App<P> {
    /// Whether `read_thread` is offered to `agent` on `thread`: the thread is a team's and `agent`
    /// runs a member of it that is still there. One indexed read answers a thread that is no
    /// team's.
    ///
    /// # Errors
    /// The store's: a caller that cannot tell leaves the tool out of its list.
    pub async fn read_thread_offered(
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
        match self.team_member_of(thread, agent).await {
            Ok(()) => Ok(true),
            Err(AppError::Blocked { .. } | AppError::Arrangement { .. }) => Ok(false),
            Err(other) => Err(other),
        }
    }

    /// The team of `thread` has a member run by `agent`.
    async fn team_member_of(&self, thread: ThreadId, agent: &AgentId) -> Result<(), AppError> {
        let log = self.team_log(thread, false).await?;
        let ledger =
            TeamLedger::replay_for_writing(&log, orch_core::DEFAULT_APPROVAL_EXPIRY_SECONDS)
                .map_err(|e| match e {
                    TeamRefusal::NotFormed => AppError::arrangement("not_team_thread"),
                    other => AppError::internal(format!("a team's log does not replay: {other}")),
                })?;
        if ledger.members().iter().any(|m| &m.agent == agent) {
            Ok(())
        } else {
            Err(AppError::blocked(
                "not_a_member",
                "this agent runs no member of the team",
            ))
        }
    }

    /// The page of `include` of `target` (the caller's own thread when `None`) that starts at
    /// `cursor`, for the agent `agent` of the token of `thread`. See the module's notes for the
    /// order of the checks.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a token thread that is not there, [`AppError::Arrangement`]
    /// `not_team_thread`, [`AppError::Blocked`] `not_a_member`, `not_readable` and
    /// `thread_too_long`, [`AppError::Invalid`] for a cursor this thread did not give.
    pub async fn read_thread(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        target: Option<ThreadId>,
        include: ReadInclude,
        cursor: Option<&str>,
    ) -> Result<ThreadRead, AppError> {
        self.read_thread_within(thread, agent, target, include, cursor, MAX_READ_EVENTS)
            .await
    }

    /// [`read_thread`](Self::read_thread) with its own bound on the events a read looks at (the
    /// tests of the bound; every caller but those uses `read_thread`).
    #[doc(hidden)]
    pub async fn read_thread_within(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        target: Option<ThreadId>,
        include: ReadInclude,
        cursor: Option<&str>,
        max_events: i64,
    ) -> Result<ThreadRead, AppError> {
        let store = self.ports.store();
        let own = store
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        self.team_member_of(thread, agent).await?;
        let target = match target {
            Some(id) if id != thread => {
                let asked = store.get_thread(None, id).await?;
                // a thread that is not there and one that may not be read are one answer
                asked
                    .filter(|t| read_scope(&own, t).is_ok())
                    .ok_or_else(not_readable)?
            }
            _ => own,
        };
        // closed: a new part of a thread is a new variant, and this `match` says what it does
        match include {
            ReadInclude::Steps => {}
        }
        let cursor = cursor
            .map(str::parse::<StepsCursor>)
            .transpose()
            .map_err(bad_cursor)?;
        if target.last_seq > max_events {
            return Err(AppError::blocked(
                "thread_too_long",
                "this thread has too many events to read through the tool",
            ));
        }
        let mut fold = StepsFold::new();
        let mut after = 0;
        while after < target.last_seq {
            let events = store.list_events(target.id, after, READ_PAGE).await?;
            let Some(last) = events.last() else {
                break;
            };
            after = last.seq;
            for event in events.iter().filter(|e| e.seq <= target.last_seq) {
                fold.push(event);
            }
        }
        let entries = fold.into_entries();
        let page = page_steps(&entries, cursor).map_err(bad_cursor)?;
        // ids and counts only: never a word of the thread
        tracing::debug!(
            thread = %thread,
            read = %target.id,
            entries = entries.len(),
            pieces = page.pieces.len(),
            "a team member read a thread"
        );
        Ok(ThreadRead {
            thread: target.id,
            page,
        })
    }
}

fn not_readable() -> AppError {
    AppError::blocked("not_readable", "that thread cannot be read from here")
}

fn bad_cursor(_: ReadRefusal) -> AppError {
    AppError::Invalid("that cursor is not one this thread gave".into())
}
