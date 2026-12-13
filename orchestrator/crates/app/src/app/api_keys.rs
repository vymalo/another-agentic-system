//! A person's own API keys, as `App` offers them to the routes (ADR 0083, `ApiKeyCreate`; the owner's
//! decision of 2026-12-12, Q38.1: the orchestrator issues them).
//!
//! | Call | Needs | Where the deployment keeps no keys |
//! |---|---|---|
//! | [`create_api_key`](App::create_api_key) | `apikey.create` | 404 `api_keys_disabled` |
//! | [`my_api_keys`](App::my_api_keys) | `thread.read` | 404 `api_keys_disabled` |
//! | [`revoke_api_key`](App::revoke_api_key) | `thread.read` | 404 `api_keys_disabled` |
//!
//! # The key is shown once and never kept
//!
//! [`create_api_key`](App::create_api_key) draws 256 random bits through the [`IdGen`](orch_ports::IdGen)
//! port, writes them as `ak_` and 43 characters of base64url, and gives the store the SHA-256 digest and the
//! last four characters. The key is in the returned [`CreatedApiKey`] and nowhere else: no log line, error or
//! `Debug` shows it, and no later call can return it. A key that was not seen cannot be read again: the
//! person makes another and revokes the first.
//!
//! # What a key may hold, and for how long
//!
//! - **Scopes are permissions, capped by the maker's own** (ADR 0083, decision 4): each scope must be a
//!   permission the person holds *now*, and never `apikey.create` (a key does not make keys) or
//!   `account.delete` (a key does not erase an account). A request with no scope is refused: a key holds
//!   what it is given and never everything.
//! - **Expiry is required and bounded**: 1 to [`MAX_API_KEY_DAYS`] days, [`DEFAULT_API_KEY_DAYS`] when the
//!   request names none.
//! - **At most [`MAX_ACTIVE_API_KEYS`] keys that are still good** per person.
//!
//! No authenticator reads these keys yet: a key is issued, listed and revoked, and accepting one as a
//! credential is a later slice.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::SignedDuration;
use orch_core::{Classify, ErrorClass, UserId};
use orch_ports::{
    ApiKey, ApiKeyError, ApiKeyId, ApiKeys, Clock as _, IdGen, KeyDigest, MAX_API_KEY_NAME_CHARS,
    MAX_API_KEY_SCOPE_BYTES, MAX_API_KEY_SCOPES, NewApiKey, Ports,
};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};

use super::App;
use crate::{AppError, Permission, Requester};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The days a key lasts when the request names none.
pub const DEFAULT_API_KEY_DAYS: u32 = 30;
/// The most days a key may last. The agent's hint may name up to ten years; the API caps it here.
pub const MAX_API_KEY_DAYS: u32 = 90;
/// The most keys that are still good a person may have.
pub const MAX_ACTIVE_API_KEYS: usize = 10;
/// The prefix of a key, so a leaked one can be recognised by a scanner.
pub const API_KEY_PREFIX: &str = "ak_";

/// The store of keys, object safe, so that the application does not carry the adapter's type. Every
/// [`ApiKeys`] is one.
pub trait ApiKeyStore: Send + Sync + 'static {
    /// See [`ApiKeys::insert`].
    fn insert<'a>(
        &'a self,
        owner: &'a UserId,
        key: &'a NewApiKey,
        max_active: usize,
    ) -> Boxed<'a, Result<ApiKey, ApiKeyError>>;
    /// See [`ApiKeys::list`].
    fn list<'a>(&'a self, owner: &'a UserId) -> Boxed<'a, Result<Vec<ApiKey>, ApiKeyError>>;
    /// See [`ApiKeys::revoke`].
    fn revoke<'a>(
        &'a self,
        owner: &'a UserId,
        id: ApiKeyId,
    ) -> Boxed<'a, Result<bool, ApiKeyError>>;
    /// See [`ApiKeys::erase_owner`].
    fn erase_owner<'a>(&'a self, owner: &'a UserId) -> Boxed<'a, Result<u64, ApiKeyError>>;
}

impl<S: ApiKeys> ApiKeyStore for S {
    fn insert<'a>(
        &'a self,
        owner: &'a UserId,
        key: &'a NewApiKey,
        max_active: usize,
    ) -> Boxed<'a, Result<ApiKey, ApiKeyError>> {
        Box::pin(ApiKeys::insert(self, owner, key, max_active))
    }
    fn list<'a>(&'a self, owner: &'a UserId) -> Boxed<'a, Result<Vec<ApiKey>, ApiKeyError>> {
        Box::pin(ApiKeys::list(self, owner))
    }
    fn revoke<'a>(
        &'a self,
        owner: &'a UserId,
        id: ApiKeyId,
    ) -> Boxed<'a, Result<bool, ApiKeyError>> {
        Box::pin(ApiKeys::revoke(self, owner, id))
    }
    fn erase_owner<'a>(&'a self, owner: &'a UserId) -> Boxed<'a, Result<u64, ApiKeyError>> {
        Box::pin(ApiKeys::erase_owner(self, owner))
    }
}

