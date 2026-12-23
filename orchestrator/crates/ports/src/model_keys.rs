//! The ports of a person's own model key: where the rows are kept, the vault that holds the key
//! write-only, and the model gateway that is the one reader of it.
//!
//! The key is a secret of a person for a service that bills them. Three things follow:
//!
//! - [`ModelKeyVault`] has **no read**. The orchestrator writes a key, destroys a version of it and
//!   deletes it, and that is all it can do: a compromised orchestrator holds no way to read a key back. The
//!   vault's own access rules say the same (the orchestrator's role has no `read`).
//! - [`ModelKeyGateway`] is what the model gateway answers to: it checks a version of a key against the
//!   provider, drops what it caches, and learns the daily cap. It is the only reader of the key. It answers a
//!   class of failure and never the provider's body.
//! - [`ModelKeyStore`] keeps a row per person and provider: the version of the key in the vault, the state, the
//!   time, the models the last check listed, and the cap. **No key, no part of one and no hash** is in a row,
//!   an event, an error or a `Debug`.
//!
//! Every method of the store names the owner: another person's row is never reached.

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::time::Duration;

use orch_core::{
    BoxError, Classify, ErrorClass, ModelKeyState, OwnModel, ProviderId, Timestamp, UsageMonth,
    UserId,
};

use crate::secrets::SecretMaterial;

/// A row: one person's key of one provider. It holds no key.
#[derive(Clone, PartialEq, Eq)]
pub struct ModelKeyRow {
    /// The provider.
    pub provider: ProviderId,
    /// The version of the key in the vault.
    pub version: u64,
    /// Where the key is.
    pub state: ModelKeyState,
    /// When the key was set (the last time it was replaced).
    pub set_at: Timestamp,
    /// When a call last used it, when one has.
    pub last_used_at: Option<Timestamp>,
    /// The models the last check listed: each with the chat name the gateway minted (`own.{provider}.{slug}`), the
    /// provider's exact id and a label.
    pub models: Vec<OwnModel>,
    /// The most tokens the key may spend in a UTC day; `None`: no cap (the default).
    pub daily_cap_tokens: Option<u64>,
}

impl fmt::Debug for ModelKeyRow {
    /// The provider, the state and the time: nothing that identifies the key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModelKeyRow")
            .field("provider", &self.provider)
            .field("state", &self.state)
            .field("set_at", &self.set_at)
            .finish_non_exhaustive()
    }
}

/// A clean-up owed: a `cleanup_failed` line of the trail with an id of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Debt {
    /// The line's id: stable, never reused for another line of the owner.
    pub id: u64,
    /// The provider the clean-up is owed on.
    pub provider: ProviderId,
}

/// What happened to a key, for the trail the person sees beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelKeyEventKind {
    /// A first key of that provider was set.
    Set,
    /// A key replaced another.
    Replaced,
    /// The provider refused a call on the key.
    Refused,
    /// The person deleted the key.
    Deleted,
    /// The person set, changed or cleared the daily cap.
    CapChanged,
    /// A key is about to be offered to the vault and the provider. The line is written before the call, so a person who hangs up cannot offer for free. The count of these in the last hour
    /// is what limits how often a person may offer a key.
    Offered,
    /// A version of a key could not be destroyed after a failed set; an operator's sweep finishes it.
    CleanupFailed,
}

impl ModelKeyEventKind {
    /// The spelling stored and sent.
    pub const fn as_str(self) -> &'static str {
        match self {
            ModelKeyEventKind::Set => "set",
            ModelKeyEventKind::Replaced => "replaced",
            ModelKeyEventKind::Refused => "refused",
            ModelKeyEventKind::Deleted => "deleted",
            ModelKeyEventKind::CapChanged => "cap_changed",
            ModelKeyEventKind::Offered => "offered",
            ModelKeyEventKind::CleanupFailed => "cleanup_failed",
        }
    }

    /// The kind spelled `text`.
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "set" => ModelKeyEventKind::Set,
            "replaced" => ModelKeyEventKind::Replaced,
            "refused" => ModelKeyEventKind::Refused,
            "deleted" => ModelKeyEventKind::Deleted,
            "cap_changed" => ModelKeyEventKind::CapChanged,
            "offered" => ModelKeyEventKind::Offered,
            "cleanup_failed" => ModelKeyEventKind::CleanupFailed,
            _ => return None,
        })
    }
}

