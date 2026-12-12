//! The flow that links an external account to a person (ADR 0064, decision 4, ADR 0009): begin it, finish
//! it with what the provider sent back, unlink. One adapter crate per provider writes it once over the
//! stores of [`AccountLinks`](crate::AccountLinks), [`SecretStore`](crate::SecretStore) and
//! [`PendingAuthorizations`](crate::PendingAuthorizations); the application is written against this trait
//! and names none.
//!
//! The tokens never cross it: an implementation seals them and no call hands one out. A lease of one to a
//! thread's tool is another call of a later slice.
//!
//! # What an implementation owes
//!
//! - **A state is the caller's.** A `state` that is unknown, used, ended or another person's is the same
//!   [`LinkFlowError::UnknownFlow`], and a state that is another person's is used up.
//! - **Expiring tokens only**, [`LinkFlowError::NoRefreshToken`] otherwise, and the token made is revoked.
//! - **One account, one person**: [`LinkFlowError::AccountTaken`], and the token made is revoked.
//! - **Unlink is revoke, then delete.** A provider that cannot be reached keeps the link
//!   ([`LinkFlowError::ProviderUnavailable`]) unless the caller forces the removal.
//! - **No secret, owner, state, code, id or login in an error, a log line or a `Debug`.**

use std::fmt;
use std::future::Future;

use jiff::Timestamp;
use orch_core::{Classify, ErrorClass, UserId};

use crate::links::{AccountLink, LinkProvider};

/// A flow that has begun: where to send the person, and until when the flow lasts.
#[derive(Clone, PartialEq, Eq)]
pub struct LinkStart {
    /// The provider's authorization page, with the `state` and the PKCE challenge in it.
    pub authorize_url: String,
    /// When the `state` ends.
    pub expires_at: Timestamp,
}

impl fmt::Debug for LinkStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LinkStart")
            .field("authorize_url", &"[redacted]")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// What an unlink did at the provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkRemoved {
    /// Whether the authorization was revoked at the provider (or was already gone). `false` when there
    /// was nothing to revoke with, or when the person forced the removal while the provider could not be
    /// reached.
    pub revoked_at_provider: bool,
}

/// Why the flow did not do what it was asked. None holds an owner, a state, a code, a token or a URL.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LinkFlowError {
    /// The deployment does not link accounts of this provider.
    #[error("this deployment does not link accounts of that provider")]
    NotConfigured,
    /// The `redirect_uri` is not one the deployment lists.
    #[error("that redirect address is not one this deployment lists")]
    RedirectNotListed,
    /// The `state` is unknown, used, ended or another person's.
    #[error("no such authorization is pending")]
    UnknownFlow,
    /// Another person holds that account.
    #[error("that account is linked to another person")]
    AccountTaken,
    /// The provider's answer has no expiring token and refresh token.
    #[error("the provider answered with a token that does not expire")]
    NoRefreshToken,
    /// The provider refused the code (it was used, or it ended, or the App's credentials are wrong).
    #[error("the provider refused the authorization")]
    AuthorizationRefused,
    /// The provider could not be reached, or answered with an error status.
    #[error("the provider could not be reached")]
    ProviderUnavailable,
    /// A store (links, secrets or pending authorizations) failed. `detail` says which, never what.
    #[error("{detail}")]
    Unavailable {
        /// What was attempted.
        detail: &'static str,
    },
}

impl Classify for LinkFlowError {
    fn class(&self) -> ErrorClass {
        match self {
            LinkFlowError::NotConfigured | LinkFlowError::UnknownFlow => ErrorClass::NotFound,
            LinkFlowError::RedirectNotListed => ErrorClass::Invalid,
            LinkFlowError::AccountTaken => ErrorClass::Conflict,
            LinkFlowError::NoRefreshToken | LinkFlowError::AuthorizationRefused => {
                ErrorClass::Rejected
            }
            LinkFlowError::ProviderUnavailable | LinkFlowError::Unavailable { .. } => {
                ErrorClass::Transient
            }
        }
    }
}

/// Links external accounts to people. See the module's docs for what an implementation owes. Every call
/// takes `now`, so that a test and the application agree on the time.
pub trait LinkFlow: Send + Sync + 'static {
    /// The providers this deployment links, in the order of [`LinkProvider::ALL`].
    fn providers(&self) -> Vec<LinkProvider>;

    /// The person's link for `provider`; `None` when they have none.
    ///
    /// # Errors
    /// [`LinkFlowError::Unavailable`] when the store fails; [`LinkFlowError::NotConfigured`].
    fn status(
        &self,
        owner: &UserId,
        provider: LinkProvider,
    ) -> impl Future<Output = Result<Option<AccountLink>, LinkFlowError>> + Send;

    /// Begins a link: `redirect_uri` is where the browser comes back to.
    ///
    /// # Errors
    /// [`LinkFlowError::RedirectNotListed`], [`LinkFlowError::Unavailable`] and
    /// [`LinkFlowError::NotConfigured`].
    fn begin(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        redirect_uri: &str,
        now: Timestamp,
    ) -> impl Future<Output = Result<LinkStart, LinkFlowError>> + Send;

    /// Completes the flow `state` began, with the `code` the provider gave back.
    ///
    /// # Errors
    /// Any [`LinkFlowError`].
    fn complete(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        code: &str,
        state: &str,
        now: Timestamp,
    ) -> impl Future<Output = Result<AccountLink, LinkFlowError>> + Send;

    /// Unlinks: revokes at the provider, then removes the link and what was sealed. Removing what is not
    /// there succeeds. With `force`, a provider that cannot be reached does not keep the link.
    ///
    /// # Errors
    /// [`LinkFlowError::ProviderUnavailable`] without `force` when the revocation failed;
    /// [`LinkFlowError::Unavailable`] when a store fails.
    fn unlink(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        force: bool,
        now: Timestamp,
    ) -> impl Future<Output = Result<LinkRemoved, LinkFlowError>> + Send;
}
