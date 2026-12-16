//! The API-keys port: the keys a person made for themselves, each kept as a digest and never as itself
//! (ADR 0083, `ApiKeyCreate`; ADR 0009).
//!
//! A person asks the orchestrator for a key. The application makes 32 random bytes, shows them **once**
//! in the answer of that one call, and hands this store only what cannot be turned back into the key:
//! the SHA-256 digest of the key, its last four characters and the facts a person lists (a name, the
//! scopes, two times). **No column can hold a key**, and nothing of an error or a `Debug` shows a digest.
//!
//! | Call | Does |
//! |---|---|
//! | [`insert`](ApiKeys::insert) | Keeps a new key, **after** it takes the person's expired keys away and counts the rest. |
//! | [`list`](ApiKeys::list) | The person's keys, newest first; never a digest. |
//! | [`revoke`](ApiKeys::revoke) | Deletes one of the person's keys. A key that is gone cannot be told from one that never was. |
//! | [`erase_owner`](ApiKeys::erase_owner) | Deletes every key of a person (the erasure of an account, ADR 0098). Idempotent. |
//! | [`find`](ApiKeys::find) | The key a presented digest names, when it is still good: what the authenticator reads. |
//! | [`find_by_id`](ApiKeys::find_by_id) | The key an id names, when it is still good: what a schedule made with a key reads. |
//! | [`touch`](ApiKeys::touch) | Records a use of a key, at most once in a while. |
//!
//! # What an implementation owes
//!
//! - **A person reaches only their own keys.** Every call is keyed by the owner, so another person's key is
//!   simply not there: `revoke` of it is `false`.
//! - **The cap is one atomic decision.** [`insert`](ApiKeys::insert) counts the keys that are still good
//!   (not expired at the new key's `created_at`) and refuses with [`ApiKeyError::TooMany`] when the
//!   person already has `max_active`; of any number of calls at once, no more than `max_active` are kept.
//! - **Revoking deletes.** A revoked key leaves no row to read, so [`find`](ApiKeys::find), which looks a
//!   key up by its digest, finds nothing. An expired key is not found either, and is told apart from a
//!   key that never was by nothing: the caller cannot say which it was.
//! - **A use is recorded cheaply.** [`touch`](ApiKeys::touch) writes only when the last recorded use is
//!   older than the caller says, so a busy key costs one write in a while and not one per request.
//! - **Nothing in an error, a log line or a `Debug` names an owner, a digest or a key.**

use std::fmt;
use std::future::Future;

use jiff::Timestamp;
use orch_core::{BoxError, Classify, ErrorClass, UserId};
use uuid::Uuid;

/// The most characters of a key's name.
pub const MAX_API_KEY_NAME_CHARS: usize = 80;
/// The most scopes a key may hold.
pub const MAX_API_KEY_SCOPES: usize = 32;
/// The most bytes of one scope (the bound of an OAuth scope here, ADR 0046).
pub const MAX_API_KEY_SCOPE_BYTES: usize = 128;

/// The most roles a key keeps of its maker's.
pub const MAX_API_KEY_ROLES: usize = 64;
/// The most bytes of one role a key keeps (the bound of a role name in a token here).
pub const MAX_API_KEY_ROLE_BYTES: usize = 256;

/// How a key gets its roles (draft ADR amendment to ADR 0083; the design "API key roles and schedule binding").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ApiKeyRolesMode {
    /// The roles the maker's credential carried when the key was made, kept with the key. The default.
    #[default]
    Snapshot,
    /// The maker's current roles: the last set seen on the maker's own credential ([`PersonRoles`](crate::PersonRoles)),
    /// read at each use. No roles are kept with the key.
    Follow,
}

impl ApiKeyRolesMode {
    /// The wire and column word: `snapshot` or `follow`.
    pub fn as_str(self) -> &'static str {
        match self {
            ApiKeyRolesMode::Snapshot => "snapshot",
            ApiKeyRolesMode::Follow => "follow",
        }
    }

    /// The mode a word names, or `None` for any other text.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "snapshot" => Some(ApiKeyRolesMode::Snapshot),
            "follow" => Some(ApiKeyRolesMode::Follow),
            _ => None,
        }
    }
}

