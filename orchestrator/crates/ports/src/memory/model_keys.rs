//! In-memory model key ports: [`MemoryModelKeyStore`] (the rows and the trail) and [`MemoryModelKeys`], one fake
//! that is both the vault and the model gateway (`ModelKeyVault` and `ModelKeyGateway`) over one shared state.
//!
//! The fake keeps the shape of the real pair. The vault side **only writes**: nothing public reads a key back.
//! The gateway side is the one reader, and it answers what the real gateway owes:
//!
//! - a check reads the version from the vault and passes only when the "provider" accepts the key;
//! - [`call`](MemoryModelKeys::call) is a run's call on an `own/` model: it uses the key of the **run's person
//!   and no one else's** (another person's run gets `model_not_found`), never falls back to a platform
//!   model, and stops at the day's cap.

use orch_cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orch_core::{ModelKeyState, ProviderId, Timestamp, UserId, parse_own_model};

use crate::secrets::SecretMaterial;
use crate::{
    KeyCheckFailure, ModelKeyEvent, ModelKeyGateway, ModelKeyGatewayError, ModelKeyRow,
    ModelKeyStore, ModelKeyStoreError, ModelKeyVault, ModelKeyVaultError,
};

#[derive(Debug, Default)]
struct StoreState {
    rows: BTreeMap<(UserId, ProviderId), ModelKeyRow>,
    events: Vec<(UserId, ModelKeyEvent)>,
    unavailable: bool,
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

    fn up(&self) -> Result<(), ModelKeyStoreError> {
        if self.state.with(|s| s.unavailable) {
            Err(ModelKeyStoreError::unavailable("the store is down"))
        } else {
            Ok(())
        }
    }
}

impl ModelKeyStore for MemoryModelKeyStore {
    async fn put(&self, owner: &UserId, row: &ModelKeyRow) -> Result<(), ModelKeyStoreError> {
        self.up()?;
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
        self.state
            .with(|s| s.events.push((owner.clone(), event.clone())));
        Ok(())
    }

    async fn events(&self, owner: &UserId) -> Result<Vec<ModelKeyEvent>, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.events
                .iter()
                .filter(|(o, _)| o == owner)
                .map(|(_, e)| e.clone())
                .collect()
        }))
    }

    async fn erase(&self, owner: &UserId) -> Result<u64, ModelKeyStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            let before = s.rows.len() + s.events.len();
            s.rows.retain(|(o, _), _| o != owner);
            s.events.retain(|(o, _)| o != owner);
            (before - s.rows.len() - s.events.len()) as u64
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

#[derive(Debug, Default)]
struct VaultState {
    /// (owner, provider) -> version -> key. Only the gateway side reads it.
    versions: BTreeMap<(UserId, ProviderId), BTreeMap<u64, String>>,
    counters: BTreeMap<(UserId, ProviderId), u64>,
    /// the key values the "provider" accepts
    accepted: BTreeSet<String>,
    /// the models the "provider" lists, per provider
    models: BTreeMap<ProviderId, Vec<String>>,
    /// what the gateway serves: the version of each key that passed its check
    serving: BTreeMap<(UserId, ProviderId), u64>,
    caps: BTreeMap<(UserId, ProviderId), Option<u64>>,
    /// tokens spent today, per key
    spent: BTreeMap<(UserId, ProviderId), u64>,
    fail_check: Option<KeyCheckFailure>,
    vault_down: bool,
    gateway_down: bool,
    writes: u64,
}

