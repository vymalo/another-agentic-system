//! A person's own model key, as the application serves it: the service behind `setMyModelKey`,
//! `listMyModelKeyProviders`, `deleteMyModelKey` and `setMyModelKeyCap`.
//!
//! # What it does
//!
//! - **Off by default.** An application with no [`ModelKeyService`] answers [`ModelKeyRefusal::Off`]
//!   (`model_keys_off`) to every call.
//! - **The key is written once and never read.** [`set`](ModelKeyService::set) checks the shape, writes the key to
//!   the vault ([`ModelKeyVault`], which has no read), asks the model gateway to check that version against the
//!   provider and, on a pass, keeps a row (the version, the state, the models the check listed). On a failure it
//!   destroys the version it wrote, and an earlier key keeps serving. No answer, row, event or error holds the
//!   key, a part of it or a hash.
//! - **The gateway is the one reader**, for the person's own Kombis and own chats. What it does with a call on the
//!   key (whose run may use it, the daily cap, the tokens it meters at no fee) is its own; this service tells it
//!   which version to serve, which cap to hold and when to forget.
//! - **Every call names the person**: another person's key is never listed, changed or used.
//! - **A person's own models** (`own/{provider}/{model}`) are the models of the keys that are `ready`
//!   ([`own_models`](ModelKeyService::own_models)); a Kombi's form may name one only for its owner.
//!
//! The ports are erased once, at the composition root, as the cloud agent service erases its own.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use futures::future::BoxFuture;
use orch_core::{
    ErrorClass, ModelKeyState, ProviderId, Timestamp, UserId, check_daily_cap, check_key_shape,
    own_model_id, parse_own_model,
};
use orch_ports::{
    KeyCheckFailure, ModelKeyEvent, ModelKeyEventKind, ModelKeyGateway, ModelKeyGatewayError,
    ModelKeyRow, ModelKeyStore, ModelKeyStoreError, ModelKeyVault, ModelKeyVaultError, Principal,
    SecretMaterial,
};

use crate::error::AppError;

/// What a deployment sets for its people's own model keys.
#[derive(Debug, Clone)]
pub struct ModelKeySettings {
    /// The closed list of providers a key may be set for. Each is a provider the gateway has an adapter and a
    /// fixed host for; there is no address a person may name.
    pub providers: BTreeSet<ProviderId>,
}

impl ModelKeySettings {
    /// Settings over `providers`.
    pub fn new(providers: BTreeSet<ProviderId>) -> Self {
        ModelKeySettings { providers }
    }
}

/// Why a model key call was refused. Each is the caller's to act on; none holds a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ModelKeyRefusal {
    /// The deployment has no `ownKeys` section (`model_keys_off`).
    #[error("this deployment does not offer your own model key")]
    Off,
    /// A field breaks its rule (`model_key_invalid`): `provider`, `key` or `dailyTokens`.
    #[error("a field of the model key request breaks its rule")]
    Invalid {
        /// The field, in the wire's spelling.
        field: &'static str,
    },
    /// The provider did not accept the key (`model_key_refused`), with the class.
    #[error("the provider did not accept the key")]
    Refused(KeyCheckFailure),
    /// The person has no key of that provider (`model_key_not_found`).
    #[error("no such model key")]
    NotFound,
    /// The vault, the gateway or the store could not be reached; the call may be repeated.
    #[error("the model key service is unavailable")]
    Unavailable,
    /// The vault refused the orchestrator, or failed in a way retrying does not fix: the deployment's fault.
    #[error("the model key vault refused the orchestrator")]
    VaultRefused,
}

