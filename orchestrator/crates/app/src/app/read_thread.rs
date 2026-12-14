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
//! 4. the cursor is one this thread's entries gave (`bad_cursor`).
//!
//! A thread of more than [`orch_core::READ_WINDOW_EVENTS`] events is read from its **newest end**: the steps
//! are those of the events after [`orch_core::window_start`], which moves in steps of 10,000 events so that a
//! cursor stays good while the thread grows. It is never refused.
//!
//! Nothing is written, no tier is read or given, and the text a call returns is **data that people
//! and agents wrote**: it is never logged here, and a refusal quotes none of it.

use orch_core::{
    AgentId, Event, EventKind, Input, ModelTokens, READ_WINDOW_EVENTS, READ_WINDOW_STEP,
    ReadRefusal, StepsCursor, StepsFold, StepsPage, SummaryCache, SummaryRange, TaskKind,
    TeamLedger, TeamRefusal, TeamSummaryData, ThreadId, ThreadRecord, UsageKind, cut_summary,
    page_steps, read_scope, report, summary_prompt, summary_range, summary_text, window_start_of,
};
use orch_ports::{ChatModel, ChatRequest, ModelError, Ports, ThreadStore};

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
    /// Set when the thread has more than [`orch_core::READ_WINDOW_EVENTS`] events: the entries are those of
    /// the events after this `seq`, the newest end of the thread.
    pub after_seq: Option<u64>,
}

