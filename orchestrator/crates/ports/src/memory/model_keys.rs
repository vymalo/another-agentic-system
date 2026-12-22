//! In-memory model key ports: [`MemoryModelKeyStore`] (the rows and the trail) and [`MemoryModelKeys`], one fake
//! that is both the vault and the model gateway (`ModelKeyVault` and `ModelKeyGateway`) over one shared state.
//!
//! The fake keeps the shape of the real pair. The vault side **only writes**: nothing public reads a key back.
//! The gateway side is the one reader, and it answers what the real gateway owes:
//!
//! - a check reads the version from the vault and passes only when the "provider" accepts the key;
//! - [`call`](MemoryModelKeys::call) is a run's call on an `own.` model: it uses the key of the **run's person
//!   and no one else's** (another person's run gets `model_not_found`), never falls back to a platform
//!   model, and stops at the day's cap.

use orch_cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Mutex, OwnedMutexGuard};

use orch_core::{
    ModelKeyState, OwnModel, ProviderId, Timestamp, UsageMonth, UserId, own_model_provider,
};

use crate::secrets::SecretMaterial;
use crate::{
    Debt, KeyCheckFailure, KeyStatus, ModelKeyEvent, ModelKeyGateway, ModelKeyGatewayError,
    ModelKeyRow, ModelKeyStore, ModelKeyStoreError, ModelKeyVault, ModelKeyVaultError,
};

#[derive(Debug, Default)]
struct StoreState {
    rows: BTreeMap<(UserId, ProviderId), ModelKeyRow>,
    events: Vec<(UserId, ModelKeyEvent)>,
    /// the debts, each with an id of its own (owner, provider, when)
    debts: Vec<(u64, UserId, ProviderId, Timestamp)>,
    next_debt: u64,
    people: BTreeMap<UserId, String>,
    locks: HashMap<UserId, Arc<Mutex<()>>>,
    /// the generation of each person's lease: a lease is held while its generation is the current one
    leases: HashMap<UserId, u64>,
    lease_left: Option<Duration>,
    unavailable: bool,
    fail_puts: bool,
}

/// An in-memory [`ModelKeyStore`]. Clones share the state.
#[derive(Debug, Clone, Default)]
pub struct MemoryModelKeyStore {
    state: Arc<Cell<StoreState>>,
}

impl MemoryModelKeyStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the store down (`true`) or brings it back.
    pub fn set_unavailable(&self, unavailable: bool) {
        self.state.with(|s| s.unavailable = unavailable);
    }

    /// The owner's key changes (`orch_owner_move`): every row, every line of the trail and the vault id are the
    /// new owner's.
    pub fn move_owner(&self, from: &UserId, to: &UserId) {
        self.state.with(|s| {
            let rows: Vec<_> = s.rows.keys().filter(|(o, _)| o == from).cloned().collect();
            for key in rows {
                if let Some(row) = s.rows.remove(&key) {
                    s.rows.insert((to.clone(), key.1), row);
                }
            }
            for (o, _) in &mut s.events {
                if o == from {
                    *o = to.clone();
                }
            }
            for (_, o, _, _) in &mut s.debts {
                if o == from {
                    *o = to.clone();
                }
            }
            if let Some(id) = s.people.remove(from) {
                s.people.insert(to.clone(), id);
            }
        });
    }

    /// The person's lease ends while its holder goes on, and another change may take the lock: what the holder writes
    /// with the `_held` methods is refused ([`ModelKeyStoreError::LeaseLost`]). What a lock that ran out does in Postgres.
    pub fn lose_lease(&self, owner: &UserId) {
        self.state
            .with(|s| *s.leases.entry(owner.clone()).or_insert(0) += 1);
    }

    /// The owner's row of `provider` is deleted at once, as a competing delete does. A test helper: it takes no lock.
    pub fn delete_now(&self, owner: &UserId, provider: &ProviderId) {
        self.state.with(|s| {
            s.rows.remove(&(owner.clone(), provider.clone()));
        });
    }

    /// The person's lease ends **and** another change may take the lock at once: the lock is a new one, as a lease row that
    /// ran out is in Postgres. The holder goes on, and what it writes with the `_held` methods is refused. A test helper.
    pub fn steal_lease(&self, owner: &UserId) {
        self.state.with(|s| {
            *s.leases.entry(owner.clone()).or_insert(0) += 1;
            s.locks.insert(owner.clone(), Arc::new(Mutex::new(())));
        });
    }

    /// What the next leases report as left (`None`: they never run out, as the lock of one process does).
    pub fn set_lease_left(&self, left: Option<Duration>) {
        self.state.with(|s| s.lease_left = left);
    }

    fn held(&self, lock: &MemoryLease) -> Result<(), ModelKeyStoreError> {
        let current = self
            .state
            .with(|s| s.leases.get(&lock.owner).copied().unwrap_or(0));
        if current == lock.generation {
            Ok(())
        } else {
            Err(ModelKeyStoreError::LeaseLost)
        }
    }

    /// Whether the owner has a clean-up owed: a `cleanup_failed` line. A test helper that reads at once.
    pub fn owes_now(&self, owner: &UserId) -> bool {
        self.state
            .with(|s| s.debts.iter().any(|(_, who, _, _)| who == owner))
    }

    /// Takes every row, line of the trail and vault id of `other` into this store, as two processes of one deployment
    /// read one database. A test helper.
    pub fn copy_from(&self, other: &MemoryModelKeyStore) {
        let (rows, events, people, debts, next) = other.state.with(|s| {
            (
                s.rows.clone(),
                s.events.clone(),
                s.people.clone(),
                s.debts.clone(),
                s.next_debt,
            )
        });
        self.state.with(|s| {
            s.rows = rows;
            s.events = events;
            s.people = people;
            s.debts = debts;
            s.next_debt = next;
        });
    }

    /// Makes `put` fail (`true`) while everything else works, as a store that goes down between two calls does.
    pub fn set_put_fails(&self, fails: bool) {
        self.state.with(|s| s.fail_puts = fails);
    }

    fn up(&self) -> Result<(), ModelKeyStoreError> {
        if self.state.with(|s| s.unavailable) {
            Err(ModelKeyStoreError::unavailable("the store is down"))
        } else {
            Ok(())
        }
    }
}