/// One line of the trail of a key. It holds no key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelKeyEvent {
    /// The provider.
    pub provider: ProviderId,
    /// What happened.
    pub kind: ModelKeyEventKind,
    /// When.
    pub at: Timestamp,
}

/// Why the store did not do what was asked.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ModelKeyStoreError {
    /// The person's other set or delete held the lock for the whole wait.
    #[error("the person's other model key change holds the lock")]
    Busy,
    /// The caller's lease on the person's lock ran out and another change may have taken it: nothing was written.
    #[error("the person's model key change lost its lease")]
    LeaseLost,
    /// The store could not be reached, or failed in a way that may pass.
    #[error("the model key store is unavailable")]
    Unavailable {
        /// The driver's error.
        #[source]
        source: BoxError,
    },
    /// A row does not read back, or the store failed in a way retrying cannot fix.
    #[error("the model key store failed")]
    Internal {
        /// The driver's error.
        #[source]
        source: BoxError,
    },
}

impl ModelKeyStoreError {
    /// The store is down or timed out.
    pub fn unavailable(source: impl Into<BoxError>) -> Self {
        ModelKeyStoreError::Unavailable {
            source: source.into(),
        }
    }

    /// A bug or a broken deployment.
    pub fn internal(source: impl Into<BoxError>) -> Self {
        ModelKeyStoreError::Internal {
            source: source.into(),
        }
    }
}

impl Classify for ModelKeyStoreError {
    fn class(&self) -> ErrorClass {
        match self {
            ModelKeyStoreError::Busy | ModelKeyStoreError::LeaseLost => ErrorClass::Conflict,
            ModelKeyStoreError::Unavailable { .. } => ErrorClass::Transient,
            ModelKeyStoreError::Internal { .. } => ErrorClass::Internal,
        }
    }
}