impl ModelKeyRefusal {
    /// The closed code of the refusal, as the wire spells it; a failure of the deployment has none.
    pub fn code(&self) -> &'static str {
        match self {
            ModelKeyRefusal::Off => "model_keys_off",
            ModelKeyRefusal::Invalid { .. } => "model_key_invalid",
            ModelKeyRefusal::Refused(_) => "model_key_refused",
            ModelKeyRefusal::NotFound => "model_key_not_found",
            ModelKeyRefusal::Unavailable | ModelKeyRefusal::VaultRefused => "",
        }
    }

    /// The class of a [`Refused`](Self::Refused) key (`auth`, `quota`, `unreachable`).
    pub fn class_word(&self) -> Option<&'static str> {
        match self {
            ModelKeyRefusal::Refused(class) => Some(class.as_str()),
            _ => None,
        }
    }

    /// The class a caller decides from.
    pub fn class(&self) -> ErrorClass {
        match self {
            ModelKeyRefusal::Off => ErrorClass::Unsupported,
            ModelKeyRefusal::Invalid { .. } => ErrorClass::Invalid,
            ModelKeyRefusal::Refused(_) => ErrorClass::Rejected,
            ModelKeyRefusal::NotFound => ErrorClass::NotFound,
            ModelKeyRefusal::Unavailable => ErrorClass::Transient,
            ModelKeyRefusal::VaultRefused => ErrorClass::Internal,
        }
    }
}

impl From<ModelKeyRefusal> for AppError {
    fn from(refusal: ModelKeyRefusal) -> Self {
        AppError::ModelKey(refusal)
    }
}

/// Where a provider's line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelKeyStateView {
    /// The person set no key of this provider.
    None,
    /// The gateway checked the key and serves it.
    Ready,
    /// The provider refused a call on the key: the person sees "Your key stopped working".
    Refused,
}

impl ModelKeyStateView {
    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            ModelKeyStateView::None => "none",
            ModelKeyStateView::Ready => "ready",
            ModelKeyStateView::Refused => "refused",
        }
    }
}

/// A provider's line as its person sees it: masked information only. There is no field that could hold a key.
#[derive(Clone, PartialEq, Eq)]
pub struct ModelKeyView {
    /// The provider.
    pub provider: String,
    /// Where the key is.
    pub state: ModelKeyStateView,
    /// When the key was set, when there is one.
    pub set_at: Option<Timestamp>,
    /// When a call last used it.
    pub last_used_at: Option<Timestamp>,
    /// The ids of the models the key unlocks (`own/{provider}/{model}`).
    pub models: Vec<String>,
    /// The day's cap in tokens; `None`: no cap.
    pub daily_cap_tokens: Option<u64>,
}

impl fmt::Debug for ModelKeyView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModelKeyView")
            .field("provider", &self.provider)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl ModelKeyView {
    fn none(provider: &ProviderId) -> Self {
        ModelKeyView {
            provider: provider.to_string(),
            state: ModelKeyStateView::None,
            set_at: None,
            last_used_at: None,
            models: Vec::new(),
            daily_cap_tokens: None,
        }
    }

    fn of(row: &ModelKeyRow) -> Self {
        ModelKeyView {
            provider: row.provider.to_string(),
            state: match row.state {
                ModelKeyState::Ready => ModelKeyStateView::Ready,
                ModelKeyState::Refused => ModelKeyStateView::Refused,
            },
            set_at: Some(row.set_at),
            last_used_at: row.last_used_at,
            models: row
                .models
                .iter()
                .map(|m| own_model_id(row.provider.as_str(), m))
                .collect(),
            daily_cap_tokens: row.daily_cap_tokens,
        }
    }
}

/// The service behind the four procedures. Cheap to clone.
#[derive(Clone)]
pub struct ModelKeyService {
    inner: Arc<dyn Erased>,
}

impl fmt::Debug for ModelKeyService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModelKeyService").finish_non_exhaustive()
    }
}