/// What [`MemoryModelKeyStore::lock`] holds: the person's mutex and the generation of the lease.
#[derive(Debug)]
pub struct MemoryLease {
    _guard: OwnedMutexGuard<()>,
    owner: UserId,
    generation: u64,
}

impl ModelKeyStore for MemoryModelKeyStore {
    type Lock = MemoryLease;

    async fn lock(&self, owner: &UserId, wait: Duration) -> Result<Self::Lock, ModelKeyStoreError> {
        self.up()?;
        let mutex = self
            .state
            .with(|s| Arc::clone(s.locks.entry(owner.clone()).or_default()));
        let guard = tokio::time::timeout(wait, mutex.lock_owned())
            .await
            .map_err(|_| ModelKeyStoreError::Busy)?;
        // a new holder is a new generation
        let generation = self.state.with(|s| {
            let g = s.leases.entry(owner.clone()).or_insert(0);
            *g += 1;
            *g
        });
        Ok(MemoryLease {
            _guard: guard,
            owner: owner.clone(),
            generation,
        })
    }

    fn lease_left(&self, lock: &Self::Lock) -> Duration {
        // a lease that ended (another change took the lock) has nothing left, whatever the clock says
        if self.held(lock).is_err() {
            return Duration::ZERO;
        }
        self.state.with(|s| s.lease_left).unwrap_or(Duration::MAX)
    }

    async fn put_held(
        &self,
        lock: &Self::Lock,
        owner: &UserId,
        row: &ModelKeyRow,
    ) -> Result<(), ModelKeyStoreError> {
        self.held(lock)?;
        self.put(owner, row).await
    }

    async fn set_state_held(
        &self,
        lock: &Self::Lock,
        owner: &UserId,
        provider: &ProviderId,
        state: ModelKeyState,
    ) -> Result<bool, ModelKeyStoreError> {
        self.held(lock)?;
        self.set_state(owner, provider, state).await
    }

