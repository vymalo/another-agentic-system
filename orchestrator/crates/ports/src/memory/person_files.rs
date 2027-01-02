//! An in-memory [`PersonFiles`]: the reference implementation of the conformance suite, and what a
//! test of the application puts in the bundle when it needs a person's files to be kept.

use std::collections::BTreeMap;
use std::sync::Arc;

use bytes::Bytes;
use jiff::Timestamp;
use orch_cell::Cell;
use orch_core::ThreadId;

use crate::{
    AccountSegment, ArtifactError, ArtifactMeta, KeptPersonFile, PersonFileKey, PersonFiles,
};

#[derive(Debug, Clone)]
struct Stored {
    meta: ArtifactMeta,
    bytes: Bytes,
    /// When it was last put or copied.
    kept_at: Timestamp,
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

    /// [`put`](PersonFiles::put) with the time the file is kept at, for a test of an age.
    ///
    /// # Errors
    /// [`ArtifactError::Invalid`] as a put.
    pub fn put_at(
        &self,
        key: &PersonFileKey,
        bytes: Bytes,
        meta: &ArtifactMeta,
        at: Timestamp,
    ) -> Result<(), ArtifactError> {
        key.check(meta, &bytes)?;
        let stored = Stored {
            meta: meta.clone(),
            bytes,
            kept_at: at,
        };
        self.objects.with(|state| state.insert(key.clone(), stored));
        Ok(())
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
        self.put_at(key, bytes, meta, Timestamp::now())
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
            let mut stored = state.get(from).cloned().ok_or(ArtifactError::NotFound)?;
            stored.kept_at = Timestamp::now();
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

    async fn list_account(
        &self,
        account: &AccountSegment,
        thread: Option<ThreadId>,
    ) -> Result<Vec<KeptPersonFile>, ArtifactError> {
        Ok(self.objects.with(|state| {
            state
                .iter()
                .filter(|(key, _)| {
                    key.account() == account && thread.is_none_or(|thread| key.thread() == thread)
                })
                .map(|(key, stored)| KeptPersonFile {
                    key: key.clone(),
                    size: stored.meta.size,
                    kept_at: Some(stored.kept_at),
                })
                .collect()
        }))
    }

    async fn list_older(
        &self,
        before: Timestamp,
        after: Option<&PersonFileKey>,
        limit: u32,
    ) -> Result<Vec<PersonFileKey>, ArtifactError> {
        Ok(self.objects.with(|state| {
            state
                .iter()
                .filter(|(key, stored)| {
                    stored.kept_at < before && after.is_none_or(|after| *key > after)
                })
                .take(limit as usize)
                .map(|(key, _)| key.clone())
                .collect()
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
