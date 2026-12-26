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
//!   permission the person holds *now*, and never `apikey.create` (a key does not make keys), `tools.user.add` or
//!   `account.delete` (a key does not erase an account). A request with no scope is refused: a key holds
//!   what it is given and never everything. Beside permissions a scope may name a place of the maker's own
//!   memory ([`MemoryScope`]), where the deployment has memory on.
//! - **Expiry is required and bounded**: 1 to [`MAX_API_KEY_DAYS`] days, [`DEFAULT_API_KEY_DAYS`] when the
//!   request names none.
//! - **At most [`MAX_ACTIVE_API_KEYS`] keys that are still good** per person.
//!
//! # A key is a credential (ADR 0083, issue #430)
//!
//! [`authenticate_api_key`](App::authenticate_api_key) is what the identity layer asks when the request carries
//! `Authorization: Bearer ak_…`. It reads the key's digest in the store and answers a [`Principal`] that:
//!
//! - **is the key's maker**, with **the roles the maker carried when the key was made** (kept with the key; a
//!   `snapshot` key, the default) or **the maker's current roles** (a `follow` key, from [`PersonRoles`](orch_ports::PersonRoles):
//!   the last set seen on the maker's own credential, refused as an invalid key when none or older than
//!   `auth.followRoles.maxAgeHours`), and **cut to the key's scopes** (`Principal::key_scopes`; the policy does the cutting, see
//!   `orch_authz::Access`). A key holds no permission its scopes do not name, and never `apikey.create`,
//!   `account.delete` or `tools.user.add`;
//! - **ends when the key does** (`expires_at`), so a stream opened with it ends no later;
//! - needs **no DPoP proof**: a key is a bearer secret of 256 random bits, and a proof binds a token to a
//!   key pair a client does not have.
//!
//! A key that was revoked, that expired, that never was and one that is not shaped like a key are all the
//! same [`ApiKeyAuthError::Invalid`], so the answer says nothing of which. A key that cannot be looked up
//! because the store fails is [`ApiKeyAuthError::Unavailable`] (503), never a refusal and never a pass. The
//! shape is checked first, so a request that cannot hold a key never reaches the store.
//!
//! A key's last use is recorded at most once an hour ([`LAST_USED_GRANULARITY`]), best effort: a store that
//! fails to write it does not fail the request.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::SignedDuration;
use orch_core::{Classify, ErrorClass, UserId};
use orch_ports::{
    ApiKey, ApiKeyError, ApiKeyGrant, ApiKeyId, ApiKeyRolesMode, ApiKeys, Clock as _, IdGen,
    KeyDigest, MAX_API_KEY_NAME_CHARS, MAX_API_KEY_ROLE_BYTES, MAX_API_KEY_ROLES,
    MAX_API_KEY_SCOPE_BYTES, MAX_API_KEY_SCOPES, NewApiKey, Ports, Principal, Role,
};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};

use super::App;
use super::memory_scopes::MemoryScope;
use crate::{AppError, Permission, Requester};

/// What this process counts of API keys: `api_keys_created_total{roles_mode}`, `api_keys_revoked_total` and
/// `api_key_auth_total{result}`. No key, person or scope is a label.
#[derive(Debug, Default)]
pub(crate) struct ApiKeyCounters {
    created: [AtomicU64; 2],
    revoked: AtomicU64,
    /// `ok`, `invalid`, `unavailable`.
    auth: [AtomicU64; 3],
}