    async fn set_cap_held(
        &self,
        lock: &Self::Lock,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> Result<bool, ModelKeyStoreError> {
        self.held(lock)?;
        self.set_cap(owner, provider, daily_cap_tokens).await
    }

    async fn touch_held(
        &self,
        lock: &Self::Lock,
        owner: &UserId,
        provider: &ProviderId,
        at: Timestamp,
    ) -> Result<bool, ModelKeyStoreError> {
        self.held(lock)?;
        self.touch(owner, provider, at).await
    }

    async fn delete_held(
        &self,
        lock: &Self::Lock,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<bool, ModelKeyStoreError> {
        self.held(lock)?;
        self.delete(owner, provider).await
    }

    async fn vault_id(
        &self,
        owner: &UserId,
        candidate: &str,
    ) -> Result<String, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.people
                .entry(owner.clone())
                .or_insert_with(|| candidate.to_owned())
                .clone()
        }))
    }

    async fn put(&self, owner: &UserId, row: &ModelKeyRow) -> Result<(), ModelKeyStoreError> {
        self.up()?;
        if self.state.with(|s| s.fail_puts) {
            return Err(ModelKeyStoreError::unavailable("a put fails"));
        }
        self.state.with(|s| {
            let key = (owner.clone(), row.provider.clone());
            let mut next = row.clone();
            if let Some(old) = s.rows.get(&key) {
                next.daily_cap_tokens = old.daily_cap_tokens;
                next.last_used_at = old.last_used_at;
            }
            s.rows.insert(key, next);
        });
        Ok(())
    }

    async fn get(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<Option<ModelKeyRow>, ModelKeyStoreError> {
        self.up()?;
        Ok(self
            .state
            .with(|s| s.rows.get(&(owner.clone(), provider.clone())).cloned()))
    }

    async fn list(&self, owner: &UserId) -> Result<Vec<ModelKeyRow>, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.rows
                .iter()
                .filter(|((o, _), _)| o == owner)
                .map(|(_, row)| row.clone())
                .collect()
        }))
    }

    async fn set_state(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        state: ModelKeyState,
    ) -> Result<bool, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.rows
                .get_mut(&(owner.clone(), provider.clone()))
                .map(|row| row.state = state)
                .is_some()
        }))
    }

    async fn set_cap(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> Result<bool, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.rows
                .get_mut(&(owner.clone(), provider.clone()))
                .map(|row| row.daily_cap_tokens = daily_cap_tokens)
                .is_some()
        }))
    }

    async fn touch(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        at: Timestamp,
    ) -> Result<bool, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.rows
                .get_mut(&(owner.clone(), provider.clone()))
                .map(|row| row.last_used_at = Some(at))
                .is_some()
        }))
    }

    async fn delete(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<bool, ModelKeyStoreError> {
        self.up()?;
        Ok(self
            .state
            .with(|s| s.rows.remove(&(owner.clone(), provider.clone())).is_some()))
    }

    async fn record(
        &self,
        owner: &UserId,
        event: &ModelKeyEvent,
    ) -> Result<(), ModelKeyStoreError> {
        self.up()?;
        if event.kind == crate::ModelKeyEventKind::CleanupFailed {
            // a debt is a line with an id of its own
            self.owe_debt(owner, &event.provider, event.at).await?;
            return Ok(());
        }
        self.state
            .with(|s| s.events.push((owner.clone(), event.clone())));
        Ok(())
    }

    async fn owe_debt(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        at: Timestamp,
    ) -> Result<u64, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.next_debt += 1;
            let id = s.next_debt;
            s.debts.push((id, owner.clone(), provider.clone(), at));
            id
        }))
    }

    async fn debts(&self, owner: &UserId) -> Result<Vec<Debt>, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.debts
                .iter()
                .filter(|(_, who, _, _)| who == owner)
                .map(|(id, _, provider, _)| Debt {
                    id: *id,
                    provider: provider.clone(),
                })
                .collect()
        }))
    }

    async fn clear_debts(&self, owner: &UserId, ids: &[u64]) -> Result<(), ModelKeyStoreError> {
        self.up()?;
        self.state.with(|s| {
            s.debts
                .retain(|(id, who, _, _)| !(who == owner && ids.contains(id)))
        });
        Ok(())
    }

    async fn clear_debts_held(
        &self,
        lock: &Self::Lock,
        owner: &UserId,
        ids: &[u64],
    ) -> Result<(), ModelKeyStoreError> {
        self.held(lock)?;
        self.clear_debts(owner, ids).await
    }

    async fn events(&self, owner: &UserId) -> Result<Vec<ModelKeyEvent>, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            let mut all: Vec<ModelKeyEvent> = s
                .events
                .iter()
                .filter(|(o, _)| o == owner)
                .map(|(_, e)| e.clone())
                .collect();
            all.extend(s.debts.iter().filter(|(_, o, _, _)| o == owner).map(
                |(_, _, provider, at)| ModelKeyEvent {
                    provider: provider.clone(),
                    kind: crate::ModelKeyEventKind::CleanupFailed,
                    at: *at,
                },
            ));
            all.sort_by_key(|e| e.at);
            all
        }))
    }

    async fn erase(&self, owner: &UserId) -> Result<u64, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            let before = s.rows.len() + s.events.len() + s.debts.len() + s.people.len();
            s.rows.retain(|(o, _), _| o != owner);
            s.events.retain(|(o, _)| o != owner);
            s.debts.retain(|(_, o, _, _)| o != owner);
            s.people.remove(owner);
            (before - s.rows.len() - s.events.len() - s.debts.len() - s.people.len()) as u64
        }))
    }
}

/// Why a run's call on an own model was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnCallRefusal {
    /// The model is not one of the run's person's keys: `404 model_not_found`.
    ModelNotFound,
    /// The key is at its daily cap: no call goes to the provider.
    CapReached,
}

/// What a call of the fake does when the chaos hook says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// As it always does.
    Ok,
    /// The call fails before it does anything.
    Fail,
    /// The call does what it was asked, and its answer is lost.
    LoseAnswer,
}

