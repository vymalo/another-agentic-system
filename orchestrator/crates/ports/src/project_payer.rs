//! The `ProjectPayer` port: whoever counts a shared project's work for its owner (ADR 0139).
//!
//! The orchestrator keeps the owner's signed pledge and sends it with every run. The payer checks it again at each call,
//! so nothing here lets anybody be charged: [`keep`](ProjectPayer::keep) is the early check of a statement, made while the
//! device that signed it is known, and [`usage`](ProjectPayer::usage) is what the owner reads afterwards.
//!
//! - **The payer checks the signature itself.** `keep` sets no term that the owner did not sign.
//! - **The highest revision wins**, whoever signed it.
//! - **Usage is one owner's**, in one currency and one UTC month: what a former owner paid is not the next one's.
//! - **Nothing in an error or a `Debug` of one names a person or a project, or holds a statement.**

use std::future::Future;

use orch_core::{Classify, ErrorClass, ProjectId, UsageMonth, UserId};

/// What one person used of a project, in millionths of the currency's unit.
#[derive(Clone, PartialEq, Eq)]
pub struct PersonSpend {
    /// Whose messages they were.
    pub person: UserId,
    /// How much they used.
    pub millionths: u64,
}

impl std::fmt::Debug for PersonSpend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PersonSpend")
    }
}

/// Whose usage is asked for.
#[derive(Clone, Copy)]
pub struct SpendQuery<'a> {
    /// The project.
    pub project: ProjectId,
    /// Who paid.
    pub owner: &'a UserId,
    /// The currency's three letters.
    pub currency: &'a str,
    /// The month.
    pub month: UsageMonth,
}

/// Why the payer did not do what was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ProjectPayerError {
    /// The statement is not one the payer takes: its signature, its device or its terms.
    #[error("the payer refused the statement")]
    Refused,
    /// The payer holds terms of the same or a higher revision.
    #[error("the payer holds a newer statement")]
    Stale,
    /// The payer could not be reached or did not answer. Nothing is known of the call.
    #[error("the payer is unavailable")]
    Unavailable,
}

impl Classify for ProjectPayerError {
    fn class(&self) -> ErrorClass {
        match self {
            ProjectPayerError::Refused => ErrorClass::Invalid,
            ProjectPayerError::Stale => ErrorClass::Rejected,
            ProjectPayerError::Unavailable => ErrorClass::Transient,
        }
    }
}

/// Whoever counts a project's work for its owner. See the module's docs.
pub trait ProjectPayer: Send + Sync + 'static {
    /// Has the payer check `statement`, the pledge of `owner` for `project`, and hold its terms. The same statement again
    /// is taken again.
    ///
    /// # Errors
    /// [`ProjectPayerError`].
    fn keep(
        &self,
        project: ProjectId,
        owner: &UserId,
        statement: &str,
    ) -> impl Future<Output = Result<(), ProjectPayerError>> + Send;

    /// What each person used, those who used nothing left out. Nothing used is an empty list.
    ///
    /// # Errors
    /// [`ProjectPayerError::Unavailable`].
    fn usage(
        &self,
        query: SpendQuery<'_>,
    ) -> impl Future<Output = Result<Vec<PersonSpend>, ProjectPayerError>> + Send;
}