/// The API keys of the application: where they are kept. `None` in [`AppConfig`](crate::AppConfig) (the
/// default): no key is made, and the procedures answer 404 `api_keys_disabled`.
#[derive(Clone)]
pub struct ApiKeySettings {
    store: Arc<dyn ApiKeyStore>,
}

impl ApiKeySettings {
    /// Keys kept in `store`.
    pub fn new(store: impl ApiKeys) -> Self {
        ApiKeySettings {
            store: Arc::new(store),
        }
    }

    /// Keys kept in `store`, which is already shared.
    pub fn shared(store: Arc<dyn ApiKeyStore>) -> Self {
        ApiKeySettings { store }
    }
}

impl fmt::Debug for ApiKeySettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiKeySettings").finish_non_exhaustive()
    }
}

/// Why a request about a person's API keys is refused. None holds a key, a digest or a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ApiKeyRefusal {
    /// The deployment keeps no API keys: 404 `api_keys_disabled`.
    #[error("API keys are not enabled on this deployment")]
    Disabled,
    /// A scope is a permission the person does not hold, or one a key may never hold: 422
    /// `scope_not_grantable`.
    #[error("a scope is not a permission this person may give a key")]
    ScopeNotGrantable,
    /// The person has the most keys there may be: 409 `too_many_api_keys`.
    #[error("a person has at most {limit} API keys that are still good")]
    TooMany {
        /// The limit.
        limit: usize,
    },
    /// The store cannot be reached now: 503, and asking again can help.
    #[error("API keys cannot be kept now")]
    Unavailable,
}

impl Classify for ApiKeyRefusal {
    fn class(&self) -> ErrorClass {
        match self {
            ApiKeyRefusal::Disabled => ErrorClass::NotFound,
            ApiKeyRefusal::ScopeNotGrantable => ErrorClass::Invalid,
            ApiKeyRefusal::TooMany { .. } => ErrorClass::Rejected,
            ApiKeyRefusal::Unavailable => ErrorClass::Transient,
        }
    }
}

/// What a person sends to make a key.
#[derive(Debug, Clone)]
pub struct ApiKeyRequest {
    /// What the person calls it.
    pub name: String,
    /// The permissions the key holds.
    pub scopes: Vec<String>,
    /// How many days it lasts: [`DEFAULT_API_KEY_DAYS`] when `None`.
    pub expires_in_days: Option<u32>,
}

/// A key just made: the only value that holds it. `Debug` shows nothing of the key.
pub struct CreatedApiKey {
    /// What the store kept: never the key.
    pub key: ApiKey,
    secret: SecretString,
}

impl CreatedApiKey {
    /// The key, to be written into the one answer that shows it.
    pub fn secret(&self) -> &str {
        self.secret.expose_secret()
    }
}

impl fmt::Debug for CreatedApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreatedApiKey")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