trait Erased: Send + Sync {
    fn set<'a>(
        &'a self,
        who: &'a Principal,
        provider: &'a str,
        key: &'a SecretMaterial,
        at: Timestamp,
    ) -> BoxFuture<'a, Result<ModelKeyView, AppError>>;

    fn list<'a>(&'a self, who: &'a Principal)
    -> BoxFuture<'a, Result<Vec<ModelKeyView>, AppError>>;

    fn delete<'a>(
        &'a self,
        who: &'a Principal,
        provider: &'a str,
        at: Timestamp,
    ) -> BoxFuture<'a, Result<(), AppError>>;

    fn set_cap<'a>(
        &'a self,
        who: &'a Principal,
        provider: &'a str,
        cap: Option<u64>,
        at: Timestamp,
    ) -> BoxFuture<'a, Result<ModelKeyView, AppError>>;

    fn own_models<'a>(&'a self, owner: &'a UserId) -> BoxFuture<'a, Result<Vec<String>, AppError>>;
}

struct Service<S, V, G> {
    store: S,
    vault: V,
    gateway: G,
    settings: ModelKeySettings,
}

impl ModelKeyService {
    /// The service over a store of rows, the vault (write only) and the gateway.
    pub fn new<S: ModelKeyStore, V: ModelKeyVault, G: ModelKeyGateway>(
        store: S,
        vault: V,
        gateway: G,
        settings: ModelKeySettings,
    ) -> Self {
        ModelKeyService {
            inner: Arc::new(Service {
                store,
                vault,
                gateway,
                settings,
            }),
        }
    }

    /// Sets, or replaces, `who`'s key of `provider`: checks the shape, writes it to the vault, has the gateway
    /// check it and keeps the row.
    ///
    /// # Errors
    /// [`ModelKeyRefusal::Invalid`] for a provider that is not in the deployment's list or a key that is not
    /// 8 to 512 printable characters, [`ModelKeyRefusal::Refused`] when the provider does not accept it, and
    /// the failures of the vault, the gateway and the store.
    pub async fn set(
        &self,
        who: &Principal,
        provider: &str,
        key: &SecretMaterial,
        at: Timestamp,
    ) -> Result<ModelKeyView, AppError> {
        self.inner.set(who, provider, key, at).await
    }

    /// Every provider of the deployment, with the person's line of each.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn list(&self, who: &Principal) -> Result<Vec<ModelKeyView>, AppError> {
        self.inner.list(who).await
    }

    /// Deletes `who`'s key of `provider`: the vault, the gateway and the row. Deleting a key that is not
    /// there is a success.
    ///
    /// # Errors
    /// [`ModelKeyRefusal::Invalid`] for a provider that is not in the list, and the failures of the vault and
    /// the store.
    pub async fn delete(
        &self,
        who: &Principal,
        provider: &str,
        at: Timestamp,
    ) -> Result<(), AppError> {
        self.inner.delete(who, provider, at).await
    }

    /// Sets, or clears with `None`, the day's token cap of `who`'s key of `provider`.
    ///
    /// # Errors
    /// [`ModelKeyRefusal::Invalid`] for a cap that is not above zero, [`ModelKeyRefusal::NotFound`] when the
    /// person has no key of the provider, and the failures of the gateway and the store.
    pub async fn set_cap(
        &self,
        who: &Principal,
        provider: &str,
        cap: Option<u64>,
        at: Timestamp,
    ) -> Result<ModelKeyView, AppError> {
        self.inner.set_cap(who, provider, cap, at).await
    }

    /// The ids of the models the person's `ready` keys unlock, `own/{provider}/{model}`.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn own_models(&self, owner: &UserId) -> Result<Vec<String>, AppError> {
        self.inner.own_models(owner).await
    }

    /// Whether `model` is an own model the person's `ready` keys unlock. No one else's key unlocks it.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn owns_model(&self, owner: &UserId, model: &str) -> Result<bool, AppError> {
        if parse_own_model(model).is_none() {
            return Ok(false);
        }
        Ok(self.own_models(owner).await?.iter().any(|m| m == model))
    }
}

fn store_error(error: ModelKeyStoreError) -> AppError {
    match error {
        ModelKeyStoreError::Unavailable { .. } => ModelKeyRefusal::Unavailable.into(),
        other => AppError::from(orch_ports::StoreError::internal(other.to_string())),
    }
}