/// The id of a key: not secret, and what a person revokes it by.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct ApiKeyId(pub Uuid);

impl fmt::Display for ApiKeyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The SHA-256 digest of a key: 64 lowercase hexadecimal characters. A key holds 256 bits of randomness, so
/// a plain digest is enough: there is nothing to guess and nothing to slow down. The store compares it and
/// keeps it; it cannot recover the key. `Debug` shows nothing of it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct KeyDigest(String);

/// The text is not a digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a digest is 64 lowercase hexadecimal characters")]
pub struct BadDigest;

impl KeyDigest {
    /// The digest of the hexadecimal text `hex`.
    ///
    /// # Errors
    /// [`BadDigest`] when it is not 64 lowercase hexadecimal characters.
    pub fn from_hex(hex: &str) -> Result<Self, BadDigest> {
        let ok = hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !ok {
            return Err(BadDigest);
        }
        Ok(KeyDigest(hex.to_owned()))
    }

    /// The digest as hexadecimal text, for a column.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for KeyDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KeyDigest(..)")
    }
}

/// A key to keep. The application made the key and shows it once; this is all the store gets of it.
#[derive(Debug, Clone)]
pub struct NewApiKey {
    /// The id to give it.
    pub id: ApiKeyId,
    /// What the person calls it: 1 to [`MAX_API_KEY_NAME_CHARS`] characters, none a control character.
    pub name: String,
    /// What it may do: at most [`MAX_API_KEY_SCOPES`] scopes of visible ASCII with no space, quote or
    /// backslash, each at most [`MAX_API_KEY_SCOPE_BYTES`] bytes. Never empty.
    pub scopes: Vec<String>,
    /// The roles the maker's credential carried when the key was made, as the identity provider spelled
    /// them (at most [`MAX_API_KEY_ROLES`], each at most [`MAX_API_KEY_ROLE_BYTES`] bytes). The key acts
    /// as these roles cut to its scopes (ADR 0083), so a key is no wider than its maker was.
    pub roles: Vec<String>,
    /// How the key gets its roles. With [`ApiKeyRolesMode::Follow`], `roles` is empty.
    pub roles_mode: ApiKeyRolesMode,
    /// The digest of the key.
    pub digest: KeyDigest,
    /// The key's last four characters, shown in the list so a person can tell their keys apart.
    pub last4: String,
    /// When it was made.
    pub created_at: Timestamp,
    /// When it stops being good. Always set: no key lives for ever.
    pub expires_at: Timestamp,
}

/// A key as a read returns it: never the key and never its digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiKey {
    /// The id.
    pub id: ApiKeyId,
    /// The name the person gave it.
    pub name: String,
    /// What it may do.
    pub scopes: Vec<String>,
    /// The key's last four characters.
    pub last4: String,
    /// How it gets its roles.
    pub roles_mode: ApiKeyRolesMode,
    /// When it was made.
    pub created_at: Timestamp,
    /// When it stops being good.
    pub expires_at: Timestamp,
}

/// A good key as the authenticator reads it: who made it, the roles it acts as and what it may do. Never the
/// key and never its digest. `Debug` shows neither the owner nor the roles.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKeyGrant {
    /// The key's id.
    pub id: ApiKeyId,
    /// The person who made it, and whom it acts as.
    pub owner: UserId,
    /// The roles its maker's credential carried when it was made: empty for a key that follows its maker.
    pub roles: Vec<String>,
    /// How it gets its roles: kept (`snapshot`) or the maker's current ones (`follow`).
    pub roles_mode: ApiKeyRolesMode,
    /// The permissions it may use, by name.
    pub scopes: Vec<String>,
    /// When it stops being good.
    pub expires_at: Timestamp,
    /// When a use was last recorded, if one was.
    pub last_used_at: Option<Timestamp>,
}

impl fmt::Debug for ApiKeyGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiKeyGrant")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Why a call of the store failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ApiKeyError {
    /// The person already has the most keys there may be; nothing was written.
    #[error("a person has at most {limit} keys that are still good")]
    TooMany {
        /// The limit the call was given.
        limit: usize,
    },
    /// The store could not be reached or failed. Nothing was changed.
    #[error("the store of API keys is unavailable: {detail}")]
    Unavailable {
        /// What was attempted, without owners, digests or keys.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
}