/// The counters of API keys for this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiKeyStats {
    /// Keys made, by roles mode (`snapshot`, `follow`).
    pub created: [(ApiKeyRolesMode, u64); 2],
    /// Keys revoked by their maker (a key that expires is not counted).
    pub revoked: u64,
    /// Bearers shaped like a key that were checked, by result: `ok`, `invalid` (revoked, expired, unknown, or a
    /// followed maker not seen in time) and `unavailable` (a store failed).
    pub auth: [(&'static str, u64); 3],
}

impl<P: Ports> App<P> {
    /// What this process counted of API keys.
    pub fn api_key_stats(&self) -> ApiKeyStats {
        let c = &self.api_key_counters;
        ApiKeyStats {
            created: [
                (
                    ApiKeyRolesMode::Snapshot,
                    c.created[0].load(Ordering::Relaxed),
                ),
                (
                    ApiKeyRolesMode::Follow,
                    c.created[1].load(Ordering::Relaxed),
                ),
            ],
            revoked: c.revoked.load(Ordering::Relaxed),
            auth: [
                ("ok", c.auth[0].load(Ordering::Relaxed)),
                ("invalid", c.auth[1].load(Ordering::Relaxed)),
                ("unavailable", c.auth[2].load(Ordering::Relaxed)),
            ],
        }
    }

    fn count_key_auth<T>(&self, result: &Result<T, ApiKeyAuthError>) {
        let slot = match result {
            Ok(_) => 0,
            Err(ApiKeyAuthError::Invalid) => 1,
            Err(ApiKeyAuthError::Unavailable) => 2,
        };
        self.api_key_counters.auth[slot].fetch_add(1, Ordering::Relaxed);
    }
}

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The days a key lasts when the request names none.
pub const DEFAULT_API_KEY_DAYS: u32 = 30;
/// The most days a key may last. The agent's hint may name up to ten years; the API caps it here.
pub const MAX_API_KEY_DAYS: u32 = 90;
/// The most keys that are still good a person may have.
pub const MAX_ACTIVE_API_KEYS: usize = 10;
/// The prefix of a key, so a leaked one can be recognised by a scanner.
pub const API_KEY_PREFIX: &str = "ak_";
/// The characters of a key: the prefix and 43 of base64url (256 bits).
pub const API_KEY_LEN: usize = 46;
/// How often a key's last use is written: at most once in this long, however often it is used.
pub const LAST_USED_GRANULARITY: SignedDuration = SignedDuration::from_hours(1);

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
    /// See [`ApiKeys::find`].
    fn find<'a>(
        &'a self,
        digest: &'a KeyDigest,
        now: jiff::Timestamp,
    ) -> Boxed<'a, Result<Option<ApiKeyGrant>, ApiKeyError>>;
    /// See [`ApiKeys::find_by_id`].
    fn find_by_id<'a>(
        &'a self,
        id: ApiKeyId,
        now: jiff::Timestamp,
    ) -> Boxed<'a, Result<Option<ApiKeyGrant>, ApiKeyError>>;
    /// See [`ApiKeys::touch`].
    fn touch<'a>(
        &'a self,
        id: ApiKeyId,
        now: jiff::Timestamp,
        stale_before: jiff::Timestamp,
    ) -> Boxed<'a, Result<bool, ApiKeyError>>;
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
    fn find<'a>(
        &'a self,
        digest: &'a KeyDigest,
        now: jiff::Timestamp,
    ) -> Boxed<'a, Result<Option<ApiKeyGrant>, ApiKeyError>> {
        Box::pin(ApiKeys::find(self, digest, now))
    }
    fn find_by_id<'a>(
        &'a self,
        id: ApiKeyId,
        now: jiff::Timestamp,
    ) -> Boxed<'a, Result<Option<ApiKeyGrant>, ApiKeyError>> {
        Box::pin(ApiKeys::find_by_id(self, id, now))
    }
    fn touch<'a>(
        &'a self,
        id: ApiKeyId,
        now: jiff::Timestamp,
        stale_before: jiff::Timestamp,
    ) -> Boxed<'a, Result<bool, ApiKeyError>> {
        Box::pin(ApiKeys::touch(self, id, now, stale_before))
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

