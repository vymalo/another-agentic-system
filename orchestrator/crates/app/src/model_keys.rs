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
//! - **A person's own models** (`own.{provider}.{slug}`, minted by the gateway and kept as it came) are the models of the keys that are `ready`
//!   ([`own_models`](ModelKeyService::own_models)); a Kombi's form may name one only for its owner.
//!
//! The ports are erased once, at the composition root, as the cloud agent service erases its own.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use orch_core::{
    ErrorClass, MAX_OWN_MODELS_PER_PROVIDER, ModelKeyState, OwnModel, ProviderId, Timestamp,
    UsageMonth, UserId, check_daily_cap, check_key_shape, is_own_model, own_model_provider,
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
    /// How long a set or a delete waits for the person's other one.
    pub lock_wait: Duration,
    /// The most keys a person may offer in an hour, those that pass and those that do not. Offering keys is how a
    /// stranger's key would be tested, so it is limited.
    pub offers_per_hour: u32,
}

/// The default of [`ModelKeySettings::offers_per_hour`].
pub const DEFAULT_OFFERS_PER_HOUR: u32 = 10;

impl ModelKeySettings {
    /// Settings over `providers`, with a 5 second wait for the lock and [`DEFAULT_OFFERS_PER_HOUR`].
    pub fn new(providers: BTreeSet<ProviderId>) -> Self {
        ModelKeySettings {
            providers,
            lock_wait: Duration::from_secs(5),
            offers_per_hour: DEFAULT_OFFERS_PER_HOUR,
        }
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
    /// The person's other set or delete holds the lock (`model_key_busy`).
    #[error("another change of your model keys is running")]
    Busy,
    /// The person offered too many keys in the last hour (`model_key_rate_limited`).
    #[error("too many keys offered in the last hour")]
    RateLimited {
        /// Whole seconds after which one more may be offered.
        retry_after_secs: u64,
    },
    /// A run that is not the key owner's named the owner's own model (`model_key_owner_only`): only the
    /// person's own runs may use the person's key, and nothing falls back to another key or a platform model.
    #[error("this Kombi runs on its owner's own key, and only the owner may run it")]
    OwnerOnly,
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
            ModelKeyRefusal::Busy => "model_key_busy",
            ModelKeyRefusal::RateLimited { .. } => "model_key_rate_limited",
            ModelKeyRefusal::OwnerOnly => "model_key_owner_only",
            ModelKeyRefusal::Unavailable | ModelKeyRefusal::VaultRefused => "",
        }
    }

    /// What the person is told of a [`Refused`](Self::Refused) key: `refused` or `unreachable` (the provider
    /// could not be asked, ask again). The provider's own reason (a wrong key, no quota) is never told, so the
    /// route is no oracle on a key's account.
    pub fn class_word(&self) -> Option<&'static str> {
        match self {
            ModelKeyRefusal::Refused(KeyCheckFailure::Unreachable) => Some("unreachable"),
            ModelKeyRefusal::Refused(_) => Some("refused"),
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
            ModelKeyRefusal::Busy => ErrorClass::Conflict,
            ModelKeyRefusal::RateLimited { .. } => ErrorClass::Rejected,
            ModelKeyRefusal::OwnerOnly => ErrorClass::Forbidden,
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
    /// The deployment no longer offers this provider, and the person still has a key of it: the line can be deleted, and
    /// the key serves no model.
    Off,
}

impl ModelKeyStateView {
    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            ModelKeyStateView::None => "none",
            ModelKeyStateView::Ready => "ready",
            ModelKeyStateView::Refused => "refused",
            ModelKeyStateView::Off => "off",
        }
    }
}

/// A model a key unlocks, as its person sees it: the name a chat or a form names, and the label to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelKeyModelView {
    /// The chat name, `own.{provider}.{slug}`.
    pub name: String,
    /// The label for people.
    pub label: String,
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
    /// The models the key unlocks: the name (`own.{provider}.{slug}`) and the label for people.
    pub models: Vec<ModelKeyModelView>,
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

    /// The line of a key of a provider the deployment no longer offers: its state, and no model.
    fn off(row: &ModelKeyRow) -> Self {
        ModelKeyView {
            state: ModelKeyStateView::Off,
            models: Vec::new(),
            ..ModelKeyView::of(row)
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
                .map(|m| ModelKeyModelView {
                    name: m.name().to_owned(),
                    label: m.label().to_owned(),
                })
                .collect(),
            daily_cap_tokens: row.daily_cap_tokens,
        }
    }
}

/// When a payment was last tried, and the newest debt line it saw.
type Tried = (Timestamp, Option<u64>);

/// The service behind the four procedures. Cheap to clone.
#[derive(Clone)]
pub struct ModelKeyService {
    inner: Arc<dyn Erased>,
    /// the people whose list work runs now: one task each at a time (a list that finds one running asks nothing)
    running: Arc<orch_cell::Cell<BTreeSet<UserId>>>,
}

