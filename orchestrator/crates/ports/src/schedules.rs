//! A person's schedules and the port that keeps them (issue #414, ADR 0009).
//!
//! A schedule says "at these times, send this prompt to this agent, in one thread of mine"
//! ([`orch_core::schedule`]). This port is **where a schedule lives**. The first adapter keeps it in
//! the thread store's database, beside the log, and the dispatcher reads what is due by polling
//! ([`due_schedules`](ScheduleStore::due_schedules)); a schedule an agent keeps (`ScheduleSource::Agent`, `schedules/v1`) is a row here too: the
//! timetable the person asked for and the agent's id for it, with `next_due` left empty (the agent
//! owns the clock).
//!
//! # The port is a supertrait of [`ThreadStore`](crate::ThreadStore)
//!
//! **Every `ThreadStore` is a [`ScheduleStore`]**, as it is a
//! [`TeamPresetStore`](crate::TeamPresetStore): the rows live in its database and pool. This breaks
//! every implementer of `ThreadStore`. Every method has a default that answers
//! [`ScheduleStoreError::Unsupported`], so an adapter with no use for schedules (the embedded SQLite
//! store: nothing is awake there to fire one) adds an empty `impl`.
//!
//! # Who sees what, decided by the store
//!
//! The owner predicate is in the store's own query: a schedule that is not the person's is `None` or
//! `false`, the same answer as for an id that never existed. The methods of the dispatcher
//! ([`due_schedules`](ScheduleStore::due_schedules), [`claim_schedule`](ScheduleStore::claim_schedule),
//! [`bind_schedule_thread`](ScheduleStore::bind_schedule_thread)) take no owner: they are system access,
//! as `get_thread(None, ..)` is.
//!
//! # Firing is a compare and swap
//!
//! A schedule is armed for one `next_due`. [`claim_schedule`](ScheduleStore::claim_schedule) moves it
//! to the next one only if it still holds the instant the caller read, so of several workers that
//! find the same schedule due, one fires it. A worker that crashes after the claim and before it
//! sends loses that firing (at most once); a schedule is never fired twice.
//!
//! # A firing in flight
//!
//! The claim also marks the firing **in flight** for [`FIRING_LEASE`], under a [`FiringId`] of its own: the schedule has
//! been claimed and its thread message is not yet written. Overlapping firings of one schedule each hold a mark.
//! [`end_firing`](ScheduleStore::end_firing) clears that firing's mark (and, for a firing that
//! succeeded, the schedule's `lastRefusal`); a worker that crashes leaves it to expire. The erase of an account stops the
//! schedules, then asks [`firings_in_flight`](ScheduleStore::firings_in_flight): a firing claimed before the stop is
//! seen there, so the erase is refused as busy instead of racing the firing's thread write. The mark is set in
//! the same statement as the claim, so a firing is either refused by the stop or seen by the check.
//!
//! # Stopping is a state, and the claim obeys it
//!
//! A schedule is `active` or `stopped` ([`orch_core::ScheduleState`]). [`stop_schedule`](ScheduleStore::stop_schedule)
//! and [`stop_by_credential`](ScheduleStore::stop_by_credential) move active schedules to `stopped` with a reason and
//! clear `next_due`. [`due_schedules`](ScheduleStore::due_schedules) never lists a stopped schedule, and
//! [`claim_schedule`](ScheduleStore::claim_schedule) wins **only while the state is `active`**: the same compare and
//! swap that keeps two workers from both firing keeps a stopped schedule from firing at all, even for a worker that
//! read it as due before it was stopped.

use std::future::Future;

use orch_core::{AgentId, BoxError, Classify, ErrorClass, Timestamp, UserId};
use orch_core::{FiringRefusal, Schedule, ScheduleId, StoppedReason, ThreadId};