/// How a key stands at a moment: what a firing of a schedule made with it reads.
#[derive(Debug)]
pub(crate) enum KeyStanding {
    /// Not expired. The grant is the key as it is now.
    Good(Box<ApiKeyGrant>),
    /// Past its expiry and not yet purged.
    Expired,
    /// Revoked, purged, never made, or this deployment keeps no keys.
    Gone,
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
    /// A key that follows its maker was asked for, and this deployment cannot know a person's roles (no
    /// `auth.jwt.rolesClaim`), so such a key could never work: 422 `follow_roles_unavailable`.
    #[error("this deployment cannot follow a person's roles: no key can be made that follows them")]
    FollowRolesUnavailable,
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
            ApiKeyRefusal::FollowRolesUnavailable => ErrorClass::Invalid,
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
    /// How the key gets its roles: the maker's at creation ([`ApiKeyRolesMode::Snapshot`], the default) or the
    /// maker's current ones ([`ApiKeyRolesMode::Follow`]).
    pub roles_mode: ApiKeyRolesMode,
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

/// A permission no key may hold, whoever asks: `apikey.create`, `account.delete` and `tools.user.add`.
fn never_for_a_key(permission: Permission) -> bool {
    permission.barred_for_a_key()
}

/// Why a key was not accepted as a credential. Neither holds a key, a digest or a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ApiKeyAuthError {
    /// Not a key this deployment accepts: not shaped like one, never made, revoked or expired. The caller cannot
    /// tell which, and neither can anybody who holds only the answer: 401 `invalid_token`.
    #[error("the API key is not valid")]
    Invalid,
    /// The store of keys cannot be reached: 503, and asking again can help.
    #[error("API keys cannot be checked now")]
    Unavailable,
}

