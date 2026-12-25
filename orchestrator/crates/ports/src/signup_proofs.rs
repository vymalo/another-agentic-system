//! The port of the people who proved who they are (issue #295; `signup.mode: verify` of the configuration;
//! ADR 0009): whom the operator's hook allowed a first run on an agent that needs a proof.
//!
//! It is a port of its own beside [`SignupInvites`](crate::SignupInvites): there a person is let in by an
//! invitation an operator issued for an address, and here nobody issues anything.
//!
//! # What an implementation owes
//!
//! - **Only an allow is kept.** There is no row for a refusal, so that a person who was refused is asked about
//!   again at their next attempt.
//! - **[`record`](SignupProofs::record) is idempotent**, whoever calls it at the same time.
//! - **Nothing in an error, a log line or a `Debug` names a person.**

use std::future::Future;

use jiff::Timestamp;
use orch_core::UserId;

use crate::SignupError;

/// The people the operator's hook allowed. See the module's docs for what an implementation owes.
pub trait SignupProofs: Send + Sync + 'static {
    /// Whether `person` was recorded and not erased since.
    ///
    /// # Errors
    /// [`SignupError::Unavailable`]: the caller must refuse the run.
    fn is_proven(&self, person: &UserId) -> impl Future<Output = Result<bool, SignupError>> + Send;

    /// Records that the hook allowed `person` at `at`. A person who is recorded already stays as they are.
    ///
    /// # Errors
    /// [`SignupError::Unavailable`].
    fn record(
        &self,
        person: &UserId,
        at: Timestamp,
    ) -> impl Future<Output = Result<(), SignupError>> + Send;

    /// Deletes what names `person` (the erasure of an account, ADR 0098); how many rows. Idempotent.
    ///
    /// # Errors
    /// [`SignupError::Unavailable`].
    fn erase_person(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<u64, SignupError>> + Send;
}