/// The rows of people's own model keys, and the trail of each. Every method names the owner.
pub trait ModelKeyStore: Send + Sync + 'static {
    /// What holds the person's lock. Dropping it frees the lock.
    type Lock: Send + Sync + 'static;

    /// Takes the lock of `owner`, waiting at most `wait`: one set or delete of a person's keys at a time, across
    /// replicas where the store is shared.
    ///
    /// # Errors
    /// [`ModelKeyStoreError::Busy`] when it was not free within `wait`, and the store's failures.
    fn lock(
        &self,
        owner: &UserId,
        wait: Duration,
    ) -> impl Future<Output = Result<Self::Lock, ModelKeyStoreError>> + Send;

    /// How long the caller still holds `lock`. A change that calls the vault and the gateway one after another stops
    /// starting new calls when little is left, so that it never writes past its lease. A store whose lock cannot end
    /// by itself (a lock of one process) answers [`Duration::MAX`].
    fn lease_left(&self, _lock: &Self::Lock) -> Duration {
        Duration::MAX
    }

    /// [`put`](Self::put), applied only while the caller still holds `lock`: the check and the write are one step in
    /// the store, so a change that outlived its lease and lost the person's lock to another writes nothing.
    ///
    /// The default is for a store whose lock cannot end by itself, as the lock of one process cannot.
    ///
    /// # Errors
    /// [`ModelKeyStoreError::LeaseLost`] when the lease is gone, and the store's failures.
    fn put_held(
        &self,
        _lock: &Self::Lock,
        owner: &UserId,
        row: &ModelKeyRow,
    ) -> impl Future<Output = Result<(), ModelKeyStoreError>> + Send {
        self.put(owner, row)
    }

    /// [`set_state`](Self::set_state) while the caller still holds `lock`.
    ///
    /// # Errors
    /// [`ModelKeyStoreError::LeaseLost`], and the store's failures.
    fn set_state_held(
        &self,
        _lock: &Self::Lock,
        owner: &UserId,
        provider: &ProviderId,
        state: ModelKeyState,
    ) -> impl Future<Output = Result<bool, ModelKeyStoreError>> + Send {
        self.set_state(owner, provider, state)
    }

    /// [`set_cap`](Self::set_cap) while the caller still holds `lock`.
    ///
    /// # Errors
    /// [`ModelKeyStoreError::LeaseLost`], and the store's failures.
    fn set_cap_held(
        &self,
        _lock: &Self::Lock,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> impl Future<Output = Result<bool, ModelKeyStoreError>> + Send {
        self.set_cap(owner, provider, daily_cap_tokens)
    }

    /// [`touch`](Self::touch) while the caller still holds `lock`.
    ///
    /// # Errors
    /// [`ModelKeyStoreError::LeaseLost`], and the store's failures.
    fn touch_held(
        &self,
        _lock: &Self::Lock,
        owner: &UserId,
        provider: &ProviderId,
        at: Timestamp,
    ) -> impl Future<Output = Result<bool, ModelKeyStoreError>> + Send {
        self.touch(owner, provider, at)
    }

    /// [`delete`](Self::delete) while the caller still holds `lock`.
    ///
    /// # Errors
    /// [`ModelKeyStoreError::LeaseLost`], and the store's failures.
    fn delete_held(
        &self,
        _lock: &Self::Lock,
        owner: &UserId,
        provider: &ProviderId,
    ) -> impl Future<Output = Result<bool, ModelKeyStoreError>> + Send {
        self.delete(owner, provider)
    }

    /// The opaque id the vault knows the person by: the owner's id is never in a vault path. It is made once,
    /// from `candidate` (random, 32 lower-case hex digits), kept with the person (it moves with the owner when
    /// the owner's key changes) and answered again on every later call, whatever candidate is offered.
    ///
    /// # Errors
    /// The store's failures.
    fn vault_id(
        &self,
        owner: &UserId,
        candidate: &str,
    ) -> impl Future<Output = Result<String, ModelKeyStoreError>> + Send;

    /// Keeps `row` as the owner's key of its provider: a new row, or the replacement of the one there. The
    /// replacement keeps the cap the person set (the row's `daily_cap_tokens` is not used) and the time of
    /// the last use.
    ///
    /// # Errors
    /// The store's failures.
    fn put(
        &self,
        owner: &UserId,
        row: &ModelKeyRow,
    ) -> impl Future<Output = Result<(), ModelKeyStoreError>> + Send;

    /// The owner's row of `provider`.
    ///
    /// # Errors
    /// The store's failures.
    fn get(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> impl Future<Output = Result<Option<ModelKeyRow>, ModelKeyStoreError>> + Send;

    /// The owner's rows, by provider.
    ///
    /// # Errors
    /// The store's failures.
    fn list(
        &self,
        owner: &UserId,
    ) -> impl Future<Output = Result<Vec<ModelKeyRow>, ModelKeyStoreError>> + Send;

    /// Changes the state of the owner's row; `false` when the owner has none.
    ///
    /// # Errors
    /// The store's failures.
    fn set_state(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        state: ModelKeyState,
    ) -> impl Future<Output = Result<bool, ModelKeyStoreError>> + Send;

    /// Sets the daily cap of the owner's row, or clears it with `None`; `false` when the owner has no row.
    ///
    /// # Errors
    /// The store's failures.
    fn set_cap(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> impl Future<Output = Result<bool, ModelKeyStoreError>> + Send;

    /// Notes that a call used the key at `at`; `false` when the owner has no row.
    ///
    /// # Errors
    /// The store's failures.
    fn touch(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        at: Timestamp,
    ) -> impl Future<Output = Result<bool, ModelKeyStoreError>> + Send;

    /// Deletes the owner's row of `provider`; `false` when there was none. The trail stays.
    ///
    /// # Errors
    /// The store's failures.
    fn delete(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> impl Future<Output = Result<bool, ModelKeyStoreError>> + Send;

    /// Adds a line to the owner's trail.
    ///
    /// # Errors
    /// The store's failures.
    fn record(
        &self,
        owner: &UserId,
        event: &ModelKeyEvent,
    ) -> impl Future<Output = Result<(), ModelKeyStoreError>> + Send;

    /// Writes a debt: a `cleanup_failed` line of `provider` on the owner's trail, and answers its id. A change writes one
    /// before it calls the vault and the gateway, so that a change that dies half-way leaves it. **Every line has an id
    /// of its own**, and a change clears only the lines it wrote or has paid (see
    /// [`clear_debts_held`](Self::clear_debts_held)).
    ///
    /// # Errors
    /// The store's failures.
    fn owe_debt(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        at: Timestamp,
    ) -> impl Future<Output = Result<u64, ModelKeyStoreError>> + Send;

    /// The debts the owner has: each line's id and its provider, the oldest first.
    ///
    /// # Errors
    /// The store's failures.
    fn debts(
        &self,
        owner: &UserId,
    ) -> impl Future<Output = Result<Vec<Debt>, ModelKeyStoreError>> + Send;

    /// Clears the debts with these `ids` (of the owner; an id that is not one, or not there, is nothing) and no other line
    /// of the trail. Used by a caller that has no lease to name, for a store whose lock cannot end.
    ///
    /// # Errors
    /// The store's failures.
    fn clear_debts(
        &self,
        owner: &UserId,
        ids: &[u64],
    ) -> impl Future<Output = Result<(), ModelKeyStoreError>> + Send;

    /// [`clear_debts`](Self::clear_debts), applied only while the caller still holds `lock`, checked in the same
    /// statement as the clear. A change that ran past its lease clears nothing, and the debts stay for whoever holds the
    /// lock now.
    ///
    /// The default is for a store whose lock cannot end by itself.
    ///
    /// # Errors
    /// [`ModelKeyStoreError::LeaseLost`] when the lease is gone, and the store's failures.
    fn clear_debts_held(
        &self,
        _lock: &Self::Lock,
        owner: &UserId,
        ids: &[u64],
    ) -> impl Future<Output = Result<(), ModelKeyStoreError>> + Send {
        self.clear_debts(owner, ids)
    }

    /// The owner's trail, the oldest first.
    ///
    /// # Errors
    /// The store's failures.
    fn events(
        &self,
        owner: &UserId,
    ) -> impl Future<Output = Result<Vec<ModelKeyEvent>, ModelKeyStoreError>> + Send;

    /// Removes every row, every line of the trail and the vault id of the owner (the account is erased).
    ///
    /// # Errors
    /// The store's failures.
    fn erase(&self, owner: &UserId)
    -> impl Future<Output = Result<u64, ModelKeyStoreError>> + Send;

    /// The account erase of a deployment that has no key service now (`ownKeys` is off or was never on), so nothing
    /// can reach the vault or the gateway. A person who holds nothing there is erased here: no row, no debt, and a
    /// trail of offers alone (an offer the provider refused never held a key). `Some` with the count of what was
    /// removed, as [`erase`](Self::erase). `None` when something may still be held: a row, a debt, or a line that
    /// shows a key was once set, whose token counts the gateway keeps until it is told to forget everything. Nothing
    /// is removed then, so that turning the section on again can finish the erase. Under the person's lock, so that a
    /// replica that still has the section on does not set a key in between.
    ///
    /// # Errors
    /// The store's failures, and [`ModelKeyStoreError::Busy`] when the person's lock is not free in a few seconds.
    fn erase_if_never_held(
        &self,
        owner: &UserId,
    ) -> impl Future<Output = Result<Option<u64>, ModelKeyStoreError>> + Send {
        async move {
            let _lock = self.lock(owner, std::time::Duration::from_secs(5)).await?;
            let held = !self.list(owner).await?.is_empty()
                || !self.debts(owner).await?.is_empty()
                || self
                    .events(owner)
                    .await?
                    .iter()
                    .any(|e| e.kind != ModelKeyEventKind::Offered);
            if held {
                return Ok(None);
            }
            self.erase(owner).await.map(Some)
        }
    }
}

/// Why the vault did not do what was asked. It holds no key, no path and no token.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ModelKeyVaultError {
    /// The vault could not be reached, or refused for a reason that may pass.
    #[error("the model key vault is unavailable")]
    Unavailable,
    /// The vault refused the orchestrator, or answered what it cannot read: the deployment's fault.
    #[error("the model key vault refused the orchestrator")]
    Refused,
}

impl Classify for ModelKeyVaultError {
    fn class(&self) -> ErrorClass {
        match self {
            ModelKeyVaultError::Unavailable => ErrorClass::Transient,
            ModelKeyVaultError::Refused => ErrorClass::Internal,
        }
    }
}

/// The vault that holds the keys: **write only**. There is no `read` here, on purpose: no caller of this
/// port, and no adapter behind it, can read a key back.
pub trait ModelKeyVault: Send + Sync + 'static {
    /// Writes `key` as the owner's key of `provider` and answers the version it was given. A write is a new
    /// version: the one before it stays until [`destroy`](Self::destroy) takes it away, so a replacement that
    /// fails its check leaves the old key serving.
    ///
    /// # Errors
    /// [`ModelKeyVaultError`], which holds no part of the key.
    fn write(
        &self,
        vault_id: &str,
        provider: &ProviderId,
        key: &SecretMaterial,
    ) -> impl Future<Output = Result<u64, ModelKeyVaultError>> + Send;

    /// Destroys one version of the key. Idempotent: a version that is not there is a success.
    ///
    /// # Errors
    /// [`ModelKeyVaultError`].
    fn destroy(
        &self,
        vault_id: &str,
        provider: &ProviderId,
        versions: &[u64],
    ) -> impl Future<Output = Result<(), ModelKeyVaultError>> + Send;

    /// Deletes every version and the metadata of the key. Idempotent.
    ///
    /// # Errors
    /// [`ModelKeyVaultError`].
    fn delete(
        &self,
        vault_id: &str,
        provider: &ProviderId,
    ) -> impl Future<Output = Result<(), ModelKeyVaultError>> + Send;

    /// Deletes everything of one person: the key of each of `providers`, every version and the metadata. The caller
    /// passes every provider the person ever had a key of (the rows and the trail), not only today's list.
    /// Idempotent.
    ///
    /// # Errors
    /// [`ModelKeyVaultError`].
    fn erase_person(
        &self,
        vault_id: &str,
        providers: &[ProviderId],
    ) -> impl Future<Output = Result<(), ModelKeyVaultError>> + Send;
}

/// What a check of a key answers when it does not pass: a class, never the provider's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCheckFailure {
    /// The provider said 401 or 403: the key is not one.
    Auth,
    /// The provider said the key has no quota or no credit.
    Quota,
    /// The provider did not answer.
    Unreachable,
}