/// Whether `token` is shaped like a key: `ak_` and 43 characters of base64url. Nothing but a key is: the
/// store is never asked about anything else.
fn is_shaped_like_a_key(token: &str) -> bool {
    token.len() == API_KEY_LEN
        && token.starts_with(API_KEY_PREFIX)
        && token.as_bytes()[API_KEY_PREFIX.len()..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_')
}

/// Whether a bearer token is **meant as** an API key: it starts with the prefix. A token that starts with it
/// and is not shaped like a key is refused as a key, never tried as a JWT.
pub fn is_api_key_bearer(token: &str) -> bool {
    token.starts_with(API_KEY_PREFIX)
}

/// The roles of the maker's credential a key keeps: at most [`MAX_API_KEY_ROLES`], those the policy knows
/// first, none longer than [`MAX_API_KEY_ROLE_BYTES`] bytes. Fewer roles is never wider.
fn roles_to_keep(known: &[&Role], claims: &[&Role]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for role in known.iter().chain(claims.iter()) {
        let name = role.as_str();
        if !name.is_empty()
            && name.len() <= MAX_API_KEY_ROLE_BYTES
            && !kept.iter().any(|k| k == name)
        {
            kept.push(name.to_owned());
        }
        if kept.len() == MAX_API_KEY_ROLES {
            break;
        }
    }
    kept
}

impl<P: Ports> App<P> {
    fn api_key_store(&self) -> Result<&Arc<dyn ApiKeyStore>, AppError> {
        self.cfg
            .api_keys
            .as_ref()
            .map(|settings| &settings.store)
            .ok_or(AppError::ApiKey(ApiKeyRefusal::Disabled))
    }

    /// The caller must hold `thread.read` and must not be an API key: a key does not list or revoke keys, so a
    /// leaked read-only key cannot take away its maker's other keys.
    fn person_only(&self, who: &impl Requester) -> Result<(), AppError> {
        let access = self.access(who);
        if access.is_api_key() {
            return Err(AppError::Forbidden {
                permission: Permission::ThreadRead,
                detail: "an API key does not list or revoke API keys".to_owned(),
            });
        }
        if !access.has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        Ok(())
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
            // a place of a memory the person reads themselves needs no permission (ADR 0091)
            let place = MemoryScope::of_key_scope(scope).filter(|_| self.memory_on());
            let reads = match &place {
                Some(place) => self.may_read_memory(who.user(), place).await?,
                None => false,
            };
            let grantable = reads
                || Permission::parse(scope).is_some_and(|permission| {
                    !never_for_a_key(permission) && access.has(permission)
                });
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
        // A key that follows its maker reads the maker's last seen roles: a deployment that keeps none cannot make
        // one that would ever work. The maker's own roles are recorded now, so that the key works at once.
        if request.roles_mode == ApiKeyRolesMode::Follow {
            if !self.person_roles_on() {
                return Err(AppError::ApiKey(ApiKeyRefusal::FollowRolesUnavailable));
            }
            self.record_roles_of(who).await;
        }
        let roles = match request.roles_mode {
            ApiKeyRolesMode::Snapshot => {
                let known: Vec<&Role> = access.roles().collect();
                roles_to_keep(&known, &who.roles())
            }
            // a key that follows keeps none: it reads the maker's current ones at each use
            ApiKeyRolesMode::Follow => Vec::new(),
        };
        let new = NewApiKey {
            id: ApiKeyId(self.ports().ids().new_id()),
            name: name.to_owned(),
            scopes,
            roles,
            roles_mode: request.roles_mode,
            digest: digest_of(secret.expose_secret())?,
            last4,
            created_at: now,
            expires_at,
        };
        let key = store
            .insert(who.user(), &new, MAX_ACTIVE_API_KEYS)
            .await
            .map_err(store_error)?;
        let slot = usize::from(request.roles_mode == ApiKeyRolesMode::Follow);
        self.api_key_counters.created[slot].fetch_add(1, Ordering::Relaxed);
        Ok(CreatedApiKey { key, secret })
    }

    /// The caller's keys, newest first: never a key.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] without `thread.read`; [`AppError::ApiKey`].
    pub async fn my_api_keys(&self, who: &impl Requester) -> Result<Vec<ApiKey>, AppError> {
        self.person_only(who)?;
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
        self.person_only(who)?;
        let gone = self
            .api_key_store()?
            .revoke(who.user(), id)
            .await
            .map_err(store_error)?;
        if !gone {
            return Err(AppError::NotFound);
        }
        self.api_key_counters
            .revoked
            .fetch_add(1, Ordering::Relaxed);
        // The key is gone. Its schedules stop with it (`key_gone`). A failure here does not undo the revoke: the next
        // firing of each finds no key and stops its schedule itself.
        self.stop_schedules_of_key(who.user(), id).await;
        Ok(())
    }

    /// Accepts `token`, a bearer that starts with `ak_`, as a credential (ADR 0083): who made the key, as the
    /// roles it kept cut to its scopes. See the module's docs.
    ///
    /// A deployment that keeps no keys has none to accept: [`ApiKeyAuthError::Invalid`], the same as a key that
    /// was never made.
    ///
    /// # Errors
    /// [`ApiKeyAuthError::Invalid`] for a token that is no good key; [`ApiKeyAuthError::Unavailable`] when the
    /// store fails.
    pub async fn authenticate_api_key(&self, token: &str) -> Result<Principal, ApiKeyAuthError> {
        let result = self.check_api_key(token).await;
        self.count_key_auth(&result);
        result
    }

    async fn check_api_key(&self, token: &str) -> Result<Principal, ApiKeyAuthError> {
        let Some(settings) = self.cfg.api_keys.as_ref() else {
            return Err(ApiKeyAuthError::Invalid);
        };
        if !is_shaped_like_a_key(token) {
            return Err(ApiKeyAuthError::Invalid);
        }
        let digest = digest_of(token).map_err(|_| ApiKeyAuthError::Unavailable)?;
        let now = self.ports().clock().now();
        let grant = settings
            .store
            .find(&digest, now)
            .await
            .map_err(|_| ApiKeyAuthError::Unavailable)?
            .ok_or(ApiKeyAuthError::Invalid)?;
        // Best effort, and rarely: the last use is written when none is recorded or it is an hour old.
        let stale_before = now
            .checked_sub(LAST_USED_GRANULARITY)
            .unwrap_or(jiff::Timestamp::MIN);
        if grant.last_used_at.is_none_or(|at| at <= stale_before)
            && settings
                .store
                .touch(grant.id, now, stale_before)
                .await
                .is_err()
        {
            tracing::debug!("the last use of an API key could not be recorded");
        }
        self.principal_of_grant(&grant, now).await
    }

    /// The person a good key acts as: its maker, with the roles its mode gives (the ones kept with a `snapshot`
    /// key, the maker's current ones for a `follow` key), cut to the key's scopes, ending when the key does.
    /// What an authenticated request and the firing of a schedule made with the key both read.
    ///
    /// # Errors
    /// [`ApiKeyAuthError::Invalid`] for a `follow` key whose maker was not seen within
    /// `auth.followRoles.maxAgeHours`; [`ApiKeyAuthError::Unavailable`] when the store of roles fails.
    pub(crate) async fn principal_of_grant(
        &self,
        grant: &ApiKeyGrant,
        now: jiff::Timestamp,
    ) -> Result<Principal, ApiKeyAuthError> {
        let mut principal = Principal::of(grant.owner.clone());
        principal.email = grant
            .owner
            .as_str()
            .contains('@')
            .then(|| grant.owner.to_string());
        principal.roles = match grant.roles_mode {
            ApiKeyRolesMode::Snapshot => {
                grant.roles.iter().map(|r| Role::new(r.as_str())).collect()
            }
            // The maker's last seen roles, while they are young enough. None, or older than
            // `auth.followRoles.maxAgeHours`, is the same refusal as a revoked key: it says nothing of why.
            ApiKeyRolesMode::Follow => self
                .fresh_person_roles(&grant.owner, now)
                .await
                .map_err(|_| ApiKeyAuthError::Unavailable)?
                .ok_or(ApiKeyAuthError::Invalid)?
                .iter()
                .map(|r| Role::new(r.as_str()))
                .collect(),
        };
        principal.expires_at = Some(grant.expires_at);
        principal.key_scopes = Some(grant.scopes.iter().cloned().collect());
        principal.key_id = Some(grant.id);
        Ok(principal)
    }

    /// How the key `id` stands at `now`: good, expired (its row is still there), or gone (revoked, purged after its
    /// expiry, never made, or no keys in this deployment). What a firing reads to tell `key_expired` from `key_gone`.
    ///
    /// # Errors
    /// [`ApiKeyRefusal::Unavailable`] when the store fails.
    pub(crate) async fn api_key_standing(
        &self,
        id: ApiKeyId,
        now: jiff::Timestamp,
    ) -> Result<KeyStanding, ApiKeyRefusal> {
        let Some(settings) = self.cfg.api_keys.as_ref() else {
            return Ok(KeyStanding::Gone);
        };
        // asked at the epoch, the store answers for a key whatever its expiry; the expiry is compared here
        let grant = settings
            .store
            .find_by_id(id, jiff::Timestamp::UNIX_EPOCH)
            .await
            .map_err(|_| ApiKeyRefusal::Unavailable)?;
        Ok(match grant {
            None => KeyStanding::Gone,
            Some(grant) if grant.expires_at <= now => KeyStanding::Expired,
            Some(grant) => KeyStanding::Good(Box::new(grant)),
        })
    }

    /// The key `id`, when it is still good now: what a schedule made with a key reads. `None` for a key that
    /// is revoked, expired or never was, and in a deployment that keeps no keys.
    ///
    /// # Errors
    /// [`ApiKeyRefusal::Unavailable`] when the store fails.
    pub(crate) async fn good_api_key(
        &self,
        id: ApiKeyId,
    ) -> Result<Option<ApiKeyGrant>, ApiKeyRefusal> {
        let Some(settings) = self.cfg.api_keys.as_ref() else {
            return Ok(None);
        };
        let now = self.ports().clock().now();
        settings
            .store
            .find_by_id(id, now)
            .await
            .map_err(|_| ApiKeyRefusal::Unavailable)
    }

    /// Deletes every key of `owner`, for the erasure of an account. How many there were.
    pub(super) async fn erase_api_keys_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let Some(settings) = self.cfg.api_keys.as_ref() else {
            return Ok(0);
        };
        settings.store.erase_owner(owner).await.map_err(store_error)
    }
}
