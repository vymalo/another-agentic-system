//! The account-links port: who linked which external account, no secret (ADR 0064, decision 4,
//! ADR 0009).
//!
//! A person links their GitHub account so that the coder can check the person may touch a
//! repository. What is kept **here** is the non-secret fact: the person, the provider, the
//! provider's id and login of the account, the state of the link and two times. **The tokens are not
//! here.** They are sealed in the [`SecretStore`](crate::SecretStore) under a
//! [`SecretServer::link`](crate::SecretServer::link) key, and the authorization that has begun is a
//! [`PendingTarget::Link`](crate::PendingTarget::Link) in the
//! [`PendingAuthorizations`](crate::PendingAuthorizations). The flow that joins the three, and
//! speaks to GitHub, is one adapter crate (`orch-link-github`, slice 3 of ADR 0064).
//!
//! No event of the log records a link and nothing reasons on it (invariant 3, amended by ADR 0064):
//! it is the person's own, as their MCP servers are, and deleting a thread leaves it alone.
//!
//! | Call | Does |
//! |---|---|
//! | [`get`](AccountLinks::get) | The link of a person for a provider; absent is `None`, not an error. |
//! | [`put`](AccountLinks::put) | Links an account to a person, **replacing** the link they had for that provider. |
//! | [`mark_needs_relink`](AccountLinks::mark_needs_relink) | A refused refresh: the link of that account needs the person to authorize again. |
//! | [`remove`](AccountLinks::remove) | Unlinks; idempotent. |
//!
//! # What an implementation owes
//!
//! - **One person, one link per provider; one account, one person.** The pair `(provider, id)` is
//!   held by at most one person. [`put`](AccountLinks::put) of an account another person holds is
//!   [`AccountLinkError::AccountTaken`] and **nothing is written**: the person's own earlier link,
//!   if any, stays as it was. It is one atomic decision, so of any number of people who link one
//!   account at the same time exactly one wins.
//! - **A person reaches only their own link.** Every call is keyed by `(owner, provider)`, so another
//!   person's link is simply not there.
//! - **A new link is a `Linked` one.** [`put`](AccountLinks::put) replaces the person's earlier link
//!   for the provider whatever its state or account (the person authorized again, or another
//!   account); the account they left is free for anybody afterwards.
//! - **`needs_relink` is guarded by the account.** The refresh that failed was of one account's
//!   token. If the person linked another account since, the late mark must not touch the new link:
//!   [`mark_needs_relink`](AccountLinks::mark_needs_relink) changes the row only when it is a
//!   `Linked` link **of that id**, and says whether it did. (A person who linked the *same* account
//!   again in between is not told apart; the next lease of the new token sets the state right.)
//! - **Nothing in an error, a log line or a `Debug` names an owner, an id or a login.**

use std::fmt;
use std::future::Future;
use std::str::FromStr;

use jiff::Timestamp;
use orch_core::{BoxError, Classify, ErrorClass, UserId};

/// The most characters of a login. GitHub's own limit is 39; a little more room for another
/// provider, and little enough to bound a row.
pub const MAX_LOGIN_CHARS: usize = 100;

/// The provider of an external account. **Closed** on purpose (ADR 0004): a new provider is a new
/// variant, and every `match` on it fails to compile until it says what the new one does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum LinkProvider {
    /// GitHub, through the GitHub App's user authorization.
    GitHub,
}

impl LinkProvider {
    /// Every provider.
    pub const ALL: [LinkProvider; 1] = [LinkProvider::GitHub];

    /// The word of the provider in a route, a configuration and a key: `github`.
    pub const fn as_str(self) -> &'static str {
        match self {
            LinkProvider::GitHub => "github",
        }
    }

    /// The provider named `name`, exactly.
    pub fn parse(name: &str) -> Option<LinkProvider> {
        LinkProvider::ALL.into_iter().find(|p| p.as_str() == name)
    }
}

impl fmt::Display for LinkProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for LinkProvider {
    type Err = UnknownProvider;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        LinkProvider::parse(text).ok_or(UnknownProvider)
    }
}

/// The text is not the name of a [`LinkProvider`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a provider of linked accounts")]
pub struct UnknownProvider;

impl Classify for UnknownProvider {
    fn class(&self) -> ErrorClass {
        ErrorClass::Invalid
    }
}

/// The provider's own id of an account (GitHub's numeric id). It is the key of the link: a login can
/// be renamed. `Debug` shows nothing of it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ExternalId(u64);

