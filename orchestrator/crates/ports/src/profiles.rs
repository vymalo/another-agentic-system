//! The port of profile assignments: which named profile of the `limits` section an operator assigned to a person
//! (issue #282). One row per person: assigning again replaces the profile.
//!
//! | Call | Does |
//! |---|---|
//! | [`assign`](ProfileAssignments::assign) | Gives a person a profile, replacing the one they had. |
//! | [`get`](ProfileAssignments::get) | The profile of a person: the question every run start asks. |
//! | [`unassign`](ProfileAssignments::unassign) | Takes the profile away. |
//! | [`list`](ProfileAssignments::list) | The newest assignments. |
//! | [`erase_person`](ProfileAssignments::erase_person) | Deletes the row that names a person (the erasure of an account, ADR 0098). |
//!
//! # What an implementation owes
//!
//! - **At most one profile per person**; concurrent assigns leave one of them, never two rows.
//! - **A failure is an error, never `None`.** A store that cannot answer returns [`ProfileError::Unavailable`]; the
//!   caller refuses (fail closed): a person is never let through as unlimited because the store failed.
//! - **Nothing in an error, a log line or a `Debug` names a person.**

use std::fmt;
use std::future::Future;

use jiff::Timestamp;
use orch_core::{BoxError, Classify, ErrorClass, UserId};

/// The most characters of a profile's name.
pub const MAX_PROFILE_NAME_CHARS: usize = 64;
/// The most assignments [`ProfileAssignments::list`] returns.
pub const MAX_LISTED_ASSIGNMENTS: usize = 500;

/// An assignment to keep.
#[derive(Clone)]
pub struct NewAssignment {
    /// The person: their owner key, trimmed and lower-cased.
    pub person: UserId,
    /// The profile's name, as the `limits` section names it.
    pub profile: String,
    /// The operator who assigned it.
    pub by: UserId,
    /// When.
    pub at: Timestamp,
}

impl fmt::Debug for NewAssignment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewAssignment")
            .field("profile", &self.profile)
            .finish_non_exhaustive()
    }
}

/// An assignment as a read returns it.
#[derive(Clone, PartialEq, Eq)]
pub struct Assignment {
    /// The person.
    pub person: UserId,
    /// The profile's name.
    pub profile: String,
    /// The operator who assigned it.
    pub assigned_by: UserId,
    /// When.
    pub assigned_at: Timestamp,
}

impl fmt::Debug for Assignment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Assignment")
            .field("profile", &self.profile)
            .finish_non_exhaustive()
    }
}

/// Why a call of the store failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ProfileError {
    /// The store could not be reached or failed. Nothing was changed.
    #[error("the store of profile assignments is unavailable: {detail}")]
    Unavailable {
        /// What was attempted, without people.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
}

impl ProfileError {
    /// The store failed or could not be reached.
    pub fn unavailable(detail: impl Into<String>) -> Self {
        ProfileError::Unavailable {
            detail: detail.into(),
            source: None,
        }
    }

    /// Keeps `source` as the cause.
    #[must_use]
    pub fn with_source(self, source: impl Into<BoxError>) -> Self {
        match self {
            ProfileError::Unavailable { detail, .. } => ProfileError::Unavailable {
                detail,
                source: Some(source.into()),
            },
        }
    }
}

impl Classify for ProfileError {
    fn class(&self) -> ErrorClass {
        ErrorClass::Transient
    }
}

/// The assignments of profiles to people. See the module's docs for what an implementation owes.
pub trait ProfileAssignments: Send + Sync + 'static {
    /// Keeps `assignment`, replacing the profile the person had.
    ///
    /// # Errors
    /// [`ProfileError::Unavailable`].
    fn assign(
        &self,
        assignment: &NewAssignment,
    ) -> impl Future<Output = Result<(), ProfileError>> + Send;

    /// The profile of `person`, `None` when they have none.
    ///
    /// # Errors
    /// [`ProfileError::Unavailable`].
    fn get(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<Option<String>, ProfileError>> + Send;

    /// Takes the profile of `person` away: `true`; `false` when they had none.
    ///
    /// # Errors
    /// [`ProfileError::Unavailable`].
    fn unassign(&self, person: &UserId) -> impl Future<Output = Result<bool, ProfileError>> + Send;

    /// The newest assignments, at most [`MAX_LISTED_ASSIGNMENTS`].
    ///
    /// # Errors
    /// [`ProfileError::Unavailable`].
    fn list(&self) -> impl Future<Output = Result<Vec<Assignment>, ProfileError>> + Send;

    /// Deletes the row that names `person` as the person assigned; how many (0 or 1). Idempotent. An assignment
    /// `person` made as an operator stays: it names an operator's act, not their data.
    ///
    /// # Errors
    /// [`ProfileError::Unavailable`].
    fn erase_person(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<u64, ProfileError>> + Send;
}