impl KeyCheckFailure {
    /// The spelling the person's error carries.
    pub const fn as_str(self) -> &'static str {
        match self {
            KeyCheckFailure::Auth => "auth",
            KeyCheckFailure::Quota => "quota",
            KeyCheckFailure::Unreachable => "unreachable",
        }
    }
}

/// Why a call to the gateway did not do what was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ModelKeyGatewayError {
    /// The check did not pass: its class.
    #[error("the provider did not accept the key")]
    Check(KeyCheckFailure),
    /// The gateway could not be reached.
    #[error("the model gateway is unavailable")]
    Unavailable,
    /// The gateway holds a newer version of the key than the one asked for (`409 stale_version`): it refuses to go back.
    /// A `forget` of the provider first, and the check again, puts it back.
    #[error("the model gateway holds a newer version of the key")]
    Stale,
}

impl Classify for ModelKeyGatewayError {
    fn class(&self) -> ErrorClass {
        match self {
            ModelKeyGatewayError::Check(_) => ErrorClass::Rejected,
            ModelKeyGatewayError::Unavailable | ModelKeyGatewayError::Stale => {
                ErrorClass::Transient
            }
        }
    }
}

/// What the gateway says of one key of a person: whether it still serves it and when a call last used it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyStatus {
    /// The provider.
    pub provider: ProviderId,
    /// `Ready`, or `Refused` after the provider answered 401 to a call on the key.
    pub state: ModelKeyState,
    /// When a call last used the key, when one has.
    pub last_used_at: Option<Timestamp>,
}