/// How long a firing counts as in flight if its worker never ends it.
///
/// A firing's thread write is a few store statements, each bounded by the store's 30 s statement timeout, and takes
/// well under a second when the store is healthy. 45 s leaves that bound plus a margin; a worker that dies blocks the
/// erase of the account for at most this long. There is no renewal: a write that outlasts the lease (a store stalled
/// past its own timeout) lets the erase proceed.
pub const FIRING_LEASE: jiff::SignedDuration = jiff::SignedDuration::from_secs(45);

/// The id of one firing in flight: each claim and each import of an agent's firing holds its own, so the first to
/// end cannot clear another's mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FiringId(uuid::Uuid);

impl FiringId {
    /// A fresh random id.
    pub fn generate() -> Self {
        let mut bytes = [0_u8; 16];
        // The operating system's source failing is not something to go on from.
        #[allow(clippy::expect_used)]
        getrandom::fill(&mut bytes).expect("the operating system's random source");
        Self(uuid::Builder::from_random_bytes(bytes).into_uuid())
    }

    /// The id as a UUID, for a store's key.
    pub const fn as_uuid(&self) -> uuid::Uuid {
        self.0
    }

    /// An id read back from a store.
    pub const fn from_uuid(id: uuid::Uuid) -> Self {
        Self(id)
    }
}