impl ExternalId {
    /// The id `number`.
    pub const fn new(number: u64) -> Self {
        ExternalId(number)
    }

    /// The number.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Debug for ExternalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ExternalId(…)")
    }
}

/// The login of an external account, for display only (it can be renamed): 1 to
/// [`MAX_LOGIN_CHARS`] characters, none a control character. `Debug` shows nothing of it.
#[derive(Clone, PartialEq, Eq)]
pub struct ExternalLogin(String);

/// The text is not a login: empty, too long, or with a control character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a login is 1 to {MAX_LOGIN_CHARS} characters, none a control character")]
pub struct BadLogin;

impl Classify for BadLogin {
    fn class(&self) -> ErrorClass {
        ErrorClass::Invalid
    }
}

impl ExternalLogin {
    /// Reads a login.
    ///
    /// # Errors
    /// [`BadLogin`] for an empty one, one over [`MAX_LOGIN_CHARS`] characters, or one with a
    /// control character.
    pub fn new(login: &str) -> Result<Self, BadLogin> {
        let chars = login.chars().count();
        if chars == 0 || chars > MAX_LOGIN_CHARS || login.chars().any(char::is_control) {
            return Err(BadLogin);
        }
        Ok(ExternalLogin(login.to_owned()))
    }

    /// The login.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ExternalLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ExternalLogin(…)")
    }
}

/// Where a link stands. A person who never linked, or unlinked, has no link at all: **unlinked is
/// the absence of a row**, not a state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LinkState {
    /// The tokens are sealed and the last refresh worked.
    Linked,
    /// A refresh was refused (the refresh token ended, or the person revoked the authorization at
    /// the provider). The person authorizes again.
    NeedsRelink,
}

impl LinkState {
    /// The word of the state in a route and a column: `linked` or `needs_relink`.
    pub const fn as_str(self) -> &'static str {
        match self {
            LinkState::Linked => "linked",
            LinkState::NeedsRelink => "needs_relink",
        }
    }

    /// The state named `name`, exactly.
    pub fn parse(name: &str) -> Option<LinkState> {
        [LinkState::Linked, LinkState::NeedsRelink]
            .into_iter()
            .find(|s| s.as_str() == name)
    }
}

impl fmt::Display for LinkState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The non-secret facts of one person's link to one provider.
///
/// `Debug` shows the provider and the state and nothing of the person, the id or the login.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountLink {
    owner: UserId,
    provider: LinkProvider,
    id: ExternalId,
    login: ExternalLogin,
    state: LinkState,
    linked_at: Timestamp,
    updated_at: Timestamp,
}

impl AccountLink {
    /// A link as an adapter reads it back from its rows (and as the in-memory store makes one).
    pub fn from_stored(
        owner: UserId,
        provider: LinkProvider,
        id: ExternalId,
        login: ExternalLogin,
        state: LinkState,
        linked_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        AccountLink {
            owner,
            provider,
            id,
            login,
            state,
            linked_at,
            updated_at,
        }
    }

    /// The person.
    pub fn owner(&self) -> &UserId {
        &self.owner
    }

    /// The provider.
    pub fn provider(&self) -> LinkProvider {
        self.provider
    }

    /// The provider's id of the account.
    pub fn id(&self) -> ExternalId {
        self.id
    }

    /// The account's login, for display.
    pub fn login(&self) -> &ExternalLogin {
        &self.login
    }

    /// Where the link stands.
    pub fn state(&self) -> LinkState {
        self.state
    }

    /// When the person linked this account.
    pub fn linked_at(&self) -> Timestamp {
        self.linked_at
    }

    /// When the row last changed (the link, or a mark that it needs the person again).
    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}

impl fmt::Debug for AccountLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountLink")
            .field("provider", &self.provider)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

/// Why the links could not be kept or read. None holds an owner, an id or a login.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AccountLinkError {
    /// Another person already holds that account: one account links to one person. Nothing was
    /// written.
    #[error("that account is linked to another person")]
    AccountTaken,
    /// The store could not be reached or failed. Nothing was changed.
    #[error("the store of account links is unavailable: {detail}")]
    Unavailable {
        /// What was attempted, without owners, ids, logins or URLs.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
}

impl AccountLinkError {
    /// The store failed or could not be reached.
    pub fn unavailable(detail: impl Into<String>) -> Self {
        AccountLinkError::Unavailable {
            detail: detail.into(),
            source: None,
        }
    }