/// What the hook of the fake is: it is told which call is made and the number of the call, may run other things (a
/// competing change, the end of a lease) and answers what the call does.
pub type ChaosHook =
    Arc<dyn Fn(&'static str, u64) -> futures::future::BoxFuture<'static, Fault> + Send + Sync>;

/// The chaos hook, which has no `Debug`.
#[derive(Default, Clone)]
struct Chaos(Option<ChaosHook>);

impl std::fmt::Debug for Chaos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Chaos")
    }
}

/// A function the test hands to the fake; it has no `Debug`.
#[derive(Default)]
struct Hook(Option<Arc<dyn Fn() + Send + Sync>>);

impl std::fmt::Debug for Hook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hook")
    }
}

#[derive(Debug, Default)]
struct VaultState {
    /// (vault id, provider) -> version -> key. Only the gateway side reads it.
    versions: BTreeMap<(String, ProviderId), BTreeMap<u64, String>>,
    counters: BTreeMap<(String, ProviderId), u64>,
    /// the key values the "provider" accepts
    accepted: BTreeSet<String>,
    /// the models the "provider" lists, per provider
    models: BTreeMap<ProviderId, Vec<OwnModel>>,
    /// what the gateway serves: the person's vault id and the version of each key that passed its check
    serving: BTreeMap<(UserId, ProviderId), (String, u64)>,
    caps: BTreeMap<(UserId, ProviderId), Option<u64>>,
    /// keys the provider refused, and when a call last used a key
    refused: BTreeSet<(UserId, ProviderId)>,
    last_used: BTreeMap<(UserId, ProviderId), Timestamp>,
    status_calls: u64,
    forget_alls: u64,
    /// tokens spent today, per key
    spent: BTreeMap<(UserId, ProviderId), u64>,
    /// the tokens the gateway served on a person's key, per own model id and month: its own meter
    served: BTreeMap<(UserId, UsageMonth), BTreeMap<String, u64>>,
    /// the month the fake's calls are in
    month: Option<UsageMonth>,
    fail_check: Option<KeyCheckFailure>,
    /// the next check stores what it was asked and then does not answer (a timeout the gateway outlived)
    store_then_hang: bool,
    /// the next check stores what it was asked and then the gateway is gone: that check and every call after it fail
    store_then_vanish: bool,
    /// the next check stores what it was asked and then answers a failure of the check
    store_then_fail: Option<KeyCheckFailure>,
    /// the next write lands, and its answer is lost
    lose_write_answer: bool,
    /// runs once at the start of the next check, as a competing change does while a slow check goes on
    on_check: Hook,
    chaos: Chaos,
    steps: u64,
    /// moves with every store and forget of a person: a check that read before one stores nothing, as the gateway's epoch
    moved: u64,
    /// the most versions one destroy named
    largest_destroy: usize,
    vault_down: bool,
    gateway_down: bool,
    /// `destroy` fails this many more times
    destroy_fails: u32,
    writes: u64,
}

/// One fake that is the vault (write only) and the gateway (the one reader). Clones share the state.
///
/// It is the gateway's executable specification, not the gateway: a test that runs on it proves the orchestrator's
/// side of the contract and says nothing of how the production gateway enforces isolation or the cap.
#[derive(Debug, Clone, Default)]
pub struct MemoryModelKeys {
    state: Arc<Cell<VaultState>>,
}

impl MemoryModelKeys {
    /// An empty vault and a gateway that knows no provider.
    pub fn new() -> Self {
        Self::default()
    }

    /// The "provider" accepts `key` from now on.
    pub fn accept(&self, key: &str) {
        self.state.with(|s| {
            s.accepted.insert(key.to_owned());
        });
    }

    /// The "provider" lists `models` for any good key. Each id must already fit a chat name (`a-z0-9._-`): the
    /// gateway names it `own.{provider}.{id}` and labels it `Model {id}`, so a test can tell the label from the name
    /// and from the provider's id. For other ids, see [`list_named_models`](Self::list_named_models).
    pub fn list_models(&self, provider: &str, models: &[&str]) {
        let id = ProviderId::parse(provider).unwrap_or_else(|e| panic!("{e}"));
        let models = models
            .iter()
            .map(|m| {
                OwnModel::new(
                    &id,
                    &format!("own.{provider}.{m}"),
                    m,
                    &format!("Model {m}"),
                )
                .unwrap_or_else(|| panic!("{m:?} does not fit a chat name"))
            })
            .collect();
        self.state.with(|s| {
            s.models.insert(id, models);
        });
    }

    /// The "provider" lists these models, each as `(name, provider's id, label)`, for any good key: the gateway's
    /// own naming, for ids that do not fit a chat name.
    pub fn list_named_models(&self, provider: &str, models: &[(&str, &str, &str)]) {
        let id = ProviderId::parse(provider).unwrap_or_else(|e| panic!("{e}"));
        let models = models
            .iter()
            .map(|(name, exact, label)| {
                OwnModel::new(&id, name, exact, label)
                    .unwrap_or_else(|| panic!("{name:?} is not a usable own model name"))
            })
            .collect();
        self.state.with(|s| {
            s.models.insert(id, models);
        });
    }