/// Takes a person off the running set when the list work ends, however it ends.
struct Running(Arc<orch_cell::Cell<BTreeSet<UserId>>>, UserId);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.with(|set| {
            set.remove(&self.1);
        });
    }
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
        entropy: [u8; 16],
    ) -> BoxFuture<'a, Result<ModelKeyView, AppError>>;

    fn list<'a>(&'a self, who: &'a Principal)
    -> BoxFuture<'a, Result<Vec<ModelKeyView>, AppError>>;

    fn delete<'a>(
        &'a self,
        who: &'a Principal,
        provider: &'a str,
        at: Timestamp,
        entropy: [u8; 16],
    ) -> BoxFuture<'a, Result<(), AppError>>;

    fn set_cap<'a>(
        &'a self,
        who: &'a Principal,
        provider: &'a str,
        cap: Option<u64>,
        at: Timestamp,
    ) -> BoxFuture<'a, Result<ModelKeyView, AppError>>;

    fn own_models<'a>(
        &'a self,
        owner: &'a UserId,
    ) -> BoxFuture<'a, Result<Vec<OwnModel>, AppError>>;

    fn served_models<'a>(
        &'a self,
        owner: &'a UserId,
        month: UsageMonth,
    ) -> BoxFuture<'a, Result<BTreeMap<String, u64>, AppError>>;

    fn sync_status<'a>(
        &'a self,
        owner: &'a UserId,
        at: Timestamp,
        entropy: [u8; 16],
    ) -> BoxFuture<'a, ()>;

    fn erase_person<'a>(
        &'a self,
        owner: &'a UserId,
        entropy: [u8; 16],
    ) -> BoxFuture<'a, Result<u64, AppError>>;
}

struct Service<S, V, G> {
    store: S,
    vault: V,
    gateway: G,
    settings: ModelKeySettings,
    /// when a list last tried to pay the debt of a person's provider (this process): an unpaid debt is not tried on
    /// every list
    tried: orch_cell::Cell<std::collections::BTreeMap<(UserId, ProviderId), Tried>>,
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
                tried: orch_cell::Cell::new(std::collections::BTreeMap::new()),
            }),
            running: Arc::new(orch_cell::Cell::new(BTreeSet::new())),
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
        entropy: [u8; 16],
    ) -> Result<ModelKeyView, AppError> {
        self.inner.set(who, provider, key, at, entropy).await
    }

    /// Every provider of the deployment, with the person's line of each.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn list(&self, who: &Principal) -> Result<Vec<ModelKeyView>, AppError> {
        self.inner.list(who).await
    }

    /// Asks the gateway what it holds of `owner`'s keys and writes what it learns to the rows: a key the provider
    /// refused becomes `refused` (with a line in the trail), and a later last use is kept. It never fails: a gateway
    /// that does not answer, a change in progress or a store that fails leave the stored rows as they are, so a list
    /// always renders. A person with no key costs no call to the gateway.
    ///
    /// A `ready` row the gateway no longer lists (it lost it) is checked once more, with the version the row holds.
    /// A check that fails leaves the row as it is.
    pub async fn sync_status(&self, owner: &UserId, at: Timestamp, entropy: [u8; 16]) {
        // One task per person at a time: a list that finds the person's work running asks the vault and the gateway nothing.
        // The work is its own task: it keeps the person's lease until it ends, so the list may stop waiting without a
        // call it began landing after another change took the lock. A process that stops drops it, and the lease (60 s)
        // ends by itself; every call is cut at the vault's and the gateway's own timeouts, so none outlives it.
        let taken = self.running.with(|set| set.insert(owner.clone()));
        if !taken {
            return;
        }
        let guard = Running(self.running.clone(), owner.clone());
        let (inner, owner) = (self.inner.clone(), owner.clone());
        let work = tokio::spawn(async move {
            let _guard = guard;
            inner.sync_status(&owner, at, entropy).await;
        });
        if tokio::time::timeout(SYNC_BUDGET, work).await.is_err() {
            tracing::warn!(
                "a list of model keys answers before the vault and the gateway are done"
            );
        }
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
        entropy: [u8; 16],
    ) -> Result<(), AppError> {
        self.inner.delete(who, provider, at, entropy).await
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

    /// The names of the models the person's `ready` keys unlock, `own.{provider}.{slug}`.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn own_models(&self, owner: &UserId) -> Result<Vec<String>, AppError> {
        Ok(self
            .inner
            .own_models(owner)
            .await?
            .into_iter()
            .map(|m| m.name().to_owned())
            .collect())
    }

    /// The models the person's `ready` keys unlock, each with its name, the provider's exact id and its label.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn own_model_list(&self, owner: &UserId) -> Result<Vec<OwnModel>, AppError> {
        self.inner.own_models(owner).await
    }

    /// The tokens the gateway **served on the person's key** in `month`, per own model id, for the models the person's
    /// ready keys list: the one fact that prices tokens at zero (`orch_core::price_month_served`). An agent's own
    /// usage events are not.
    ///
    /// # Errors
    /// The store's failures; a gateway that cannot be asked says [`ModelKeyRefusal::Unavailable`].
    pub async fn served_models(
        &self,
        owner: &UserId,
        month: UsageMonth,
    ) -> Result<BTreeMap<String, u64>, AppError> {
        self.inner.served_models(owner, month).await
    }

    /// Erases everything of the person's own model keys: the vault (every provider the person ever had, from the
    /// rows and the trail, and today's list), the gateway's memory of them, the rows, the trail and the vault id.
    ///
    /// # Errors
    /// The failures of the vault and the store. Nothing is erased from the store while the vault could not be
    /// erased, so the call can be repeated. It answers how many rows and trail lines it removed. A person who
    /// never had a key costs no call to the vault or the gateway.
    pub async fn erase_person(&self, owner: &UserId, entropy: [u8; 16]) -> Result<u64, AppError> {
        self.inner.erase_person(owner, entropy).await
    }

    /// Checks that a run may use `model`: an own model is its owner's alone. A run started by anyone but the
    /// owner of the Kombi that names an own model is [`ModelKeyRefusal::OwnerOnly`], and nothing falls back to
    /// the owner's key or a platform model.
    ///
    /// # Errors
    /// [`ModelKeyRefusal::OwnerOnly`].
    pub fn check_run(
        &self,
        model: &str,
        run_person: &UserId,
        kombi_owner: &UserId,
    ) -> Result<(), ModelKeyRefusal> {
        if is_own_model(model) && run_person != kombi_owner {
            return Err(ModelKeyRefusal::OwnerOnly);
        }
        Ok(())
    }

    /// Whether `model` is an own model the person's `ready` keys unlock. No one else's key unlocks it.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn owns_model(&self, owner: &UserId, model: &str) -> Result<bool, AppError> {
        if own_model_provider(model).is_none() {
            return Ok(false);
        }
        Ok(self.own_models(owner).await?.iter().any(|m| m == model))
    }
}

