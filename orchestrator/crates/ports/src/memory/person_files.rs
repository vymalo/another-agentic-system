//! An in-memory [`PersonFiles`]: the reference implementation of the conformance suite, and what a
//! test of the application puts in the bundle when it needs a person's files to be kept.

use std::collections::BTreeMap;
use std::sync::Arc;

use bytes::Bytes;
use orch_cell::Cell;
use orch_core::ThreadId;

use crate::{AccountSegment, ArtifactError, ArtifactMeta, PersonFileKey, PersonFiles};

#[derive(Debug, Clone)]
struct Stored {
    meta: ArtifactMeta,
    bytes: Bytes,
}

/// The in-memory [`PersonFiles`]. Cheap to clone: clones share the files, so a test keeps one to
/// look into while the application holds another.
#[derive(Debug, Clone, Default)]
pub struct MemoryPersonFiles {
    objects: Arc<Cell<BTreeMap<PersonFileKey, Stored>>>,
}

impl MemoryPersonFiles {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// How many files are kept.
    pub fn len(&self) -> usize {
        self.objects.with(|state| state.len())
    }

    /// Whether no file is kept.
    pub fn is_empty(&self) -> bool {
        self.objects.with(|state| state.is_empty())
    }

    /// Whether a file is kept under `key`.
    pub fn contains(&self, key: &PersonFileKey) -> bool {
        self.objects.with(|state| state.contains_key(key))
    }
}

impl PersonFiles for MemoryPersonFiles {
    async fn put(
        &self,
        key: &PersonFileKey,
        bytes: Bytes,
        meta: &ArtifactMeta,
    ) -> Result<(), ArtifactError> {
        key.check(meta, &bytes)?;
        self.objects.with(|state| {
            state.entry(key.clone()).or_insert_with(|| Stored {
                meta: meta.clone(),
                bytes,
            });
        });
        Ok(())
    }

    async fn head(&self, key: &PersonFileKey) -> Result<Option<ArtifactMeta>, ArtifactError> {
        Ok(self
            .objects
            .with(|state| state.get(key).map(|stored| stored.meta.clone())))
    }

    async fn get(
        &self,
        key: &PersonFileKey,
        max: u64,
    ) -> Result<Option<(ArtifactMeta, Bytes)>, ArtifactError> {
        let Some(stored) = self.objects.with(|state| state.get(key).cloned()) else {
            return Ok(None);
        };
        if stored.meta.size > max {
            return Err(ArtifactError::Invalid(
                "the file is larger than the caller allowed".to_owned(),
            ));
        }
        Ok(Some((stored.meta, stored.bytes)))
    }

    async fn delete(&self, key: &PersonFileKey) -> Result<(), ArtifactError> {
        self.objects.with(|state| state.remove(key));
        Ok(())
    }

    async fn copy(&self, from: &PersonFileKey, to_thread: ThreadId) -> Result<(), ArtifactError> {
        let to = from.in_thread(to_thread);
        self.objects.with(|state| {
            let stored = state.get(from).cloned().ok_or(ArtifactError::NotFound)?;
            state.entry(to).or_insert(stored);
            Ok(())
        })
    }

    async fn delete_thread(
        &self,
        account: &AccountSegment,
        thread: ThreadId,
    ) -> Result<u64, ArtifactError> {
        Ok(self.remove_where(|key| key.account() == account && key.thread() == thread))
    }

    async fn delete_account(&self, account: &AccountSegment) -> Result<u64, ArtifactError> {
        Ok(self.remove_where(|key| key.account() == account))
    }

    async fn account_bytes(&self, account: &AccountSegment) -> Result<u64, ArtifactError> {
        Ok(self.objects.with(|state| {
            state
                .iter()
                .filter(|(key, _)| key.account() == account)
                .fold(0_u64, |sum, (_, stored)| {
                    sum.saturating_add(stored.meta.size)
                })
        }))
    }
}

impl MemoryPersonFiles {
    fn remove_where(&self, matches: impl Fn(&PersonFileKey) -> bool) -> u64 {
        self.objects.with(|state| {
            let before = state.len();
            state.retain(|key, _| !matches(key));
            (before - state.len()) as u64
        })
    }
}