    /// The "provider" lists `models` as they are, checked or not: a gateway that answers a name that is no chat name.
    pub fn list_raw_models(&self, provider: &str, models: Vec<OwnModel>) {
        let id = ProviderId::parse(provider).unwrap_or_else(|e| panic!("{e}"));
        self.state.with(|s| {
            s.models.insert(id, models);
        });
    }

    /// The most versions one destroy named so far: the request stays as small as the window of the service allows.
    pub fn largest_destroy(&self) -> usize {
        self.state.with(|s| s.largest_destroy)
    }

    /// `hook` runs at the start of **every** call of the vault and the gateway (`vault.write`, `gateway.check`, and so on,
    /// with the number of the call) and says what the call does: nothing out of the way, fail before it acts, or act and
    /// lose its answer. It may run a competing change, or end a lease, before it answers. `None` takes it away.
    pub fn set_chaos(&self, hook: Option<ChaosHook>) {
        self.state.with(|s| s.chaos = Chaos(hook));
    }

    async fn chaos(&self, call: &'static str) -> Fault {
        let (hook, step) = self.state.with(|s| {
            s.steps += 1;
            (s.chaos.0.clone(), s.steps)
        });
        match hook {
            Some(hook) => hook(call, step).await,
            None => Fault::Ok,
        }
    }

    /// `hook` runs once when the next check starts (a competing change while a slow check goes on).
    pub fn on_check(&self, hook: impl Fn() + Send + Sync + 'static) {
        self.state.with(|s| s.on_check = Hook(Some(Arc::new(hook))));
    }

    /// The next write to the vault lands and its answer is lost: the caller gets `Unavailable` and a live version nobody
    /// recorded.
    pub fn lose_next_write_answer(&self, on: bool) {
        self.state.with(|s| s.lose_write_answer = on);
    }

    /// The next check stores the version it is asked to serve and then the gateway is gone (it restarts, or the line is
    /// lost): that check and every call after it, a `forget` and a second check included, answer `Unavailable` until
    /// [`set_gateway_down`](Self::set_gateway_down) brings it back.
    pub fn check_stores_then_the_gateway_vanishes(&self, on: bool) {
        self.state.with(|s| s.store_then_vanish = on);
    }

    /// The next check stores the version it is asked to serve and then answers `failure`: the gateway took the key and the
    /// answer says it did not.
    pub fn check_stores_then_fails(&self, failure: Option<KeyCheckFailure>) {
        self.state.with(|s| s.store_then_fail = failure);
    }

    /// The versions of the person's key of `provider` that the vault holds, whoever it is for.
    pub fn versions_of(&self, vault_id: &str, provider: &str) -> Vec<u64> {
        let Ok(provider) = ProviderId::parse(provider) else {
            return Vec::new();
        };
        self.state.with(|s| {
            s.versions
                .get(&(vault_id.to_owned(), provider))
                .map(|v| v.keys().copied().collect())
                .unwrap_or_default()
        })
    }

    /// The next check stores the version it is asked to serve, and then answers `Unavailable`: the caller timed out
    /// while the gateway went on.
    pub fn check_stores_then_times_out(&self, on: bool) {
        self.state.with(|s| s.store_then_hang = on);
    }

    /// The vault version of the person's key of `provider` that the gateway serves, when it serves one.
    pub fn served_version(&self, owner: &UserId, provider: &str) -> Option<u64> {
        let provider = ProviderId::parse(provider).ok()?;
        self.state
            .with(|s| s.serving.get(&(owner.clone(), provider)).map(|(_, v)| *v))
    }

    /// The next checks fail with `failure` (`None`: they pass again).
    pub fn fail_checks(&self, failure: Option<KeyCheckFailure>) {
        self.state.with(|s| s.fail_check = failure);
    }

    /// The provider refused the person's key of `provider` on a call: the gateway's status says `refused` from now on.
    pub fn refuse(&self, owner: &UserId, provider: &str) {
        let provider = ProviderId::parse(provider).unwrap_or_else(|e| panic!("{e}"));
        self.state.with(|s| {
            s.refused.insert((owner.clone(), provider));
        });
    }

    /// A call used the person's key of `provider` at `at`: the gateway's status says so.
    pub fn used_at(&self, owner: &UserId, provider: &str, at: Timestamp) {
        let provider = ProviderId::parse(provider).unwrap_or_else(|e| panic!("{e}"));
        self.state.with(|s| {
            s.last_used.insert((owner.clone(), provider), at);
        });
    }

    /// The gateway loses what it served of the person's key of `provider` (a restart with no store), so its status no
    /// longer lists it.
    pub fn lose(&self, owner: &UserId, provider: &str) {
        let provider = ProviderId::parse(provider).unwrap_or_else(|e| panic!("{e}"));
        self.state.with(|s| {
            s.serving.remove(&(owner.clone(), provider.clone()));
            s.caps.remove(&(owner.clone(), provider));
        });
    }