/// What of a gateway's list a person may be shown: a model whose name is not a usable chat name under the key's own
/// provider is left out, so a person sees fewer models and never a broken name. The names are the gateway's: none
/// is changed or rebuilt here.
/// At most [`MAX_OWN_MODELS_PER_PROVIDER`] are kept, a name once, and each as the checked constructor returns it (a
/// label is tidied, never the reason a model is lost). A warning says how many were offered and how many kept,
/// and nothing else: no name, no person.
fn usable_models(provider: &ProviderId, models: Vec<OwnModel>) -> Vec<OwnModel> {
    let offered = models.len();
    let mut seen = BTreeSet::new();
    let kept: Vec<OwnModel> = models
        .into_iter()
        .filter_map(|m| OwnModel::new(provider, m.name(), m.provider_model(), m.label()))
        .filter(|m| seen.insert(m.name().to_owned()))
        .take(MAX_OWN_MODELS_PER_PROVIDER)
        .collect();
    if kept.len() < offered {
        tracing::warn!(
            offered,
            kept = kept.len(),
            "the gateway listed models that are not kept (unusable, repeated or too many)"
        );
    }
    kept
}

fn store_error(error: ModelKeyStoreError) -> AppError {
    match error {
        ModelKeyStoreError::Busy | ModelKeyStoreError::LeaseLost => ModelKeyRefusal::Busy.into(),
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

/// How many versions below the newest one a destroy names: the vault keeps ten by default, so the request stays small
/// however many keys a person replaced.
const DESTROY_WINDOW: u64 = 64;

/// How long a list leaves an unpaid debt alone after a try: judged when a list comes in, with no timer.
const PAY_AGAIN_AFTER: jiff::SignedDuration = jiff::SignedDuration::from_mins(10);

/// How long a list may spend on the vault and the gateway: it answers from the rows whatever a debt does.
const SYNC_BUDGET: Duration = Duration::from_secs(5);

/// How much of the lease a change keeps back before it starts another call to the gateway: the longest call is 25 s.
const LEASE_MARGIN: Duration = Duration::from_secs(30);

/// How many times a version that was written and will not be served is destroyed before it is given up.
const DESTROY_ATTEMPTS: u32 = 3;

/// The 32 lower-case hex digits of `entropy`: the vault's opaque id of a person, if they have none yet.
fn candidate_of(entropy: [u8; 16]) -> String {
    entropy.iter().map(|b| format!("{b:02x}")).collect()
}

impl<S: ModelKeyStore, V: ModelKeyVault, G: ModelKeyGateway> Service<S, V, G> {
    fn provider(&self, text: &str) -> Result<ProviderId, ModelKeyRefusal> {
        ProviderId::parse(text)
            .ok()
            .filter(|p| self.settings.providers.contains(p))
            .ok_or(ModelKeyRefusal::Invalid { field: "provider" })
    }

    /// Whether the caller still has the lease for a call that takes up to [`LEASE_MARGIN`]: every call that has an effect at
    /// the vault or the gateway starts only while it does, so that a change that outlived its lease does nothing there.
    fn lease_ok(&self, lock: &S::Lock) -> bool {
        self.store.lease_left(lock) >= LEASE_MARGIN
    }

    /// Puts the gateway back where the orchestrator's rows are: serving the earlier key with its cap, or, with none,
    /// holding nothing of the provider. Best effort: a gateway that cannot be reached is logged without a name.
    ///
    /// With an earlier key, the check of its version comes first: a gateway that holds that version, or none, takes it.
    /// Only a gateway that answers that it holds a newer one (`409 stale_version`: the version that was just destroyed)
    /// is made to `forget` the provider, and the check is made again. A `forget` drops the provider's entry and its cap
    /// and keeps the day's token count (only the forget of everything of a person drops that). So an old key that works is
    /// never stopped by a put-back that cannot finish. A gateway that holds nothing, or the destroyed version, after this
    /// leaves a debt, and the person's next list puts it right once.
    async fn put_gateway_back(
        &self,
        lock: &S::Lock,
        owner: &UserId,
        vault_id: &str,
        provider: &ProviderId,
        previous: Option<&ModelKeyRow>,
    ) -> bool {
        let restored = match previous {
            Some(old) => {
                self.restore_gateway(
                    lock,
                    owner,
                    vault_id,
                    provider,
                    old.version,
                    old.daily_cap_tokens,
                )
                .await
            }
            None => self.lease_ok(lock) && self.gateway.forget(owner, provider).await.is_ok(),
        };
        if !restored {
            tracing::error!("the gateway could not be put back to the state of the rows");
        }
        restored
    }

    /// The gateway serves `version` with `cap`: the check first, and a `forget` and the check again only when the gateway
    /// says it holds a newer version. Each call starts only while the lease is the caller's.
    async fn restore_gateway(
        &self,
        lock: &S::Lock,
        owner: &UserId,
        vault_id: &str,
        provider: &ProviderId,
        version: u64,
        cap: Option<u64>,
    ) -> bool {
        if !self.lease_ok(lock) {
            return false;
        }
        match self
            .gateway
            .check(owner, vault_id, provider, version, cap)
            .await
        {
            Ok(_) => true,
            Err(ModelKeyGatewayError::Stale) => {
                self.lease_ok(lock)
                    && self.gateway.forget(owner, provider).await.is_ok()
                    && self.lease_ok(lock)
                    && self
                        .gateway
                        .check(owner, vault_id, provider, version, cap)
                        .await
                        .is_ok()
            }
            Err(_) => false,
        }
    }

    /// Pays the debt `ids` on `provider`, once: the vault, the gateway and the row are made to agree. `true` when they
    /// do and the debt may be cleared; every step starts only while the lease is the caller's, and the first step that
    /// fails ends it.
    ///
    /// With a row: the gateway serves the row's version and cap ([`restore_gateway`](Self::restore_gateway); a refused key
    /// is only forgotten), and the versions above the row's that nothing names are destroyed. There is no way to ask the
    /// vault which versions it holds, so the search is bounded by what the trail knows: every write follows an `offered`
    /// line, so the vault holds at most as many versions above the row's as offers were made since the row was set. A bound
    /// above [`DESTROY_WINDOW`] is not searched to its end, and the debt stays. With no row: the vault path goes and the
    /// gateway forgets.
    async fn pay(
        &self,
        lock: &S::Lock,
        owner: &UserId,
        provider: &ProviderId,
        row: Option<&ModelKeyRow>,
        events: &[ModelKeyEvent],
        entropy: [u8; 16],
    ) -> bool {
        let Ok(vault_id) = self.store.vault_id(owner, &candidate_of(entropy)).await else {
            return false;
        };
        match row {
            Some(row) => {
                let ready = row.state == ModelKeyState::Ready;
                let served = if ready {
                    self.restore_gateway(
                        lock,
                        owner,
                        &vault_id,
                        provider,
                        row.version,
                        row.daily_cap_tokens,
                    )
                    .await
                } else {
                    self.lease_ok(lock) && self.gateway.forget(owner, provider).await.is_ok()
                };
                if !served {
                    return false;
                }
                let since = row
                    .set_at
                    .checked_sub(jiff::SignedDuration::from_mins(1))
                    .unwrap_or(row.set_at);
                let offers = events
                    .iter()
                    .filter(|e| {
                        e.kind == ModelKeyEventKind::Offered
                            && &e.provider == provider
                            && e.at >= since
                    })
                    .count() as u64;
                // an offer writes at most one version, and the one that made the row is among them
                let top = row.version.saturating_add(offers.saturating_sub(1));
                // One call names the versions of the window below `top`, the row's left out: the request stays small however
                // many keys were replaced, and what is older was destroyed by the change that made the row, or the vault's
                // `max_versions` reaped it. More offers than the window leave the debt.
                let lowest = top.saturating_sub(DESTROY_WINDOW - 1).max(1);
                let others: Vec<u64> = (lowest..=top).filter(|v| *v != row.version).collect();
                offers <= DESTROY_WINDOW
                    && (others.is_empty()
                        || (self.lease_ok(lock)
                            && self
                                .vault
                                .destroy(&vault_id, provider, &others)
                                .await
                                .is_ok()))
            }
            None => {
                self.lease_ok(lock)
                    && self.vault.delete(&vault_id, provider).await.is_ok()
                    && self.lease_ok(lock)
                    && self.gateway.forget(owner, provider).await.is_ok()
            }
        }
    }

    /// The gateway lost a `ready` key (it does not list it): check the version the row holds once more. A failed
    /// check changes nothing here, and the person's next list asks again.
    async fn recheck(&self, lock: &S::Lock, owner: &UserId, row: &ModelKeyRow, entropy: [u8; 16]) {
        let Ok(vault_id) = self.store.vault_id(owner, &candidate_of(entropy)).await else {
            return;
        };
        if !self
            .restore_gateway(
                lock,
                owner,
                &vault_id,
                &row.provider,
                row.version,
                row.daily_cap_tokens,
            )
            .await
        {
            tracing::warn!("the gateway lost a model key and could not take it again");
        }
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

    /// Destroys `versions` in one call: tried [`DESTROY_ATTEMPTS`] times, each only while the lease is the caller's. `false` when one still cannot be destroyed: an error in the log (without the key), and the
    /// debt stays on the trail, where the person's next list or set pays it.
    async fn drop_version(
        &self,
        lock: &S::Lock,
        vault_id: &str,
        provider: &ProviderId,
        versions: &[u64],
    ) -> bool {
        // Each try starts only while the lease is the caller's: the vault numbers a new key from 1 after a delete, so a
        // retry that came after another change took the lock could destroy that change's key. A change that stops for
        // its lease leaves its debt line, and the next list pays it.
        for attempt in 0..DESTROY_ATTEMPTS {
            if !self.lease_ok(lock) {
                return false;
            }
            if self
                .vault
                .destroy(vault_id, provider, versions)
                .await
                .is_ok()
            {
                return true;
            }
            // a vault that is down for a moment gets a moment
            tokio::time::sleep(Duration::from_millis(50 * u64::from(attempt + 1))).await;
        }
        tracing::error!(
            provider = provider.as_str(),
            "a version of a model key could not be destroyed and is left for the cleanup"
        );
        false
    }

    /// Writes a debt of this change: a line with an id of its own, **before** the vault is asked. A change that dies
    /// half-way leaves it. The change clears the lines it wrote, or has paid, and no others ([`Self::clear`]).
    async fn owe(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        at: Timestamp,
    ) -> Result<u64, AppError> {
        self.store
            .owe_debt(owner, provider, at)
            .await
            .map_err(store_error)
    }

    /// Clears the debts `ids`, and only while the lease is still the caller's: the check and the clear are one step in the
    /// store. A change that ran past its lease clears nothing, and the lines stay for whoever holds the lock now.
    async fn clear(&self, lock: &S::Lock, owner: &UserId, ids: &[u64]) {
        if ids.is_empty() {
            return;
        }
        if self.store.clear_debts_held(lock, owner, ids).await.is_err() {
            tracing::warn!("a debt of a model key was not cleared; it stays for the next list");
        }
    }

    /// The ids of the debts on `provider` that the trail holds now.
    async fn debts_on(&self, owner: &UserId, provider: &ProviderId) -> Result<Vec<u64>, AppError> {
        Ok(self
            .store
            .debts(owner)
            .await
            .map_err(store_error)?
            .into_iter()
            .filter(|d| &d.provider == provider)
            .map(|d| d.id)
            .collect())
    }

    /// The offers of the last hour, and when the oldest leaves the window.
    async fn check_rate(&self, owner: &UserId, at: Timestamp) -> Result<(), AppError> {
        let hour = jiff::SignedDuration::from_hours(1);
        let since = at.checked_sub(hour).unwrap_or(at);
        let recent: Vec<Timestamp> = self
            .store
            .events(owner)
            .await
            .map_err(store_error)?
            .iter()
            .filter(|e| e.at > since && e.kind == ModelKeyEventKind::Offered)
            .map(|e| e.at)
            .collect();
        if recent.len() >= self.settings.offers_per_hour as usize
            && let Some(oldest) = recent.iter().min()
        {
            let frees = oldest.checked_add(hour).unwrap_or(at);
            let wait = frees.as_second().saturating_sub(at.as_second()).max(1);
            return Err(ModelKeyRefusal::RateLimited {
                retry_after_secs: u64::try_from(wait).unwrap_or(1),
            }
            .into());
        }
        Ok(())
    }

    async fn set(
        &self,
        who: &Principal,
        provider: &str,
        key: &SecretMaterial,
        at: Timestamp,
        entropy: [u8; 16],
    ) -> Result<ModelKeyView, AppError> {
        let provider = self.provider(provider)?;
        let sound = std::str::from_utf8(key.expose())
            .ok()
            .is_some_and(|text| check_key_shape(text).is_ok());
        if !sound {
            return Err(ModelKeyRefusal::Invalid { field: "key" }.into());
        }
        let owner = &who.user;
        // a person over the limit is turned away before anything waits for a lock or holds a connection
        self.check_rate(owner, at).await?;
        // one set or delete of the person at a time, across replicas; held to the end of this function
        let lock = self
            .store
            .lock(owner, self.settings.lock_wait)
            .await
            .map_err(store_error)?;
        // the lock was waited for: the count is read again, and the offer is written down before the vault and the
        // provider are called, so that hanging up cannot make an offer free
        self.check_rate(owner, at).await?;
        self.store
            .record(
                owner,
                &ModelKeyEvent {
                    provider: provider.clone(),
                    kind: ModelKeyEventKind::Offered,
                    at,
                },
            )
            .await
            .map_err(store_error)?;
        let vault_id = self
            .store
            .vault_id(owner, &candidate_of(entropy))
            .await
            .map_err(store_error)?;
        let previous = self
            .store
            .get(owner, &provider)
            .await
            .map_err(store_error)?;
        // The debts that were there when this change began are another change's: it clears them only when it has really
        // paid them, which is when it ends whole. Its own line is written before the vault is asked, so that a change that
        // dies between the write and the row leaves a live key that something counts; it clears that one alone when it
        // ends consistent.
        let inherited = self.debts_on(owner, &provider).await?;
        let own = self.owe(owner, &provider, at).await?;
        let version = match self.vault.write(&vault_id, &provider, key).await {
            Ok(version) => version,
            Err(error) => {
                // A write whose answer was lost may have landed: a live key nothing records. With no earlier key the
                // whole path goes and this change's own line is cleared. With one, the version is not known: the line
                // stays, and the person's next list destroys the versions above the old one.
                if previous.is_none()
                    && self.lease_ok(&lock)
                    && self.vault.delete(&vault_id, &provider).await.is_ok()
                {
                    self.clear(&lock, owner, &[own]).await;
                } else if !self.lease_ok(&lock) {
                    let _ = self.owe(owner, &provider, at).await;
                }
                return Err(vault_error(error));
            }
        };
        // The lease is the caller's for what follows or the change stops here: a write that took long (a vault that
        // answered late) may have outlived it, and a check that stored a version after another change took the lock would
        // leave the gateway on a version this change then destroys. Nothing was asked of the gateway yet, so the version
        // goes and the lines this change wrote are cleared (only while the lease allows it).
        if !self.lease_ok(&lock) {
            let _ = self.owe(owner, &provider, at).await;
            return Err(ModelKeyRefusal::Busy.into());
        }
        // the cap the person set stays with the key: the check carries it, so the gateway never holds it uncapped
        let cap = previous.as_ref().and_then(|old| old.daily_cap_tokens);
        let models = match self
            .gateway
            .check(owner, &vault_id, &provider, version, cap)
            .await
        {
            Ok(models) => usable_models(&provider, models),
            Err(error) => {
                // the key did not pass: the version goes, and an earlier key keeps serving
                let mut whole = self
                    .drop_version(&lock, &vault_id, &provider, &[version])
                    .await;
                // A check that did not answer, or answered `unreachable` (the gateway could not reach the provider after it
                // had stored the version), may have been stored by the gateway all the same. The vault version it would
                // read is gone now, so the gateway is put back to the old key, or made to forget: both sides agree
                // again. A check that was refused for the key itself (`auth`, `quota`) changed nothing there.
                if matches!(
                    error,
                    ModelKeyGatewayError::Unavailable
                        | ModelKeyGatewayError::Stale
                        | ModelKeyGatewayError::Check(KeyCheckFailure::Unreachable)
                ) {
                    whole &= self
                        .put_gateway_back(&lock, owner, &vault_id, &provider, previous.as_ref())
                        .await;
                }
                // a refused offer is paid for its own line and no other: the debts another change left stay
                if whole {
                    self.clear(&lock, owner, &[own]).await;
                }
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
        // the row is written only while this change still holds the person's lease: a delete that took the lock
        // after the lease ran out wins, and nothing here overwrites it
        if let Err(error) = self.store.put_held(&lock, owner, &row).await {
            let dropped = self
                .drop_version(&lock, &vault_id, &provider, &[version])
                .await;
            if matches!(error, ModelKeyStoreError::LeaseLost) {
                // The lease ended during the check, and the gateway may hold the version that was just destroyed. The
                // gateway is the new holder's to settle and is not touched; and a list that paid this change's line
                // meanwhile did not know of this version. A new line, written now, is what is left.
                let _ = self.owe(owner, &provider, at).await;
            } else {
                let back = self
                    .put_gateway_back(&lock, owner, &vault_id, &provider, previous.as_ref())
                    .await;
                if dropped && back {
                    self.clear(&lock, owner, &[own]).await;
                }
            }
            return Err(store_error(error));
        }
        // Every version but the new one, in one call: the old key, and what a write whose answer was lost left. The window
        // keeps the request small; what is older was destroyed by the change that made the earlier row.
        let lowest = version.saturating_sub(DESTROY_WINDOW).max(1);
        let others: Vec<u64> = (lowest..version).collect();
        let first_stray = previous.as_ref().map_or(1, |old| old.version);
        let whole = lowest <= first_stray
            && (others.is_empty()
                || self
                    .drop_version(&lock, &vault_id, &provider, &others)
                    .await);
        if whole {
            // vault, gateway and row agree: this change's line is paid, and so are the ones that were there when it began
            let mut paid = inherited;
            paid.push(own);
            self.clear(&lock, owner, &paid).await;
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
        let mut lines: Vec<ModelKeyView> = self
            .settings
            .providers
            .iter()
            .map(|provider| {
                rows.iter()
                    .find(|row| &row.provider == provider)
                    .map_or_else(|| ModelKeyView::none(provider), ModelKeyView::of)
            })
            .collect();
        // a provider the deployment dropped since the key was set: the person still sees it, switched off, and may
        // delete it. Its models are not offered.
        lines.extend(
            rows.iter()
                .filter(|row| !self.settings.providers.contains(&row.provider))
                .map(ModelKeyView::off),
        );
        Ok(lines)
    }

    async fn delete(
        &self,
        who: &Principal,
        provider: &str,
        at: Timestamp,
        entropy: [u8; 16],
    ) -> Result<(), AppError> {
        let owner = &who.user;
        let lock = self
            .store
            .lock(owner, self.settings.lock_wait)
            .await
            .map_err(store_error)?;
        // a provider the deployment dropped is still the person's to delete, when they have a key of it or a clean-up
        // owed on it
        let provider = match self.provider(provider) {
            Ok(provider) => provider,
            Err(refusal) => {
                let dropped = ProviderId::parse(provider).map_err(|_| refusal)?;
                let known = self
                    .store
                    .get(owner, &dropped)
                    .await
                    .map_err(store_error)?
                    .is_some()
                    || self
                        .store
                        .events(owner)
                        .await
                        .map_err(store_error)?
                        .iter()
                        .any(|e| e.provider == dropped);
                if !known {
                    return Err(refusal.into());
                }
                dropped
            }
        };
        let had = self
            .store
            .get(owner, &provider)
            .await
            .map_err(store_error)?;
        // the vault first, also when there is no row (a version a failed cleanup left): while a version is there,
        // nothing says it is gone
        // the debts on this provider that were there when this delete began: if the delete ends whole, it has paid them
        let inherited = self.debts_on(owner, &provider).await?;
        let vault_id = self
            .store
            .vault_id(owner, &candidate_of(entropy))
            .await
            .map_err(store_error)?;
        let own = self.owe(owner, &provider, at).await?;
        if had.is_some() {
            self.store
                .delete_held(&lock, owner, &provider)
                .await
                .map_err(store_error)?;
            self.event(owner, &provider, ModelKeyEventKind::Deleted, at)
                .await;
        }
        let gone = self.vault.delete(&vault_id, &provider).await;
        let forgot = self.lease_ok(&lock) && self.gateway.forget(owner, &provider).await.is_ok();
        gone.map_err(vault_error)?;
        if forgot {
            let mut paid = inherited;
            paid.push(own);
            self.clear(&lock, owner, &paid).await;
        } else {
            tracing::warn!("the gateway was not told to forget a deleted model key");
        }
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
        let lock = self
            .store
            .lock(owner, self.settings.lock_wait)
            .await
            .map_err(store_error)?;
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
            .set_cap_held(&lock, owner, &provider, cap)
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

    async fn own_models(&self, owner: &UserId) -> Result<Vec<OwnModel>, AppError> {
        let rows = self.store.list(owner).await.map_err(store_error)?;
        // a key of a provider the deployment no longer offers serves no model
        Ok(rows
            .into_iter()
            .filter(|row| {
                row.state == ModelKeyState::Ready && self.settings.providers.contains(&row.provider)
            })
            .flat_map(|row| row.models)
            .collect())
    }

    async fn served_models(
        &self,
        owner: &UserId,
        month: UsageMonth,
    ) -> Result<BTreeMap<String, u64>, AppError> {
        let ready: BTreeSet<String> = self
            .own_models(owner)
            .await?
            .into_iter()
            .map(|m| m.name().to_owned())
            .collect();
        let served = self
            .gateway
            .served(owner, month)
            .await
            .map_err(gateway_error)?;
        // tokens are served on the person's key only for a model that a ready key of theirs lists
        Ok(served
            .into_iter()
            .filter(|(model, _)| ready.contains(model))
            .collect())
    }

    async fn sync_status(&self, owner: &UserId, at: Timestamp, entropy: [u8; 16]) {
        self.sync_body(owner, at, entropy).await;
    }

    async fn sync_body(&self, owner: &UserId, at: Timestamp, entropy: [u8; 16]) {
        // a set or a delete in progress holds the lock: the list shows what is stored, and the next one learns
        let Ok(lock) = self.store.lock(owner, Duration::ZERO).await else {
            return;
        };
        let Ok(rows) = self.store.list(owner).await else {
            return;
        };
        let Ok(events) = self.store.events(owner).await else {
            return;
        };
        // a person who never had a key costs no call to the gateway
        if rows.is_empty() && events.is_empty() {
            return;
        }
        // The debts first: a change that went away half-way (a gateway that vanished, a lease that ended, a process that
        // died) wrote one before it called the vault. The lines read now are paid together, once, and cleared only
        // while this list still holds the lease; one that cannot be paid stays. A provider whose payment was tried less
        // than ten minutes ago is left alone, so that a debt that cannot be paid does not slow every list.
        let Ok(debts) = self.store.debts(owner).await else {
            return;
        };
        let mut by_provider: std::collections::BTreeMap<ProviderId, Vec<u64>> =
            std::collections::BTreeMap::new();
        for debt in debts {
            by_provider.entry(debt.provider).or_default().push(debt.id);
        }
        for (provider, ids) in &by_provider {
            let key = (owner.clone(), provider.clone());
            let last = self.tried.with(|tried| tried.get(&key).copied());
            if last.is_some_and(|(last, newest)| {
                at.duration_since(last) < PAY_AGAIN_AFTER && newest == ids.iter().max().copied()
            }) {
                continue;
            }
            if !self.lease_ok(&lock) {
                return;
            }
            self.tried.with(|tried| {
                tried.insert(key.clone(), (at, ids.iter().max().copied()));
            });
            let row = rows.iter().find(|row| &row.provider == provider);
            if self
                .pay(&lock, owner, provider, row, &events, entropy)
                .await
            {
                self.clear(&lock, owner, ids).await;
                self.tried.with(|tried| {
                    tried.remove(&key);
                });
            }
        }
        let Ok(status) = self.gateway.status(owner).await else {
            tracing::warn!("the gateway did not say what it holds of a person's model keys");
            return;
        };
        for row in &rows {
            // the lease is the person's for a minute, and each call below can take seconds: none starts near its end
            if self.store.lease_left(&lock) < LEASE_MARGIN {
                tracing::warn!(
                    "the lease of a person's model keys is nearly over; the rest waits for the next list"
                );
                return;
            }
            let Some(held) = status.iter().find(|s| s.provider == row.provider) else {
                // missing is no news of the key: the gateway may have lost it, or switched the provider off. One more
                // check with the row's version and cap restores a lost entry; a check that fails changes nothing
                if row.state == ModelKeyState::Ready {
                    self.recheck(&lock, owner, row, entropy).await;
                }
                continue;
            };
            if held.state == ModelKeyState::Refused && row.state == ModelKeyState::Ready {
                match self
                    .store
                    .set_state_held(&lock, owner, &row.provider, ModelKeyState::Refused)
                    .await
                {
                    Ok(true) => {
                        self.event(owner, &row.provider, ModelKeyEventKind::Refused, at)
                            .await;
                    }
                    Ok(false) => {}
                    Err(ModelKeyStoreError::LeaseLost) => return,
                    Err(_) => tracing::warn!("a refused model key was not marked"),
                }
            }
            if let Some(used) = held.last_used_at
                && row.last_used_at.is_none_or(|old| used > old)
                && let Err(error) = self
                    .store
                    .touch_held(&lock, owner, &row.provider, used)
                    .await
            {
                if matches!(error, ModelKeyStoreError::LeaseLost) {
                    return;
                }
                tracing::warn!("the last use of a model key was not kept");
            }
        }
        // a provider the gateway still holds and the person has no row of: a delete whose `forget` was lost. It is
        // told again.
        for held in &status {
            if rows.iter().all(|row| row.provider != held.provider) {
                if self.store.lease_left(&lock) < LEASE_MARGIN {
                    return;
                }
                if self.gateway.forget(owner, &held.provider).await.is_err() {
                    tracing::warn!("the gateway was not told again to forget a deleted model key");
                }
            }
        }
    }

    async fn erase_person(&self, owner: &UserId, entropy: [u8; 16]) -> Result<u64, AppError> {
        let _lock = self
            .store
            .lock(owner, self.settings.lock_wait)
            .await
            .map_err(store_error)?;
        let rows = self.store.list(owner).await.map_err(store_error)?;
        let events = self.store.events(owner).await.map_err(store_error)?;
        // a person who never had a key has nothing in the vault or the gateway: an outage of either must not stop
        // their account from being erased
        if rows.is_empty() && events.is_empty() {
            self.store.erase(owner).await.map_err(store_error)?;
            return Ok(0);
        }
        // every provider the person ever had a key of: the rows and the trail, and today's list, so a provider
        // the deployment dropped since is erased too
        let mut providers: BTreeSet<ProviderId> = self.settings.providers.clone();
        providers.extend(rows.into_iter().map(|row| row.provider));
        providers.extend(events.into_iter().map(|event| event.provider));
        let providers: Vec<ProviderId> = providers.into_iter().collect();
        let vault_id = self
            .store
            .vault_id(owner, &candidate_of(entropy))
            .await
            .map_err(store_error)?;
        // the vault first: while it holds a key, the row that names it stays, so a retry finds it
        self.vault
            .erase_person(&vault_id, &providers)
            .await
            .map_err(vault_error)?;
        // the gateway too, before the rows go: while it may hold something of the person, the rows that name it stay,
        // so a retry finds them
        self.gateway
            .forget_all(owner)
            .await
            .map_err(gateway_error)?;
        self.store.erase(owner).await.map_err(store_error)
    }
}

impl<S: ModelKeyStore, V: ModelKeyVault, G: ModelKeyGateway> Erased for Service<S, V, G> {
    fn set<'a>(
        &'a self,
        who: &'a Principal,
        provider: &'a str,
        key: &'a SecretMaterial,
        at: Timestamp,
        entropy: [u8; 16],
    ) -> BoxFuture<'a, Result<ModelKeyView, AppError>> {
        Box::pin(Service::set(self, who, provider, key, at, entropy))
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
        entropy: [u8; 16],
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(Service::delete(self, who, provider, at, entropy))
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

    fn own_models<'a>(
        &'a self,
        owner: &'a UserId,
    ) -> BoxFuture<'a, Result<Vec<OwnModel>, AppError>> {
        Box::pin(Service::own_models(self, owner))
    }

    fn served_models<'a>(
        &'a self,
        owner: &'a UserId,
        month: UsageMonth,
    ) -> BoxFuture<'a, Result<BTreeMap<String, u64>, AppError>> {
        Box::pin(Service::served_models(self, owner, month))
    }

    fn sync_status<'a>(
        &'a self,
        owner: &'a UserId,
        at: Timestamp,
        entropy: [u8; 16],
    ) -> BoxFuture<'a, ()> {
        Box::pin(Service::sync_status(self, owner, at, entropy))
    }

    fn erase_person<'a>(
        &'a self,
        owner: &'a UserId,
        entropy: [u8; 16],
    ) -> BoxFuture<'a, Result<u64, AppError>> {
        Box::pin(Service::erase_person(self, owner, entropy))
    }
}

