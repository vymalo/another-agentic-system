//! An in-memory store of API keys: the reference implementation of the conformance suite
//! (`api_keys_conformance!`). It keeps digests only, as the port does.

use std::collections::HashMap;
use std::sync::Arc;

use orch_cell::Cell;
use orch_core::UserId;

use crate::{ApiKey, ApiKeyError, ApiKeyId, ApiKeys, KeyDigest, NewApiKey};

#[derive(Debug, Default)]
struct State {
    keys: HashMap<UserId, Vec<(ApiKey, KeyDigest)>>,
    down: bool,
}

/// The in-memory [`ApiKeys`]. Cheap to clone: clones share the keys.
#[derive(Debug, Clone, Default)]
pub struct MemoryApiKeys {
    state: Arc<Cell<State>>,
}

impl MemoryApiKeys {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every call fail as a store that cannot be reached would until it is set up again.
    pub fn set_down(&self, down: bool) {
        self.state.with(|state| state.down = down);
    }

    fn up(&self) -> Result<&Cell<State>, ApiKeyError> {
        if self.state.with(|state| state.down) {
            return Err(ApiKeyError::unavailable(
                "the in-memory store was taken down",
            ));
        }
        Ok(self.state.as_ref())
    }

    /// Whether any kept digest equals `digest`: for a test that the key itself is not kept.
    pub fn holds_digest(&self, digest: &KeyDigest) -> bool {
        self.state
            .with(|state| state.keys.values().flatten().any(|(_, d)| d == digest))
    }
}

impl ApiKeys for MemoryApiKeys {
    async fn insert(
        &self,
        owner: &UserId,
        key: &NewApiKey,
        max_active: usize,
    ) -> Result<ApiKey, ApiKeyError> {
        self.up()?.with(|state| {
            let kept = state.keys.entry(owner.clone()).or_default();
            kept.retain(|(k, _)| k.expires_at > key.created_at);
            if kept.len() >= max_active {
                return Err(ApiKeyError::TooMany { limit: max_active });
            }
            let made = ApiKey {
                id: key.id,
                name: key.name.clone(),
                scopes: key.scopes.clone(),
                last4: key.last4.clone(),
                created_at: key.created_at,
                expires_at: key.expires_at,
            };
            kept.push((made.clone(), key.digest.clone()));
            Ok(made)
        })
    }

    async fn list(&self, owner: &UserId) -> Result<Vec<ApiKey>, ApiKeyError> {
        Ok(self.up()?.with(|state| {
            let mut keys: Vec<ApiKey> = state
                .keys
                .get(owner)
                .map(|kept| kept.iter().map(|(k, _)| k.clone()).collect())
                .unwrap_or_default();
            keys.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
            keys
        }))
    }

    async fn revoke(&self, owner: &UserId, id: ApiKeyId) -> Result<bool, ApiKeyError> {
        Ok(self.up()?.with(|state| {
            let Some(kept) = state.keys.get_mut(owner) else {
                return false;
            };
            let before = kept.len();
            kept.retain(|(k, _)| k.id != id);
            kept.len() != before
        }))
    }

    async fn erase_owner(&self, owner: &UserId) -> Result<u64, ApiKeyError> {
        Ok(self
            .up()?
            .with(|state| state.keys.remove(owner).map_or(0, |kept| kept.len() as u64)))
    }
}