    /// How many times the gateway was asked for a status, and how many times to forget everything of a person.
    pub fn status_and_forget_all_calls(&self) -> (u64, u64) {
        self.state.with(|s| (s.status_calls, s.forget_alls))
    }

    /// Takes the vault down (`true`) or brings it back.
    pub fn set_vault_down(&self, down: bool) {
        self.state.with(|s| s.vault_down = down);
    }

    /// Takes the gateway down (`true`) or brings it back.
    pub fn set_gateway_down(&self, down: bool) {
        self.state.with(|s| s.gateway_down = down);
    }

    /// The UTC month the fake's next calls are in (the default is 2026-12).
    pub fn set_month(&self, month: UsageMonth) {
        self.state.with(|s| s.month = Some(month));
    }

    /// The next `n` destroys fail, as a vault that is down for a moment does.
    pub fn fail_destroys(&self, n: u32) {
        self.state.with(|s| s.destroy_fails = n);
    }

    /// How many versions of keys the vault holds, of everybody.
    pub fn versions_held(&self) -> usize {
        self.state
            .with(|s| s.versions.values().map(BTreeMap::len).sum())
    }

    /// How many writes the vault took.
    pub fn writes(&self) -> u64 {
        self.state.with(|s| s.writes)
    }

    /// Whether the vault holds anything at all under `vault_id`.
    pub fn holds_anything_of(&self, vault_id: &str) -> bool {
        self.state
            .with(|s| s.versions.keys().any(|(id, _)| id == vault_id))
    }

    /// The cap the gateway holds for a key.
    pub fn cap_of(&self, owner: &UserId, provider: &str) -> Option<u64> {
        let provider = ProviderId::parse(provider).ok()?;
        self.state
            .with(|s| s.caps.get(&(owner.clone(), provider)).copied().flatten())
    }

    /// The tokens a key spent in the day.
    pub fn spent_of(&self, owner: &UserId, provider: &str) -> u64 {
        let Ok(provider) = ProviderId::parse(provider) else {
            return 0;
        };
        self.state.with(|s| {
            s.spent
                .get(&(owner.clone(), provider))
                .copied()
                .unwrap_or(0)
        })
    }

    /// Starts the key's day again: the tokens it spent so far no longer count (the UTC day turned).
    pub fn forget_spent(&self, owner: &UserId, provider: &str) {
        if let Ok(provider) = ProviderId::parse(provider) {
            self.state.with(|s| {
                s.spent.remove(&(owner.clone(), provider));
            });
        }
    }

    /// Whether the gateway serves the person's key of `provider`.
    pub fn serves(&self, owner: &UserId, provider: &str) -> bool {
        ProviderId::parse(provider).is_ok_and(|p| {
            self.state
                .with(|s| s.serving.contains_key(&(owner.clone(), p)))
        })
    }

    /// A run of `person` calls the own model `model_id` and spends `tokens`: the gateway side. It answers the
    /// key the call went out with, as the provider would see it, so a test can see whose it was. A call that
    /// would take the day past the key's cap is refused whole: the day never goes past the cap.
    ///
    /// # Errors
    /// [`OwnCallRefusal::ModelNotFound`] when `person` holds no served key that lists the model, and
    /// [`OwnCallRefusal::CapReached`] when the call would take the day past the key's cap.
    pub fn call(
        &self,
        person: &UserId,
        model_id: &str,
        tokens: u64,
    ) -> Result<String, OwnCallRefusal> {
        let provider = own_model_provider(model_id).ok_or(OwnCallRefusal::ModelNotFound)?;
        let provider = ProviderId::parse(provider).map_err(|_| OwnCallRefusal::ModelNotFound)?;
        self.state.with(|s| {
            let key = (person.clone(), provider);
            let (vault_id, version) = s
                .serving
                .get(&key)
                .cloned()
                .ok_or(OwnCallRefusal::ModelNotFound)?;
            let lists = s
                .models
                .get(&key.1)
                .is_some_and(|models| models.iter().any(|m| m.name() == model_id));
            if !lists {
                return Err(OwnCallRefusal::ModelNotFound);
            }
            let spent = s.spent.get(&key).copied().unwrap_or(0);
            let after = spent.saturating_add(tokens);
            if let Some(Some(cap)) = s.caps.get(&key)
                && after > *cap
            {
                return Err(OwnCallRefusal::CapReached);
            }
            let used = s
                .versions
                .get(&(vault_id, key.1.clone()))
                .and_then(|versions| versions.get(&version))
                .cloned()
                .ok_or(OwnCallRefusal::ModelNotFound)?;
            s.spent.insert(key, after);
            let month = s
                .month
                .unwrap_or_else(|| "2026-12".parse().unwrap_or_else(|_| unreachable!()));
            *s.served
                .entry((person.clone(), month))
                .or_default()
                .entry(model_id.to_owned())
                .or_insert(0) += tokens;
            Ok(used)
        })
    }
}