    /// Keeps `source` as the cause of an `Unavailable` error; `AccountTaken` is returned unchanged.
    #[must_use]
    pub fn with_source(self, source: impl Into<BoxError>) -> Self {
        match self {
            AccountLinkError::Unavailable { detail, .. } => AccountLinkError::Unavailable {
                detail,
                source: Some(source.into()),
            },
            taken @ AccountLinkError::AccountTaken => taken,
        }
    }
}

impl Classify for AccountLinkError {
    fn class(&self) -> ErrorClass {
        match self {
            AccountLinkError::AccountTaken => ErrorClass::Conflict,
            AccountLinkError::Unavailable { .. } => ErrorClass::Transient,
        }
    }
}

/// Who linked which external account (no secret). See the module's docs for what an implementation
/// owes. Each call is one atomic decision of the store.
pub trait AccountLinks: Send + Sync + 'static {
    /// The link of `owner` for `provider`; `None` when there is none.
    ///
    /// # Errors
    /// [`AccountLinkError::Unavailable`] when the store fails.
    fn get(
        &self,
        owner: &UserId,
        provider: LinkProvider,
    ) -> impl Future<Output = Result<Option<AccountLink>, AccountLinkError>> + Send;

    /// Links the account `id` (shown as `login`) to `owner` for `provider`, as of `now`: the new
    /// link is `Linked`, with `linked_at` and `updated_at` of `now`, and it **replaces** the link
    /// `owner` had for that provider.
    ///
    /// # Errors
    /// [`AccountLinkError::AccountTaken`] when another person holds `(provider, id)`; nothing is
    /// written. [`AccountLinkError::Unavailable`] when the store fails.
    fn put(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        id: ExternalId,
        login: &ExternalLogin,
        now: Timestamp,
    ) -> impl Future<Output = Result<AccountLink, AccountLinkError>> + Send;

    /// Marks the `Linked` link of `owner` for `provider` as `NeedsRelink`, as of `now`, **only if it
    /// is of the account `id`**. `true` when it changed a row; `false` for no link, a link of
    /// another account, or one that already needs the person.
    ///
    /// # Errors
    /// [`AccountLinkError::Unavailable`] when the store fails.
    fn mark_needs_relink(
        &self,
        owner: &UserId,
        provider: LinkProvider,
        id: ExternalId,
        now: Timestamp,
    ) -> impl Future<Output = Result<bool, AccountLinkError>> + Send;

    /// Removes the link of `owner` for `provider`, and so frees the account. **Idempotent**: `true`
    /// when there was one, `false` when there was none.
    ///
    /// # Errors
    /// [`AccountLinkError::Unavailable`] when the store fails.
    fn remove(
        &self,
        owner: &UserId,
        provider: LinkProvider,
    ) -> impl Future<Output = Result<bool, AccountLinkError>> + Send;
}

/// The store of a deployment that links no accounts (`links` absent from the configuration): every
/// call is [`AccountLinkError::Unavailable`] with a sentence that says why. A caller asks whether
/// linking is configured first and does not call it. It does not pass the conformance suite, which
/// is for the stores that keep.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoAccountLinks;

impl NoAccountLinks {
    fn refuse<T>() -> Result<T, AccountLinkError> {
        Err(AccountLinkError::unavailable(
            "no account can be linked (the links section is absent from the configuration)",
        ))
    }
}

impl AccountLinks for NoAccountLinks {
    async fn get(
        &self,
        _owner: &UserId,
        _provider: LinkProvider,
    ) -> Result<Option<AccountLink>, AccountLinkError> {
        Self::refuse()
    }

    async fn put(
        &self,
        _owner: &UserId,
        _provider: LinkProvider,
        _id: ExternalId,
        _login: &ExternalLogin,
        _now: Timestamp,
    ) -> Result<AccountLink, AccountLinkError> {
        Self::refuse()
    }

    async fn mark_needs_relink(
        &self,
        _owner: &UserId,
        _provider: LinkProvider,
        _id: ExternalId,
        _now: Timestamp,
    ) -> Result<bool, AccountLinkError> {
        Self::refuse()
    }

    async fn remove(
        &self,
        _owner: &UserId,
        _provider: LinkProvider,
    ) -> Result<bool, AccountLinkError> {
        Self::refuse()
    }
}
