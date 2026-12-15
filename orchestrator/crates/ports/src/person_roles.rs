//! The roles a person was last seen with: what a key that follows its maker reads (draft ADR amendment to
//! ADR 0083; design "API key roles and schedule binding", option A).
//!
//! Roles arrive with each person's own call and the orchestrator stores none. A key call carries no roles,
//! so a key that **follows** its maker (`rolesMode: follow`) needs somewhere to read the maker's current
//! roles. This port keeps the last set seen on a call that a person made with their **own** credential, and
//! when it was seen. The reader decides how old is too old.
//!
//! | Call | Does |
//! |---|---|
//! | [`record`](PersonRoles::record) | Replaces the person's roles, but only when they changed or the last write is stale. |
//! | [`current`](PersonRoles::current) | The roles last seen and when, or `None`. |
//! | [`erase_person`](PersonRoles::erase_person) | Deletes the person's row (the erasure of an account, ADR 0098). Idempotent. |
//!
//! # What an implementation owes
//!
//! - **Replace, never merge.** A written set is the whole set: a role removed at the identity provider is
//!   gone after the next write.
//! - **A write is cheap.** [`record`](PersonRoles::record) writes only when there is no row, the set changed,
//!   or the recorded time is at or before the `stale_before` the caller gives. Otherwise it writes nothing and
//!   answers `false`; of any number of calls at once with one set, one write wins.
//! - **An empty set is never written.** A credential with no roles says nothing; absence is not "no roles".
//! - **A set is normalised** by [`normalise_roles`] before it is compared or kept, so the order a caller sends
//!   the roles in does not matter and the set read back is sorted.
//! - **Nothing in an error, a log line or a `Debug` names a person or a role.**

use std::fmt;
use std::future::Future;

use jiff::Timestamp;
use orch_core::{BoxError, Classify, ErrorClass, UserId};

/// The most roles kept for a person (the bound of the roles a key keeps, ADR 0083).
pub const MAX_PERSON_ROLES: usize = 64;
/// The most bytes of one role kept (the bound of a role name in a token here).
pub const MAX_PERSON_ROLE_BYTES: usize = 256;

/// The roles as a store keeps them: no empty name, none longer than [`MAX_PERSON_ROLE_BYTES`] bytes, sorted,
/// each once, at most [`MAX_PERSON_ROLES`]. Fewer roles is never wider.
pub fn normalise_roles<S: AsRef<str>>(roles: &[S]) -> Vec<String> {
    let mut kept: Vec<String> = roles
        .iter()
        .map(AsRef::as_ref)
        .filter(|name| !name.is_empty() && name.len() <= MAX_PERSON_ROLE_BYTES)
        .map(str::to_owned)
        .collect();
    kept.sort();
    kept.dedup();
    kept.truncate(MAX_PERSON_ROLES);
    kept
}

/// The roles a person was last seen with, and when. `Debug` shows neither the roles nor the time of a person.
#[derive(Clone, PartialEq, Eq)]
pub struct SeenRoles {
    /// The roles, as [`normalise_roles`] leaves them.
    pub roles: Vec<String>,
    /// When they were last written: a write that changed nothing does not move it, so it is at most as old
    /// as the caller's `stale_before` allows.
    pub seen_at: Timestamp,
}

impl fmt::Debug for SeenRoles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SeenRoles").finish_non_exhaustive()
    }
}

/// Why a call of the store failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PersonRolesError {
    /// The store could not be reached or failed. Nothing was changed.
    #[error("the store of seen roles is unavailable: {detail}")]
    Unavailable {
        /// What was attempted, without people or roles.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
}

impl PersonRolesError {
    /// The store failed or could not be reached.
    pub fn unavailable(detail: impl Into<String>) -> Self {
        PersonRolesError::Unavailable {
            detail: detail.into(),
            source: None,
        }
    }

    /// Keeps `source` as the cause.
    #[must_use]
    pub fn with_source(self, source: impl Into<BoxError>) -> Self {
        match self {
            PersonRolesError::Unavailable { detail, .. } => PersonRolesError::Unavailable {
                detail,
                source: Some(source.into()),
            },
        }
    }
}

impl Classify for PersonRolesError {
    fn class(&self) -> ErrorClass {
        ErrorClass::Transient
    }
}

/// The roles each person was last seen with. See the module's docs for what an implementation owes.
pub trait PersonRoles: Send + Sync + 'static {
    /// Keeps `roles` (normalised) as the roles of `person`, seen at `now`, **only** when the normalised set is
    /// not empty and there is no row, or the set differs from the kept one, or the kept time is at or before
    /// `stale_before`. `true` when it wrote.
    ///
    /// # Errors
    /// [`PersonRolesError::Unavailable`] when the store fails.
    fn record(
        &self,
        person: &UserId,
        roles: &[String],
        now: Timestamp,
        stale_before: Timestamp,
    ) -> impl Future<Output = Result<bool, PersonRolesError>> + Send;

    /// The roles last seen for `person`, or `None` when none were.
    ///
    /// # Errors
    /// [`PersonRolesError::Unavailable`] when the store fails.
    fn current(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<Option<SeenRoles>, PersonRolesError>> + Send;

    /// Deletes the row of `person`; how many there were (0 or 1). Idempotent.
    ///
    /// # Errors
    /// [`PersonRolesError::Unavailable`] when the store fails.
    fn erase_person(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<u64, PersonRolesError>> + Send;
}