impl ModelKeyVault for MemoryModelKeys {
    async fn write(
        &self,
        vault_id: &str,
        provider: &ProviderId,
        key: &SecretMaterial,
    ) -> Result<u64, ModelKeyVaultError> {
        let fault = self.chaos("vault.write").await;
        if fault == Fault::Fail {
            return Err(ModelKeyVaultError::Unavailable);
        }
        let text =
            String::from_utf8(key.expose().to_vec()).map_err(|_| ModelKeyVaultError::Refused)?;
        let out = self.state.with(|s| {
            if s.vault_down {
                return Err(ModelKeyVaultError::Unavailable);
            }
            let id = (vault_id.to_owned(), provider.clone());
            let counter = s.counters.entry(id.clone()).or_insert(0);
            *counter += 1;
            let version = *counter;
            s.versions.entry(id).or_default().insert(version, text);
            s.writes += 1;
            if s.lose_write_answer {
                s.lose_write_answer = false;
                return Err(ModelKeyVaultError::Unavailable);
            }
            Ok(version)
        });
        if fault == Fault::LoseAnswer && out.is_ok() {
            return Err(ModelKeyVaultError::Unavailable);
        }
        out
    }

    async fn destroy(
        &self,
        vault_id: &str,
        provider: &ProviderId,
        gone: &[u64],
    ) -> Result<(), ModelKeyVaultError> {
        // KV v2 answers 400 to a destroy that names no version
        if gone.is_empty() {
            return Err(ModelKeyVaultError::Refused);
        }
        let fault = self.chaos("vault.destroy").await;
        if fault == Fault::Fail {
            return Err(ModelKeyVaultError::Unavailable);
        }
        let out = self.state.with(|s| {
            if s.vault_down || s.destroy_fails > 0 {
                s.destroy_fails = s.destroy_fails.saturating_sub(1);
                return Err(ModelKeyVaultError::Unavailable);
            }
            s.largest_destroy = s.largest_destroy.max(gone.len());
            if let Some(versions) = s.versions.get_mut(&(vault_id.to_owned(), provider.clone())) {
                versions.retain(|v, _| !gone.contains(v));
            }
            s.versions.retain(|_, v| !v.is_empty());
            Ok(())
        });
        if fault == Fault::LoseAnswer && out.is_ok() {
            return Err(ModelKeyVaultError::Unavailable);
        }
        out
    }

    async fn delete(
        &self,
        vault_id: &str,
        provider: &ProviderId,
    ) -> Result<(), ModelKeyVaultError> {
        let fault = self.chaos("vault.delete").await;
        if fault == Fault::Fail {
            return Err(ModelKeyVaultError::Unavailable);
        }
        let out = self.state.with(|s| {
            if s.vault_down {
                return Err(ModelKeyVaultError::Unavailable);
            }
            s.versions.remove(&(vault_id.to_owned(), provider.clone()));
            s.counters.remove(&(vault_id.to_owned(), provider.clone()));
            Ok(())
        });
        if fault == Fault::LoseAnswer && out.is_ok() {
            return Err(ModelKeyVaultError::Unavailable);
        }
        out
    }

    async fn erase_person(
        &self,
        vault_id: &str,
        providers: &[ProviderId],
    ) -> Result<(), ModelKeyVaultError> {
        let fault = self.chaos("vault.erase_person").await;
        if fault == Fault::Fail {
            return Err(ModelKeyVaultError::Unavailable);
        }
        // as KV v2 does, it deletes only the paths it is named
        let out = self.state.with(|s| {
            if s.vault_down {
                return Err(ModelKeyVaultError::Unavailable);
            }
            s.versions
                .retain(|(id, p), _| !(id == vault_id && providers.contains(p)));
            Ok(())
        });
        if fault == Fault::LoseAnswer && out.is_ok() {
            return Err(ModelKeyVaultError::Unavailable);
        }
        out
    }
}

