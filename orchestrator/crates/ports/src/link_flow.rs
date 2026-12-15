//! The flow that links an external account to a person (ADR 0064, decision 4, ADR 0009): begin it, finish
//! it with what the provider sent back, unlink. One adapter crate per provider writes it once over the
//! stores of [`AccountLinks`](crate::AccountLinks), [`SecretStore`](crate::SecretStore) and
//! [`PendingAuthorizations`](crate::PendingAuthorizations); the application is written against this trait
//! and names none.
//!
//! The tokens never cross it, but for one call: [`lease`](LinkFlow::lease) hands out the person's access token
//! for a short time to the one caller the application has checked (ADR 0064, the last slice). Everything
//! else seals them and hands none out.
//!
//! # What an implementation owes
//!
//! - **A state is the caller's.** A `state` that is unknown, used, ended or another person's is the same
//!   [`LinkFlowError::UnknownFlow`], and a state that is another person's is used up.
//! - **Expiring tokens only**, [`LinkFlowError::NoRefreshToken`] otherwise, and the token made is revoked.
//! - **One account, one person**: [`LinkFlowError::AccountTaken`], and the token made is revoked.
//! - **Unlink is revoke, then delete.** A provider that cannot be reached keeps the link
//!   ([`LinkFlowError::ProviderUnavailable`]) unless the caller forces the removal.
//! - **A lease is short and never longer than the token.** [`lease`](LinkFlow::lease) refreshes the token when
//!   it would end within the lease's time, so that `expires_at` of the answer is `now + ttl` and the token is
//!   good until then. A person who never linked is [`LinkFlowError::NotLinked`]; one whose link needs them
//!   again, or whose refresh was refused, is [`LinkFlowError::NeedsRelink`].
//! - **No secret, owner, state, code, id or login in an error, a log line or a `Debug`.**

use std::fmt;
use std::future::Future;

use jiff::{SignedDuration, Timestamp};
use orch_core::{Classify, ErrorClass, UserId};

use crate::links::{AccountLink, LinkProvider};
use crate::tools::ToolSecret;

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

/// The person's access token, leased to one caller for a short time (ADR 0064, the last slice). `Debug`
/// shows the end and not the token; the token is wiped on drop.
#[derive(Clone, PartialEq, Eq)]
pub struct TokenLease {
    token: ToolSecret,
    expires_at: Timestamp,
}

impl TokenLease {
    /// A lease of `token` that ends at `expires_at`.
    pub fn new(token: ToolSecret, expires_at: Timestamp) -> Self {
        TokenLease { token, expires_at }
    }

    /// The token, for the one answer that carries it. Never log it.
    pub fn token(&self) -> &ToolSecret {
        &self.token
    }

    /// When the lease ends: the holder asks again after it.
    pub fn expires_at(&self) -> Timestamp {
        self.expires_at
    }
}

impl fmt::Debug for TokenLease {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenLease")
            .field("token", &"[redacted]")
            .field("expires_at", &self.expires_at)
            .finish()
    }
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
    /// The person has no link for this provider: nothing to lease.
    #[error("the person has not linked an account")]
    NotLinked,
    /// The link needs the person to authorize again (a refresh was refused, or they revoked the
    /// authorization at the provider): nothing to lease until they do.
    #[error("the person's link needs them to authorize again")]
    NeedsRelink,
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
            LinkFlowError::NotConfigured
            | LinkFlowError::UnknownFlow
            | LinkFlowError::NotLinked => ErrorClass::NotFound,
            LinkFlowError::NeedsRelink => ErrorClass::Conflict,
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

    /// Leases the person's access token for `ttl`: the token is refreshed first when it would end within
    /// `ttl` (and always when it ends within the refresh margin), and the lease ends at `now + ttl`. The
    /// caller has been checked by the application; nothing here knows who asked.
    ///
    /// # Errors
    /// [`LinkFlowError::NotLinked`], [`LinkFlowError::NeedsRelink`],
    /// [`LinkFlowError::ProviderUnavailable`] when a refresh could not be made, and
    /// [`LinkFlowError::Unavailable`] when a store fails.
    fn lease(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        ttl: SignedDuration,
        now: Timestamp,
    ) -> impl Future<Output = Result<TokenLease, LinkFlowError>> + Send;
}