fn vault_error(error: ModelKeyVaultError) -> AppError {
    match error {
        ModelKeyVaultError::Unavailable => ModelKeyRefusal::Unavailable.into(),
        _ => ModelKeyRefusal::VaultRefused.into(),
    }
}

fn gateway_error(error: ModelKeyGatewayError) -> AppError {
    match error {
        ModelKeyGatewayError::Check(class) => ModelKeyRefusal::Refused(class).into(),
        _ => ModelKeyRefusal::Unavailable.into(),
    }
}

impl<S: ModelKeyStore, V: ModelKeyVault, G: ModelKeyGateway> Service<S, V, G> {
    fn provider(&self, text: &str) -> Result<ProviderId, ModelKeyRefusal> {
        ProviderId::parse(text)
            .ok()
            .filter(|p| self.settings.providers.contains(p))
            .ok_or(ModelKeyRefusal::Invalid { field: "provider" })
    }

    async fn event(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        kind: ModelKeyEventKind,
        at: Timestamp,
    ) {
        let event = ModelKeyEvent {
            provider: provider.clone(),
            kind,
            at,
        };
        if self.store.record(owner, &event).await.is_err() {
            tracing::warn!(
                kind = kind.as_str(),
                "a line of the model key trail was not kept"
            );
        }
    }

    /// Destroys a version that was written and will not be served. A failure leaves a version of a key
    /// nobody serves; it is logged without the key, and the call's own answer stands.
    async fn drop_version(&self, owner: &UserId, provider: &ProviderId, version: u64) {
        if self.vault.destroy(owner, provider, version).await.is_err() {
            tracing::warn!(version, "a version of a model key was not destroyed");
        }
    }

    async fn set(
        &self,
        who: &Principal,
        provider: &str,
        key: &SecretMaterial,
        at: Timestamp,
    ) -> Result<ModelKeyView, AppError> {
        let provider = self.provider(provider)?;
        let sound = std::str::from_utf8(key.expose())
            .ok()
            .is_some_and(|text| check_key_shape(text).is_ok());
        if !sound {
            return Err(ModelKeyRefusal::Invalid { field: "key" }.into());
        }
        let owner = &who.user;
        let previous = self
            .store
            .get(owner, &provider)
            .await
            .map_err(store_error)?;
        let version = self
            .vault
            .write(owner, &provider, key)
            .await
            .map_err(vault_error)?;
        let models = match self.gateway.check(owner, &provider, version).await {
            Ok(models) => models,
            Err(error) => {
                // the key did not pass: the version goes, and an earlier key keeps serving
                self.drop_version(owner, &provider, version).await;
                return Err(gateway_error(error));
            }
        };
        let row = ModelKeyRow {
            provider: provider.clone(),
            version,
            state: ModelKeyState::Ready,
            set_at: at,
            last_used_at: None,
            models,
            daily_cap_tokens: None,
        };
        if let Err(error) = self.store.put(owner, &row).await {
            self.drop_version(owner, &provider, version).await;
            // the gateway now serves a version the orchestrator did not keep: take it back to the old one
            if let Some(old) = &previous {
                let _ = self.gateway.check(owner, &provider, old.version).await;
            } else {
                let _ = self.gateway.forget(owner, &provider).await;
            }
            return Err(store_error(error));
        }
        if let Some(old) = &previous
            && old.version != version
        {
            self.drop_version(owner, &provider, old.version).await;
        }
        let kind = if previous.is_some() {
            ModelKeyEventKind::Replaced
        } else {
            ModelKeyEventKind::Set
        };
        self.event(owner, &provider, kind, at).await;
        let row = self
            .store
            .get(owner, &provider)
            .await
            .map_err(store_error)?
            .unwrap_or(row);
        Ok(ModelKeyView::of(&row))
    }

    async fn list(&self, who: &Principal) -> Result<Vec<ModelKeyView>, AppError> {
        let rows = self.store.list(&who.user).await.map_err(store_error)?;
        Ok(self
            .settings
            .providers
            .iter()
            .map(|provider| {
                rows.iter()
                    .find(|row| &row.provider == provider)
                    .map_or_else(|| ModelKeyView::none(provider), ModelKeyView::of)
            })
            .collect())
    }