/// The key a person is shown: `ak_` and the 32 bytes as base64url.
fn make_secret(ids: &dyn IdGen) -> SecretString {
    let mut bytes = [0_u8; 32];
    bytes[..16].copy_from_slice(&ids.new_token_bytes());
    bytes[16..].copy_from_slice(&ids.new_token_bytes());
    SecretString::from(format!("{API_KEY_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes)))
}

/// The SHA-256 digest of a key, as the store keeps it.
fn digest_of(secret: &str) -> Result<KeyDigest, AppError> {
    let hash = Sha256::digest(secret.as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in hash {
        hex.push(char::from(b"0123456789abcdef"[usize::from(byte >> 4)]));
        hex.push(char::from(b"0123456789abcdef"[usize::from(byte & 0xf)]));
    }
    KeyDigest::from_hex(&hex).map_err(|_| AppError::internal("a key digest is not a digest"))
}

fn store_error(error: ApiKeyError) -> AppError {
    match error {
        ApiKeyError::TooMany { limit } => AppError::ApiKey(ApiKeyRefusal::TooMany { limit }),
        _ => AppError::ApiKey(ApiKeyRefusal::Unavailable),
    }
}

/// A permission no key may hold, whoever asks.
fn never_for_a_key(permission: Permission) -> bool {
    matches!(
        permission,
        Permission::ApiKeyCreate | Permission::AccountDelete
    )
}

impl<P: Ports> App<P> {
    fn api_key_store(&self) -> Result<&Arc<dyn ApiKeyStore>, AppError> {
        self.cfg
            .api_keys
            .as_ref()
            .map(|settings| &settings.store)
            .ok_or(AppError::ApiKey(ApiKeyRefusal::Disabled))
    }

    /// Whether this deployment keeps API keys: what the web is told, so that it offers the component.
    pub fn api_keys_enabled(&self) -> bool {
        self.cfg.api_keys.is_some()
    }

    /// Makes an API key for the caller and returns it **once**.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `apikey.create`; [`AppError::ApiKey`] for a deployment that keeps no
    /// keys, a scope that may not be given, ten keys already, or a store that fails; [`AppError::Invalid`]
    /// for a name, a scope or an expiry of the wrong shape.
    pub async fn create_api_key(
        &self,
        who: &impl Requester,
        request: ApiKeyRequest,
    ) -> Result<CreatedApiKey, AppError> {
        if !self.access(who).has(Permission::ApiKeyCreate) {
            return Err(AppError::missing_permission(Permission::ApiKeyCreate));
        }
        let store = self.api_key_store()?;
        let name = request.name.trim();
        if name.is_empty()
            || name.chars().count() > MAX_API_KEY_NAME_CHARS
            || name.chars().any(char::is_control)
        {
            return Err(AppError::Invalid(format!(
                "a name is 1 to {MAX_API_KEY_NAME_CHARS} characters with no control character"
            )));
        }
        let mut scopes: Vec<String> = Vec::new();
        for scope in &request.scopes {
            if scope.is_empty()
                || scope.len() > MAX_API_KEY_SCOPE_BYTES
                || !scope
                    .bytes()
                    .all(|b| (0x21..=0x7e).contains(&b) && b != b'"' && b != b'\\')
            {
                return Err(AppError::Invalid(
                    "a scope is a permission name: visible ASCII with no space, quote or backslash"
                        .to_owned(),
                ));
            }
            if !scopes.contains(scope) {
                scopes.push(scope.clone());
            }
        }
        if scopes.is_empty() || scopes.len() > MAX_API_KEY_SCOPES {
            return Err(AppError::Invalid(format!(
                "a key holds 1 to {MAX_API_KEY_SCOPES} scopes"
            )));
        }
        // the cap: only what the person holds now, and never what a key may not hold
        let access = self.access(who);
        for scope in &scopes {
            let grantable = Permission::parse(scope)
                .is_some_and(|permission| !never_for_a_key(permission) && access.has(permission));
            if !grantable {
                return Err(AppError::ApiKey(ApiKeyRefusal::ScopeNotGrantable));
            }
        }
        let days = request.expires_in_days.unwrap_or(DEFAULT_API_KEY_DAYS);
        if !(1..=MAX_API_KEY_DAYS).contains(&days) {
            return Err(AppError::Invalid(format!(
                "a key lasts 1 to {MAX_API_KEY_DAYS} days"
            )));
        }
        let now = self.ports().clock().now();
        let expires_at = now
            .checked_add(SignedDuration::from_hours(i64::from(days) * 24))
            .map_err(|_| AppError::internal("the expiry of an API key is out of range"))?;
        let secret = make_secret(self.ports().ids());
        let last4: String = {
            let text = secret.expose_secret();
            text[text.len() - 4..].to_owned()
        };
        let new = NewApiKey {
            id: ApiKeyId(self.ports().ids().new_id()),
            name: name.to_owned(),
            scopes,
            digest: digest_of(secret.expose_secret())?,
            last4,
            created_at: now,
            expires_at,
        };
        let key = store
            .insert(who.user(), &new, MAX_ACTIVE_API_KEYS)
            .await
            .map_err(store_error)?;
        Ok(CreatedApiKey { key, secret })
    }

    /// The caller's keys, newest first: never a key.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `thread.read`; [`AppError::ApiKey`].
    pub async fn my_api_keys(&self, who: &impl Requester) -> Result<Vec<ApiKey>, AppError> {
        if !self.access(who).has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        self.api_key_store()?
            .list(who.user())
            .await
            .map_err(store_error)
    }

    /// Revokes the caller's key: it is deleted. A key of another person, one that is gone and one that never
    /// was are the same [`AppError::NotFound`].
    ///
    /// # Errors
    /// [`AppError::NotFound`]; [`AppError::Forbidden`] without `thread.read`; [`AppError::ApiKey`].
    pub async fn revoke_api_key(&self, who: &impl Requester, id: ApiKeyId) -> Result<(), AppError> {
        if !self.access(who).has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        let gone = self
            .api_key_store()?
            .revoke(who.user(), id)
            .await
            .map_err(store_error)?;
        if gone {
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }

    /// Deletes every key of `owner`, for the erasure of an account. How many there were.
    pub(super) async fn erase_api_keys_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let Some(settings) = self.cfg.api_keys.as_ref() else {
            return Ok(0);
        };
        settings.store.erase_owner(owner).await.map_err(store_error)
    }
}