/// What one `read_thread` call for a summary gives back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadSummary {
    /// The thread that was summarised: the caller's own, or its child.
    pub thread: ThreadId,
    /// The summary, framed as data (`orch_core::summary_text`).
    pub text: String,
    /// The events it covers.
    pub range: SummaryRange,
    /// The newest event of the thread when it was read; events after `range.to` are not covered.
    pub last_seq: u64,
    /// Whether a summary kept earlier was read, and no model was asked.
    pub cached: bool,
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

    /// The thread a `read_thread` call reads, after the checks that come before the part asked
    /// for: the token's thread is a team's (`not_team_thread`), the token's agent runs a member
    /// still on it (`not_a_member`), and the thread asked for is [`read_scope`]'s (`not_readable`).
    async fn read_target(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        target: Option<ThreadId>,
    ) -> Result<ThreadRecord, AppError> {
        let store = self.ports.store();
        let own = store
            .get_thread(None, thread)
            .await?
            .ok_or(AppError::NotFound)?;
        self.team_member_of(thread, agent).await?;
        Ok(match target {
            Some(id) if id != thread => {
                let asked = store.get_thread(None, id).await?;
                // a thread that is not there and one that may not be read are one answer
                asked
                    .filter(|t| read_scope(&own, t).is_ok())
                    .ok_or_else(not_readable)?
            }
            _ => own,
        })
    }

    /// The labelled entries of `target` after `after`, folded in order up to its newest event.
    async fn read_entries(
        &self,
        target: &ThreadRecord,
        after: u64,
        up_to: u64,
    ) -> Result<Vec<String>, AppError> {
        let store = self.ports.store();
        let mut fold = StepsFold::new();
        let mut at = i64::try_from(after).unwrap_or(i64::MAX);
        let up_to = i64::try_from(up_to).unwrap_or(i64::MAX);
        while at < up_to {
            let events = store.list_events(target.id, at, READ_PAGE).await?;
            let Some(last) = events.last() else {
                break;
            };
            at = last.seq;
            for event in events.iter().filter(|e| e.seq <= up_to) {
                fold.push(event);
            }
        }
        Ok(fold.into_entries())
    }

    /// The page of the steps of `target` (the caller's own thread when `None`) that starts at
    /// `cursor`, for the agent `agent` of the token of `thread`. A thread over
    /// [`orch_core::READ_WINDOW_EVENTS`] events is read from its newest end ([`orch_core::window_start`]). See the
    /// module's notes for the order of the checks.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a token thread that is not there, [`AppError::Arrangement`]
    /// `not_team_thread`, [`AppError::Blocked`] `not_a_member` and `not_readable`,
    /// [`AppError::Invalid`] for a cursor this thread did not give.
    pub async fn read_thread(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        target: Option<ThreadId>,
        cursor: Option<&str>,
    ) -> Result<ThreadRead, AppError> {
        self.read_thread_windowed(
            thread,
            agent,
            target,
            cursor,
            READ_WINDOW_EVENTS,
            READ_WINDOW_STEP,
        )
        .await
    }

    /// [`read_thread`](Self::read_thread) with its own window and step (the tests of the window;
    /// every caller but those uses `read_thread`).
    #[doc(hidden)]
    pub async fn read_thread_windowed(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        target: Option<ThreadId>,
        cursor: Option<&str>,
        window: u64,
        step: u64,
    ) -> Result<ThreadRead, AppError> {
        let target = self.read_target(thread, agent, target).await?;
        let cursor = cursor
            .map(str::parse::<StepsCursor>)
            .transpose()
            .map_err(bad_cursor)?;
        let last = u64::try_from(target.last_seq).unwrap_or(0);
        let after = window_start_of(last, window, step);
        let entries = self.read_entries(&target, after, last).await?;
        let page = page_steps(&entries, cursor).map_err(bad_cursor)?;
        // ids and counts only: never a word of the thread
        tracing::debug!(
            thread = %thread,
            read = %target.id,
            entries = entries.len(),
            pieces = page.pieces.len(),
            windowed = after > 0,
            "a team member read a thread"
        );
        Ok(ThreadRead {
            thread: target.id,
            page,
            after_seq: (after > 0).then_some(after),
        })
    }

    /// The summary of `target` (the caller's own thread when `None`) up to the last multiple of
    /// [`SUMMARY_STRIDE`] events, for the agent `agent` of the token of `thread`.
    ///
    /// The range is looked up in the `team_summary` events of `thread` first; a range that was
    /// summarised is **never asked of the model again**. Otherwise the utility model (the
    /// `description` task's endpoint and model, ADR 0035) is asked, carrying the signed prompt of
    /// `thread`, and the answer is written as a `team_summary` event and counted in the usage of the
    /// thread's owner as a small job.
    ///
    /// # Errors
    /// The errors of [`read_thread`](Self::read_thread) but a cursor, and [`AppError::Blocked`]
    /// `summary_off` (no `description` task is configured), `summary_not_ready` (the thread has
    /// fewer events than one stride) and `summary_unavailable` (the model cannot be had now).
    pub async fn read_thread_summary(
        &self,
        thread: ThreadId,
        agent: &AgentId,
        target: Option<ThreadId>,
    ) -> Result<ThreadSummary, AppError> {
        let target = self.read_target(thread, agent, target).await?;
        let task = self.task(TaskKind::Description).ok_or_else(|| {
            AppError::blocked("summary_off", "this deployment writes no summaries")
        })?;
        let last = u64::try_from(target.last_seq).unwrap_or(0);
        let range = summary_range(last).ok_or_else(|| {
            AppError::blocked("summary_not_ready", "this thread is too short to summarise")
        })?;
        let mut kept_events = Vec::new();
        loop {
            let page = self
                .ports
                .store()
                .list_events_of_kind(
                    thread,
                    EventKind::TeamSummary,
                    kept_events.last().map_or(0, |e: &Event| e.seq),
                    READ_PAGE,
                )
                .await?;
            let more = page.len() == READ_PAGE as usize;
            kept_events.extend(page);
            if !more {
                break;
            }
        }
        let cache = SummaryCache::from_events(target.id, &kept_events);
        if let Some(text) = cache.get(range) {
            return Ok(ThreadSummary {
                thread: target.id,
                text: text.to_owned(),
                range,
                last_seq: last,
                cached: true,
            });
        }
        let unavailable = || {
            AppError::blocked(
                "summary_unavailable",
                "the summary cannot be written now; read the steps",
            )
        };
        // No envelope, no call (ADR 0123): never the envelope in a log.
        let Some(signed) = self.thread_signed_prompt(thread).await? else {
            tracing::debug!(thread = %thread, "the thread has no signed prompt; no summary is asked");
            return Err(unavailable());
        };
        let entries = self.read_entries(&target, range.from - 1, range.to).await?;
        let (system, user) = summary_prompt(&entries);
        let request = ChatRequest {
            endpoint: task.endpoint.clone(),
            model: task.model.clone(),
            system,
            user,
            max_tokens: TEAM_SUMMARY_MAX_TOKENS,
            signed_prompt: Some(signed),
        };
        let answer = tokio::time::timeout(task.timeout, self.ports.model().answer(&request))
            .await
            .unwrap_or_else(|_| Err(ModelError::unreachable("the model did not answer in time")))
            .map_err(|error| {
                tracing::warn!(thread = %thread, error = %report(&error), "the model could not summarise the thread");
                unavailable()
            })?;
        let kept = cut_summary(&answer.text);
        if kept.is_empty() {
            return Err(unavailable());
        }
        let task_id = format!("team_summary:{}:{}-{}", target.id, range.from, range.to);
        // The usage first, as a title's is: a crash between the two leaves the tokens counted and
        // the range asked again, whose tokens are the same job's and counted once (same key).
        if let Some(tokens) = &answer.tokens {
            let totals = vec![ModelTokens {
                provider: None,
                model: request.model.clone(),
                tokens: *tokens,
            }];
            let usage = Input::UtilityUsage {
                kind: UsageKind::Description,
                task: task_id.clone(),
                totals,
            };
            match self
                .apply(thread, usage, Some(format!("usage:{task_id}")), None, None)
                .await
            {
                Ok(_) | Err(AppError::NotFound) => {}
                Err(e) => return Err(e),
            }
        }
        let written = Input::TeamSummaryWritten {
            summary: TeamSummaryData {
                thread: target.id,
                from: range.from,
                to: range.to,
                text: kept.clone(),
            },
        };
        self.apply(
            thread,
            written,
            Some(format!(
                "team-summary:{}:{}-{}",
                target.id, range.from, range.to
            )),
            None,
            None,
        )
        .await?;
        // counts and ids only: never a word of the summary
        tracing::debug!(thread = %thread, read = %target.id, from = range.from, to = range.to, "a team summary was written");
        Ok(ThreadSummary {
            thread: target.id,
            text: summary_text(&kept),
            range,
            last_seq: last,
            cached: false,
        })
    }
}

/// Most tokens of a summary's answer: 8 KiB of text is about 2,000 tokens.
const TEAM_SUMMARY_MAX_TOKENS: u32 = 2_048;

fn not_readable() -> AppError {
    AppError::blocked("not_readable", "that thread cannot be read from here")
}

fn bad_cursor(_: ReadRefusal) -> AppError {
    AppError::Invalid("that cursor is not one this thread gave".into())
}