/// One fake that is the vault (write only) and the gateway (the one reader). Clones share the state.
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

    /// The "provider" lists `models` for any good key.
    pub fn list_models(&self, provider: &str, models: &[&str]) {
        let provider = ProviderId::parse(provider).unwrap_or_else(|e| panic!("{e}"));
        self.state.with(|s| {
            s.models
                .insert(provider, models.iter().map(|m| (*m).to_owned()).collect());
        });
    }

    /// The next checks fail with `failure` (`None`: they pass again).
    pub fn fail_checks(&self, failure: Option<KeyCheckFailure>) {
        self.state.with(|s| s.fail_check = failure);
    }

    /// Takes the vault down (`true`) or brings it back.
    pub fn set_vault_down(&self, down: bool) {
        self.state.with(|s| s.vault_down = down);
    }

    /// Takes the gateway down (`true`) or brings it back.
    pub fn set_gateway_down(&self, down: bool) {
        self.state.with(|s| s.gateway_down = down);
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

    /// The cap the gateway holds for a key.
    pub fn cap_of(&self, owner: &UserId, provider: &str) -> Option<u64> {
        let provider = ProviderId::parse(provider).ok()?;
        self.state
            .with(|s| s.caps.get(&(owner.clone(), provider)).copied().flatten())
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
    /// key the call went out with, as the provider would see it, so a test can see whose it was.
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
        let (provider, model) = parse_own_model(model_id).ok_or(OwnCallRefusal::ModelNotFound)?;
        let provider = ProviderId::parse(provider).map_err(|_| OwnCallRefusal::ModelNotFound)?;
        self.state.with(|s| {
            let key = (person.clone(), provider);
            let version = *s.serving.get(&key).ok_or(OwnCallRefusal::ModelNotFound)?;
            let lists = s
                .models
                .get(&key.1)
                .is_some_and(|models| models.iter().any(|m| m == model));
            if !lists {
                return Err(OwnCallRefusal::ModelNotFound);
            }
            let spent = s.spent.get(&key).copied().unwrap_or(0);
            if let Some(Some(cap)) = s.caps.get(&key)
                && spent >= *cap
            {
                return Err(OwnCallRefusal::CapReached);
            }
            s.spent.insert(key.clone(), spent.saturating_add(tokens));
            s.versions
                .get(&key)
                .and_then(|versions| versions.get(&version))
                .cloned()
                .ok_or(OwnCallRefusal::ModelNotFound)
        })
    }
}

impl ModelKeyVault for MemoryModelKeys {
    async fn write(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        key: &SecretMaterial,
    ) -> Result<u64, ModelKeyVaultError> {
        let text =
            String::from_utf8(key.expose().to_vec()).map_err(|_| ModelKeyVaultError::Refused)?;
        self.state.with(|s| {
            if s.vault_down {
                return Err(ModelKeyVaultError::Unavailable);
            }
            let id = (owner.clone(), provider.clone());
            let counter = s.counters.entry(id.clone()).or_insert(0);
            *counter += 1;
            let version = *counter;
            s.versions.entry(id).or_default().insert(version, text);
            s.writes += 1;
            Ok(version)
        })
    }

    async fn destroy(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        version: u64,
    ) -> Result<(), ModelKeyVaultError> {
        self.state.with(|s| {
            if s.vault_down {
                return Err(ModelKeyVaultError::Unavailable);
            }
            if let Some(versions) = s.versions.get_mut(&(owner.clone(), provider.clone())) {
                versions.remove(&version);
            }
            Ok(())
        })
    }

    async fn delete(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<(), ModelKeyVaultError> {
        self.state.with(|s| {
            if s.vault_down {
                return Err(ModelKeyVaultError::Unavailable);
            }
            s.versions.remove(&(owner.clone(), provider.clone()));
            Ok(())
        })
    }
}

impl ModelKeyGateway for MemoryModelKeys {
    async fn check(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        version: u64,
    ) -> Result<Vec<String>, ModelKeyGatewayError> {
        self.state.with(|s| {
            if s.gateway_down {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            if let Some(failure) = s.fail_check {
                return Err(ModelKeyGatewayError::Check(failure));
            }
            let id = (owner.clone(), provider.clone());
            let key = s
                .versions
                .get(&id)
                .and_then(|versions| versions.get(&version))
                .ok_or(ModelKeyGatewayError::Check(KeyCheckFailure::Auth))?;
            if !s.accepted.contains(key) {
                return Err(ModelKeyGatewayError::Check(KeyCheckFailure::Auth));
            }
            s.serving.insert(id, version);
            Ok(s.models.get(provider).cloned().unwrap_or_default())
        })
    }

    async fn forget(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<(), ModelKeyGatewayError> {
        self.state.with(|s| {
            if s.gateway_down {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            let id = (owner.clone(), provider.clone());
            s.serving.remove(&id);
            s.caps.remove(&id);
            s.spent.remove(&id);
            Ok(())
        })
    }

    async fn set_cap(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> Result<(), ModelKeyGatewayError> {
        self.state.with(|s| {
            if s.gateway_down {
                return Err(ModelKeyGatewayError::Unavailable);
            }
            s.caps
                .insert((owner.clone(), provider.clone()), daily_cap_tokens);
            Ok(())
        })
    }
}