impl ModelKeyGateway for MemoryModelKeys {
    async fn check(
        &self,
        owner: &UserId,
        vault_id: &str,
        provider: &ProviderId,
        version: u64,
        daily_cap_tokens: Option<u64>,
    ) -> Result<Vec<OwnModel>, ModelKeyGatewayError> {
        // the gateway reads the vault first and stores last: what happens meanwhile happens between the two
        let moved = self.state.with(|s| s.moved);
        let read = self.state.with(|s| {
            s.versions
                .get(&(vault_id.to_owned(), provider.clone()))
                .and_then(|versions| versions.get(&version))
                .cloned()
        });
        let fault = self.chaos("gateway.check").await;
        if fault == Fault::Fail {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        if let Some(hook) = self.state.with(|s| s.on_check.0.take()) {
            hook();
        }
        let out = self.state.with(|s| {
            if s.gateway_down {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            if let Some(failure) = s.fail_check {
                return Err(ModelKeyGatewayError::Check(failure));
            }
            let key = read
                .as_ref()
                .ok_or(ModelKeyGatewayError::Check(KeyCheckFailure::Auth))?;
            if !s.accepted.contains(key) {
                return Err(ModelKeyGatewayError::Check(KeyCheckFailure::Auth));
            }
            // the gateway refuses a version below the one it holds (`409 stale_version`); the same version again repeats
            if s.serving
                .get(&(owner.clone(), provider.clone()))
                .is_some_and(|(_, held)| *held > version)
            {
                return Err(ModelKeyGatewayError::Stale);
            }
            if s.moved != moved {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            s.moved += 1;
            s.serving.insert(
                (owner.clone(), provider.clone()),
                (vault_id.to_owned(), version),
            );
            s.caps
                .insert((owner.clone(), provider.clone()), daily_cap_tokens);
            if s.store_then_hang {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            if s.store_then_vanish {
                s.store_then_vanish = false;
                s.gateway_down = true;
                return Err(ModelKeyGatewayError::Unavailable);
            }
            if let Some(failure) = s.store_then_fail.take() {
                return Err(ModelKeyGatewayError::Check(failure));
            }
            Ok(s.models.get(provider).cloned().unwrap_or_default())
        });
        if fault == Fault::LoseAnswer && out.is_ok() {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        out
    }

    async fn forget(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<(), ModelKeyGatewayError> {
        let fault = self.chaos("gateway.forget").await;
        if fault == Fault::Fail {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        let out = self.state.with(|s| {
            s.moved += 1;
            if s.gateway_down {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            let id = (owner.clone(), provider.clone());
            s.serving.remove(&id);
            s.refused.remove(&id);
            s.last_used.remove(&id);
            s.caps.remove(&id);
            // the day's counter outlives a `forget` of one provider (it expires by itself); only `forget_all` drops it
            Ok(())
        });
        if fault == Fault::LoseAnswer && out.is_ok() {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        out
    }

    async fn forget_all(&self, owner: &UserId) -> Result<(), ModelKeyGatewayError> {
        let fault = self.chaos("gateway.forget_all").await;
        if fault == Fault::Fail {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        let out = self.state.with(|s| {
            if s.gateway_down {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            s.forget_alls += 1;
            s.serving.retain(|(who, _), _| who != owner);
            s.caps.retain(|(who, _), _| who != owner);
            s.spent.retain(|(who, _), _| who != owner);
            s.refused.retain(|(who, _)| who != owner);
            s.last_used.retain(|(who, _), _| who != owner);
            s.served.retain(|(who, _), _| who != owner);
            Ok(())
        });
        if fault == Fault::LoseAnswer && out.is_ok() {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        out
    }

    async fn status(&self, owner: &UserId) -> Result<Vec<KeyStatus>, ModelKeyGatewayError> {
        let fault = self.chaos("gateway.status").await;
        if fault == Fault::Fail {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        let out = self.state.with(|s| {
            if s.gateway_down {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            s.status_calls += 1;
            Ok(s.serving
                .keys()
                .filter(|(who, _)| who == owner)
                .map(|(who, provider)| {
                    let id = (who.clone(), provider.clone());
                    KeyStatus {
                        provider: provider.clone(),
                        state: if s.refused.contains(&id) {
                            ModelKeyState::Refused
                        } else {
                            ModelKeyState::Ready
                        },
                        last_used_at: s.last_used.get(&id).copied(),
                    }
                })
                .collect())
        });
        if fault == Fault::LoseAnswer && out.is_ok() {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        out
    }

    async fn served(
        &self,
        owner: &UserId,
        month: UsageMonth,
    ) -> Result<BTreeMap<String, u64>, ModelKeyGatewayError> {
        let fault = self.chaos("gateway.served").await;
        if fault == Fault::Fail {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        let out = self.state.with(|s| {
            if s.gateway_down {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            Ok(s.served
                .get(&(owner.clone(), month))
                .cloned()
                .unwrap_or_default())
        });
        if fault == Fault::LoseAnswer && out.is_ok() {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        out
    }

    async fn set_cap(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> Result<(), ModelKeyGatewayError> {
        let fault = self.chaos("gateway.set_cap").await;
        if fault == Fault::Fail {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        let out = self.state.with(|s| {
            if s.gateway_down {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            s.caps
                .insert((owner.clone(), provider.clone()), daily_cap_tokens);
            Ok(())
        });
        if fault == Fault::LoseAnswer && out.is_ok() {
            return Err(ModelKeyGatewayError::Unavailable);
        }
        out
    }
}