impl std::fmt::Display for FiringId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Why a store refused or failed. None holds a prompt or an owner.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ScheduleStoreError {
    /// The owner already holds [`orch_core::MAX_SCHEDULES`]. Nothing was written.
    #[error("a person holds at most {limit} schedules")]
    TooMany {
        /// The limit.
        limit: usize,
    },
    /// An insert of an id somebody holds. Nothing was written.
    #[error("a schedule with that id exists")]
    Exists,
    /// This store keeps no schedules.
    #[error("this store keeps no schedules")]
    Unsupported,
    /// The store could not be reached or failed.
    #[error("the schedule store is unavailable: {detail}")]
    Unavailable {
        /// What was attempted, without the words of a prompt.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
    /// What the store holds is not a schedule. Alert.
    #[error("the schedule store holds corrupt data: {0}")]
    Corrupt(String),
}

impl ScheduleStoreError {
    /// The store failed or could not be reached.
    pub fn unavailable(detail: impl Into<String>) -> Self {
        ScheduleStoreError::Unavailable {
            detail: detail.into(),
            source: None,
        }
    }
}

impl ScheduleStoreError {
    /// This error with `source` as its cause, when it can carry one.
    #[must_use]
    pub fn with_source(self, source: impl Into<BoxError>) -> Self {
        match self {
            ScheduleStoreError::Unavailable { detail, .. } => ScheduleStoreError::Unavailable {
                detail,
                source: Some(source.into()),
            },
            other => other,
        }
    }
}

impl Classify for ScheduleStoreError {
    fn class(&self) -> ErrorClass {
        match self {
            ScheduleStoreError::TooMany { .. } => ErrorClass::Rejected,
            ScheduleStoreError::Exists => ErrorClass::Rejected,
            ScheduleStoreError::Unsupported => ErrorClass::Unsupported,
            ScheduleStoreError::Unavailable { .. } => ErrorClass::Transient,
            ScheduleStoreError::Corrupt(_) => ErrorClass::Corrupt,
        }
    }
}

/// The port that keeps a person's schedules.
pub trait ScheduleStore {
    /// Stores a new schedule. The refusals come in this order: [`Exists`](ScheduleStoreError::Exists),
    /// then [`TooMany`](ScheduleStoreError::TooMany), **enforced by the store**.
    fn insert_schedule(
        &self,
        schedule: &Schedule,
    ) -> impl Future<Output = Result<(), ScheduleStoreError>> + Send {
        let _ = schedule;
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// The owner's schedule `id`, if it is theirs.
    fn get_schedule(
        &self,
        owner: &UserId,
        id: &ScheduleId,
    ) -> impl Future<Output = Result<Option<Schedule>, ScheduleStoreError>> + Send {
        let _ = (owner, id);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// The owner's schedules ordered by id, bytewise: all of them (at most [`orch_core::MAX_SCHEDULES`]), or those
    /// of one agent.
    fn list_schedules(
        &self,
        owner: &UserId,
        agent: Option<&AgentId>,
    ) -> impl Future<Output = Result<Vec<Schedule>, ScheduleStoreError>> + Send {
        let _ = (owner, agent);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// Deletes the owner's schedule: `true` when it was theirs and is gone, `false` otherwise.
    fn delete_schedule(
        &self,
        owner: &UserId,
        id: &ScheduleId,
    ) -> impl Future<Output = Result<bool, ScheduleStoreError>> + Send {
        let _ = (owner, id);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: the **active** schedules armed for `now` or earlier, the earliest first, at most `limit`.
    fn due_schedules(
        &self,
        now: Timestamp,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<Schedule>, ScheduleStoreError>> + Send {
        let _ = (now, limit);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: fires the schedule once. It is claimed only if it is still `active` and armed for `armed`
    /// (the `next_due` the caller read): then `next_due` becomes `next` (`None` spends it) and
    /// `last_fired` becomes `fired`, the firing is marked in flight under a new [`FiringId`], and the schedule as it now is
    /// comes back with it. `None` is a lost race, a schedule that was stopped or deleted meanwhile: do not fire.
    fn claim_schedule(
        &self,
        id: &ScheduleId,
        armed: Timestamp,
        next: Option<Timestamp>,
        fired: Timestamp,
    ) -> impl Future<Output = Result<Option<(Schedule, FiringId)>, ScheduleStoreError>> + Send {
        let _ = (id, armed, next, fired);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: ends the in-flight mark `firing` of schedule `id`, and only that one: other firings of the
    /// schedule keep theirs. With `succeeded`, the firing's message was written: `lastRefusal` is cleared too (a
    /// refusal that no longer describes the last firing). `true` when the schedule exists.
    fn end_firing(
        &self,
        id: &ScheduleId,
        firing: &FiringId,
        succeeded: bool,
    ) -> impl Future<Output = Result<bool, ScheduleStoreError>> + Send {
        let _ = (id, firing, succeeded);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: how many firings of `owner`'s schedules are in flight at `now` (marks set by
    /// [`claim_schedule`](Self::claim_schedule) or [`begin_firing`](Self::begin_firing), not ended and not older than
    /// [`FIRING_LEASE`]).
    fn firings_in_flight(
        &self,
        owner: &UserId,
        now: Timestamp,
    ) -> impl Future<Output = Result<u64, ScheduleStoreError>> + Send {
        let _ = (owner, now);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: marks a firing in flight for a schedule that has **no claim**: the firing of a schedule the
    /// agent keeps, whose message the orchestrator is about to write. The mark is the one
    /// [`claim_schedule`](Self::claim_schedule) sets (set in `now` plus [`FIRING_LEASE`], ended by
    /// [`end_firing`](Self::end_firing)), and the schedule's time is not touched. The mark is the caller's own: its
    /// [`FiringId`] comes back when the schedule is `active` and now marked; `None` when it is gone or stopped: do not
    /// write.
    fn begin_firing(
        &self,
        id: &ScheduleId,
        now: Timestamp,
    ) -> impl Future<Output = Result<Option<FiringId>, ScheduleStoreError>> + Send {
        let _ = (id, now);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: ends an `active` one-time schedule armed for `armed` **without firing it**: it becomes
    /// `stopped` for [`StoppedReason::Missed`] at `at`, `next_due` is cleared and `last_fired` is left as it is. For
    /// a held `at` schedule that is too late to fire. `true` when this call stopped it; `false` when it moved,
    /// stopped or went meanwhile.
    fn spend_unfired(
        &self,
        id: &ScheduleId,
        armed: Timestamp,
        at: Timestamp,
    ) -> impl Future<Output = Result<bool, ScheduleStoreError>> + Send {
        let _ = (id, armed, at);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: stops the schedule for `reason`, at `at`: `state` becomes `stopped` and `next_due` is
    /// cleared. `true` when this call stopped it; `false` when it is gone or was stopped already (the first reason
    /// stands). A stop never touches a schedule that is not `active`.
    fn stop_schedule(
        &self,
        id: &ScheduleId,
        reason: StoppedReason,
        at: Timestamp,
    ) -> impl Future<Output = Result<bool, ScheduleStoreError>> + Send {
        let _ = (id, reason, at);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// Stops every active schedule of `owner` that was made with the API key `key` (see
    /// [`stop_schedule`](Self::stop_schedule)). How many it stopped. Idempotent: a second call stops none.
    fn stop_by_credential(
        &self,
        owner: &UserId,
        key: uuid::Uuid,
        reason: StoppedReason,
        at: Timestamp,
    ) -> impl Future<Output = Result<u64, ScheduleStoreError>> + Send {
        let _ = (owner, key, reason, at);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// Stops every active schedule of `owner`, whatever credential made it (see
    /// [`stop_schedule`](Self::stop_schedule)): the first step of erasing an account, so that no firing claims after
    /// it. How many it stopped. Idempotent: a second call stops none.
    fn stop_all_of(
        &self,
        owner: &UserId,
        reason: StoppedReason,
        at: Timestamp,
    ) -> impl Future<Output = Result<u64, ScheduleStoreError>> + Send {
        let _ = (owner, reason, at);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: records that the last firing was refused for a reason of the moment
    /// ([`FiringRefusal`]), at `at`. The schedule stays as it is, `active` or not. `true` when the schedule exists.
    fn record_refusal(
        &self,
        id: &ScheduleId,
        reason: FiringRefusal,
        at: Timestamp,
    ) -> impl Future<Output = Result<bool, ScheduleStoreError>> + Send {
        let _ = (id, reason, at);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: lets the slot `armed` go by without a firing (the kill switch: the slot came due
    /// while the owner was stopped). Only if the schedule is still armed for `armed`: then `next_due`
    /// becomes `next` and `last_fired` stays as it was, and the schedule as it now is comes back. With `next` of
    /// `None` (a one-time schedule: no slot is left) the schedule is `stopped` for [`StoppedReason::Missed`] at `at`,
    /// as [`spend_unfired`](Self::spend_unfired) does. `None` is a lost race or a schedule that was deleted meanwhile.
    fn skip_schedule(
        &self,
        id: &ScheduleId,
        armed: Timestamp,
        next: Option<Timestamp>,
        at: Timestamp,
    ) -> impl Future<Output = Result<Option<Schedule>, ScheduleStoreError>> + Send {
        let _ = (id, armed, next, at);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: the schedules the agents keep ([`orch_core::ScheduleSource::Agent`]), at most
    /// `limit`, by id. The worker reads the agents' firings for these.
    fn agent_schedules(
        &self,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<Schedule>, ScheduleStoreError>> + Send {
        let _ = limit;
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: the **stopped** schedules the agents keep whose copy at the agent has not been deleted yet
    /// ([`mark_agent_copy_deleted`](Self::mark_agent_copy_deleted)), at most `limit`, by id. The reaper deletes
    /// each at its agent.
    fn stopped_agent_schedules(
        &self,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<Schedule>, ScheduleStoreError>> + Send {
        let _ = limit;
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: notes that the agent no longer holds its copy of the stopped schedule `id`, so the reaper
    /// stops asking. `true` when this call noted it; `false` when the schedule is gone, is not stopped, or was
    /// noted already.
    fn mark_agent_copy_deleted(
        &self,
        id: &ScheduleId,
        at: Timestamp,
    ) -> impl Future<Output = Result<bool, ScheduleStoreError>> + Send {
        let _ = (id, at);
        async { Err(ScheduleStoreError::Unsupported) }
    }

    /// System access: fixes the thread of the schedule's firings, once. `true` when this call set it;
    /// `false` when the schedule is gone or has a thread already.
    fn bind_schedule_thread(
        &self,
        id: &ScheduleId,
        thread: ThreadId,
    ) -> impl Future<Output = Result<bool, ScheduleStoreError>> + Send {
        let _ = (id, thread);
        async { Err(ScheduleStoreError::Unsupported) }
    }
}
