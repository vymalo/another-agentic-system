//! One refresh at a time of one person in this process: a refresh token is used once.

use std::collections::HashMap;
use std::sync::Arc;

use orch_core::UserId;
use tokio::sync::{Mutex, OwnedMutexGuard};

/// A mutex of each person, made when it is asked for and forgotten when nobody holds or waits for it.
#[derive(Debug, Default)]
pub(crate) struct KeyedLocks {
    held: Mutex<HashMap<UserId, Arc<Mutex<()>>>>,
}

impl KeyedLocks {
    pub(crate) async fn lock(&self, owner: &UserId) -> OwnedMutexGuard<()> {
        let mutex = {
            let mut held = self.held.lock().await;
            // an entry only the map holds is nobody's
            held.retain(|_, mutex| Arc::strong_count(mutex) > 1);
            Arc::clone(held.entry(owner.clone()).or_default())
        };
        mutex.lock_owned().await
    }
}
