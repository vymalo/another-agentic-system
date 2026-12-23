use orch_cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use orch_core::{CloudAgentForm, CloudAgentId, Timestamp, UserId};
use tokio::sync::{Mutex, OwnedMutexGuard};

use crate::{CloudAgentStore, CloudAgentStoreError, StoredCloudAgent};

#[derive(Debug, Default)]
struct State {
    rows: BTreeMap<(UserId, CloudAgentId), (CloudAgentForm, Timestamp)>,
    locks: HashMap<UserId, Arc<Mutex<()>>>,
    unavailable: bool,
}

/// An in-memory [`CloudAgentStore`]: the rows in a map, the lock a mutex per owner of this process.
/// Clones share the state.
#[derive(Debug, Clone, Default)]
pub struct MemoryCloudAgentStore {
    state: Arc<Cell<State>>,
}

impl MemoryCloudAgentStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the store down (`true`) or brings it back.
    pub fn set_unavailable(&self, unavailable: bool) {
        self.state.with(|s| s.unavailable = unavailable);
    }

    /// How many rows the store holds, of everybody.
    pub fn rows(&self) -> usize {
        self.state.with(|s| s.rows.len())
    }

    fn up(&self) -> Result<(), CloudAgentStoreError> {
        if self.state.with(|s| s.unavailable) {
            Err(CloudAgentStoreError::unavailable("the store is down"))
        } else {
            Ok(())
        }
    }
}

impl CloudAgentStore for MemoryCloudAgentStore {
    type Lock = OwnedMutexGuard<()>;

    async fn lock(
        &self,
        owner: &UserId,
        wait: Duration,
    ) -> Result<Self::Lock, CloudAgentStoreError> {
        self.up()?;
        let mutex = self
            .state
            .with(|s| Arc::clone(s.locks.entry(owner.clone()).or_default()));
        tokio::time::timeout(wait, mutex.lock_owned())
            .await
            .map_err(|_| CloudAgentStoreError::Busy)
    }

    async fn insert(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
        at: Timestamp,
    ) -> Result<(), CloudAgentStoreError> {
        self.up()?;
        self.state.with(|s| {
            let key = (owner.clone(), id.clone());
            if s.rows.contains_key(&key) {
                return Err(CloudAgentStoreError::Exists);
            }
            s.rows.insert(key, (form.clone(), at));
            Ok(())
        })
    }

    async fn update(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
    ) -> Result<bool, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.rows
                .get_mut(&(owner.clone(), id.clone()))
                .map(|(kept, _)| *kept = form.clone())
                .is_some()
        }))
    }

    async fn list(&self, owner: &UserId) -> Result<Vec<StoredCloudAgent>, CloudAgentStoreError> {
        self.up()?;
        let mut rows: Vec<StoredCloudAgent> = self.state.with(|s| {
            s.rows
                .iter()
                .filter(|((o, _), _)| o == owner)
                .map(|((_, id), (form, at))| StoredCloudAgent {
                    id: id.clone(),
                    form: form.clone(),
                    created_at: *at,
                })
                .collect()
        });
        rows.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
        Ok(rows)
    }

    async fn find(
        &self,
        id: &CloudAgentId,
    ) -> Result<Option<(UserId, CloudAgentForm)>, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.rows
                .iter()
                .find(|((_, row_id), _)| row_id == id)
                .map(|((owner, _), (form, _))| (owner.clone(), form.clone()))
        }))
    }

    async fn people(&self) -> Result<Vec<UserId>, CloudAgentStoreError> {
        self.up()?;
        let mut people: Vec<UserId> = self
            .state
            .with(|s| s.rows.keys().map(|(owner, _)| owner.clone()).collect());
        people.dedup();
        Ok(people)
    }

    async fn delete(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
    ) -> Result<bool, CloudAgentStoreError> {
        self.up()?;
        Ok(self
            .state
            .with(|s| s.rows.remove(&(owner.clone(), id.clone())).is_some()))
    }
}