/// Which Kombi an agent id is and what model it runs on, read from the rows of the person's own cloud agents. It is
/// the one question a run must answer before it goes out on an own model, and it needs the rows only: a process that
/// serves no routes builds it too.
#[derive(Clone)]
pub struct KombiModels {
    inner: Arc<dyn KombiModelSource>,
}

impl fmt::Debug for KombiModels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KombiModels")
    }
}

trait KombiModelSource: Send + Sync {
    fn model_of<'a>(
        &'a self,
        id: &'a str,
    ) -> BoxFuture<'a, Result<Option<(UserId, String)>, AppError>>;
}

struct StoreKombis<S>(S);

impl<S: orch_ports::CloudAgentStore> KombiModelSource for StoreKombis<S> {
    fn model_of<'a>(
        &'a self,
        id: &'a str,
    ) -> BoxFuture<'a, Result<Option<(UserId, String)>, AppError>> {
        Box::pin(async move {
            let Ok(id) = orch_core::CloudAgentId::parse(id) else {
                return Ok(None);
            };
            Ok(self
                .0
                .find(&id)
                .await
                .map_err(|e| AppError::from(orch_ports::StoreError::internal(e.to_string())))?
                .map(|(owner, form)| (owner, form.model)))
        })
    }
}

impl KombiModels {
    /// The lookup over the store of cloud agents.
    pub fn new<S: orch_ports::CloudAgentStore>(store: S) -> Self {
        KombiModels {
            inner: Arc::new(StoreKombis(store)),
        }
    }