/// The model gateway, as the orchestrator speaks to it. The gateway reads the key from the vault and calls the
/// provider with it; this port carries no key.
pub trait ModelKeyGateway: Send + Sync + 'static {
    /// Reads `version` of the key of `provider` at the person's `vault_id` from the vault, lists the provider's models with it
    /// and, when it passes, serves that version from then on. Answers the models, each with the chat name the
    /// gateway minted for it, the provider's exact id and a label. The orchestrator keeps the three as they come and
    /// never reads the provider's id out of the name.
    ///
    /// `daily_cap_tokens` is the cap the orchestrator holds for the key (`None`: no cap). It is on **every** check, so a
    /// check that repeats a key the gateway lost can never bring a capped key back uncapped: the orchestrator is the
    /// source of truth of the cap.
    ///
    /// # Errors
    /// [`ModelKeyGatewayError::Check`] with the class, or `Unavailable`.
    fn check(
        &self,
        owner: &UserId,
        vault_id: &str,
        provider: &ProviderId,
        version: u64,
        daily_cap_tokens: Option<u64>,
    ) -> impl Future<Output = Result<Vec<OwnModel>, ModelKeyGatewayError>> + Send;

    /// Drops what the gateway holds of the key: its cache and the provider's `own.` models of the owner.
    ///
    /// # Errors
    /// [`ModelKeyGatewayError::Unavailable`].
    fn forget(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> impl Future<Output = Result<(), ModelKeyGatewayError>> + Send;

    /// Drops everything the gateway holds of the person, every provider: the cache, the directory, the model names,
    /// the caps, the day's counters and the monthly meter. Idempotent. The account's erasure calls it.
    ///
    /// # Errors
    /// [`ModelKeyGatewayError::Unavailable`].
    fn forget_all(
        &self,
        owner: &UserId,
    ) -> impl Future<Output = Result<(), ModelKeyGatewayError>> + Send;

    /// What the gateway holds of the person's keys: one line per provider it serves or has refused. The orchestrator
    /// asks when it lists keys, and writes what it learns (a refusal, the last use) to its rows. There is no
    /// inbound route: the gateway never calls the orchestrator.
    ///
    /// # Errors
    /// [`ModelKeyGatewayError::Unavailable`].
    fn status(
        &self,
        owner: &UserId,
    ) -> impl Future<Output = Result<Vec<KeyStatus>, ModelKeyGatewayError>> + Send;

    /// The tokens the gateway **served on the person's key** in `month`, per `own.` model name: its own meter, the one
    /// fact that may price tokens at zero. An agent's own usage events say nothing here.
    ///
    /// # Errors
    /// [`ModelKeyGatewayError::Unavailable`].
    fn served(
        &self,
        owner: &UserId,
        month: UsageMonth,
    ) -> impl Future<Output = Result<BTreeMap<String, u64>, ModelKeyGatewayError>> + Send;

    /// Tells the gateway the daily cap of the key (`None`: no cap), which it enforces on every call.
    ///
    /// # Errors
    /// [`ModelKeyGatewayError::Unavailable`].
    fn set_cap(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> impl Future<Output = Result<(), ModelKeyGatewayError>> + Send;
}