    async fn delete(&self, who: &Principal, provider: &str, at: Timestamp) -> Result<(), AppError> {
        let provider = self.provider(provider)?;
        let owner = &who.user;
        let had = self
            .store
            .get(owner, &provider)
            .await
            .map_err(store_error)?;
        // the vault first: while a version is there, the row says so
        self.vault
            .delete(owner, &provider)
            .await
            .map_err(vault_error)?;
        if had.is_none() {
            return Ok(());
        }
        self.store
            .delete(owner, &provider)
            .await
            .map_err(store_error)?;
        // the gateway's cache ends within a minute on its own; this ends it now
        if self.gateway.forget(owner, &provider).await.is_err() {
            tracing::warn!("the gateway was not told to forget a deleted model key");
        }
        self.event(owner, &provider, ModelKeyEventKind::Deleted, at)
            .await;
        Ok(())
    }

    async fn set_cap(
        &self,
        who: &Principal,
        provider: &str,
        cap: Option<u64>,
        at: Timestamp,
    ) -> Result<ModelKeyView, AppError> {
        let provider = self.provider(provider)?;
        let cap = check_daily_cap(cap).map_err(|_| ModelKeyRefusal::Invalid {
            field: "dailyTokens",
        })?;
        let owner = &who.user;
        if self
            .store
            .get(owner, &provider)
            .await
            .map_err(store_error)?
            .is_none()
        {
            return Err(ModelKeyRefusal::NotFound.into());
        }
        // the gateway enforces it, so it learns it first: a gateway that cannot be told leaves the old cap
        self.gateway
            .set_cap(owner, &provider, cap)
            .await
            .map_err(gateway_error)?;
        self.store
            .set_cap(owner, &provider, cap)
            .await
            .map_err(store_error)?;
        self.event(owner, &provider, ModelKeyEventKind::CapChanged, at)
            .await;
        let row = self
            .store
            .get(owner, &provider)
            .await
            .map_err(store_error)?
            .ok_or(ModelKeyRefusal::NotFound)?;
        Ok(ModelKeyView::of(&row))
    }

    async fn own_models(&self, owner: &UserId) -> Result<Vec<String>, AppError> {
        let rows = self.store.list(owner).await.map_err(store_error)?;
        Ok(rows
            .iter()
            .filter(|row| row.state == ModelKeyState::Ready)
            .flat_map(|row| {
                row.models
                    .iter()
                    .map(|m| own_model_id(row.provider.as_str(), m))
            })
            .collect())
    }
}

impl<S: ModelKeyStore, V: ModelKeyVault, G: ModelKeyGateway> Erased for Service<S, V, G> {
    fn set<'a>(
        &'a self,
        who: &'a Principal,
        provider: &'a str,
        key: &'a SecretMaterial,
        at: Timestamp,
    ) -> BoxFuture<'a, Result<ModelKeyView, AppError>> {
        Box::pin(Service::set(self, who, provider, key, at))
    }

    fn list<'a>(
        &'a self,
        who: &'a Principal,
    ) -> BoxFuture<'a, Result<Vec<ModelKeyView>, AppError>> {
        Box::pin(Service::list(self, who))
    }

    fn delete<'a>(
        &'a self,
        who: &'a Principal,
        provider: &'a str,
        at: Timestamp,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(Service::delete(self, who, provider, at))
    }

    fn set_cap<'a>(
        &'a self,
        who: &'a Principal,
        provider: &'a str,
        cap: Option<u64>,
        at: Timestamp,
    ) -> BoxFuture<'a, Result<ModelKeyView, AppError>> {
        Box::pin(Service::set_cap(self, who, provider, cap, at))
    }

    fn own_models<'a>(&'a self, owner: &'a UserId) -> BoxFuture<'a, Result<Vec<String>, AppError>> {
        Box::pin(Service::own_models(self, owner))
    }
}