impl ApiKeyError {
    /// The store failed or could not be reached.
    pub fn unavailable(detail: impl Into<String>) -> Self {
        ApiKeyError::Unavailable {
            detail: detail.into(),
            source: None,
        }
    }

    /// Keeps `source` as the cause of an `Unavailable` error; `TooMany` is returned unchanged.
    #[must_use]
    pub fn with_source(self, source: impl Into<BoxError>) -> Self {
        match self {
            ApiKeyError::Unavailable { detail, .. } => ApiKeyError::Unavailable {
                detail,
                source: Some(source.into()),
            },
            other @ ApiKeyError::TooMany { .. } => other,
        }
    }
}

impl Classify for ApiKeyError {
    fn class(&self) -> ErrorClass {
        match self {
            ApiKeyError::TooMany { .. } => ErrorClass::Rejected,
            ApiKeyError::Unavailable { .. } => ErrorClass::Transient,
        }
    }
}

/// The keys people made for themselves. See the module's docs for what an implementation owes.
pub trait ApiKeys: Send + Sync + 'static {
    /// Keeps `key` for `owner`: first the owner's keys that are expired at `key.created_at` are deleted, then
    /// the rest are counted, and the key is kept only when there are fewer than `max_active`.
    ///
    /// # Errors
    /// [`ApiKeyError::TooMany`] when the owner has `max_active` keys that are still good (nothing is
    /// written). [`ApiKeyError::Unavailable`] when the store fails.
    fn insert(
        &self,
        owner: &UserId,
        key: &NewApiKey,
        max_active: usize,
    ) -> impl Future<Output = Result<ApiKey, ApiKeyError>> + Send;

    /// The keys of `owner`, newest first.
    ///
    /// # Errors
    /// [`ApiKeyError::Unavailable`] when the store fails.
    fn list(&self, owner: &UserId)
    -> impl Future<Output = Result<Vec<ApiKey>, ApiKeyError>> + Send;

    /// Deletes the key `id` of `owner`. `true` when there was one, `false` for a key that is gone, that never
    /// was, or that is another person's.
    ///
    /// # Errors
    /// [`ApiKeyError::Unavailable`] when the store fails.
    fn revoke(
        &self,
        owner: &UserId,
        id: ApiKeyId,
    ) -> impl Future<Output = Result<bool, ApiKeyError>> + Send;

    /// Deletes every key of `owner`; how many there were. Idempotent.
    ///
    /// # Errors
    /// [`ApiKeyError::Unavailable`] when the store fails.
    fn erase_owner(&self, owner: &UserId) -> impl Future<Output = Result<u64, ApiKeyError>> + Send;

    /// The key whose digest is `digest`, when it is still good at `now` (`expires_at > now`). A key that was
    /// revoked, that expired or that never was is the same `None`.
    ///
    /// # Errors
    /// [`ApiKeyError::Unavailable`] when the store fails.
    fn find(
        &self,
        digest: &KeyDigest,
        now: Timestamp,
    ) -> impl Future<Output = Result<Option<ApiKeyGrant>, ApiKeyError>> + Send;

    /// The key `id`, when it is still good at `now` (`expires_at > now`): what a schedule made with a key reads at
    /// each firing. A key that was revoked, that expired or that never was is the same `None`.
    ///
    /// # Errors
    /// [`ApiKeyError::Unavailable`] when the store fails.
    fn find_by_id(
        &self,
        id: ApiKeyId,
        now: Timestamp,
    ) -> impl Future<Output = Result<Option<ApiKeyGrant>, ApiKeyError>> + Send;

    /// Records that the key `id` was used at `now`, **only** when no use is recorded or the recorded one
    /// is at or before `stale_before`. `true` when it wrote. A key that is gone is `false`.
    ///
    /// # Errors
    /// [`ApiKeyError::Unavailable`] when the store fails.
    fn touch(
        &self,
        id: ApiKeyId,
        now: Timestamp,
        stale_before: Timestamp,
    ) -> impl Future<Output = Result<bool, ApiKeyError>> + Send;
}