    /// The owner and the model of the Kombi `id`; `None` for an id that is no Kombi.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn model_of(&self, id: &str) -> Result<Option<(UserId, String)>, AppError> {
        self.inner.model_of(id).await
    }
}

/// What a person's own model keys left in the store, read without the key service.
#[derive(Clone)]
pub struct ModelKeyTraces {
    inner: Arc<dyn TraceSource>,
}

impl fmt::Debug for ModelKeyTraces {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ModelKeyTraces")
    }
}

trait TraceSource: Send + Sync {
    fn owes<'a>(&'a self, owner: &'a UserId) -> BoxFuture<'a, Result<bool, AppError>>;
}

struct StoreTraces<S>(S);

impl<S: ModelKeyStore> TraceSource for StoreTraces<S> {
    fn owes<'a>(&'a self, owner: &'a UserId) -> BoxFuture<'a, Result<bool, AppError>> {
        Box::pin(async move {
            if !self.0.list(owner).await.map_err(store_error)?.is_empty() {
                return Ok(true);
            }
            // a `cleanup_failed` line is the debt itself: written before a change calls the vault, cleared when it is paid
            Ok(!self.0.debts(owner).await.map_err(store_error)?.is_empty())
        })
    }
}

impl ModelKeyTraces {
    /// The reader over the store of model keys.
    pub fn new<S: ModelKeyStore>(store: S) -> Self {
        ModelKeyTraces {
            inner: Arc::new(StoreTraces(store)),
        }
    }

    /// Whether the person has a key, or a clean-up of a key's version still owed.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn owes(&self, owner: &UserId) -> Result<bool, AppError> {
        self.inner.owes(owner).await
    }
}
