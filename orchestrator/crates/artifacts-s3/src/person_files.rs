//! [`PersonFiles`] over an S3 bucket (ADR 0128, amended; ADR 0009), with the client, the bucket
//! and the prefix of [`S3Artifacts`]: a person's file is the object
//! `[<prefix>/]files/<account segment>/<thread uuid>/<sha256>`, kept with its media type, its hash
//! and its percent-encoded file name as the artifact store keeps them.
//!
//! A read asks for the object once, refuses it (`Invalid`) before reading the body when its size
//! is over the caller's `max`, and hashes what it read: bytes that are not the key's hash are
//! `Corrupt` and are not returned. A copy is one server-side `CopyObject`. `delete_thread` and
//! `delete_account` list the one prefix, built from the account segment and the thread alone, and
//! delete what it holds.

use bytes::Bytes;
use futures::{StreamExt as _, TryStreamExt as _};
use object_store::path::Path;
use object_store::{GetOptions, ObjectStore, ObjectStoreExt as _, PutOptions, PutPayload};
use orch_core::ThreadId;
use orch_ports::{
    AccountSegment, ArtifactError, ArtifactMeta, KeptPersonFile, PERSON_FILES_PREFIX,
    PersonFileKey, PersonFiles,
};
use sha2::{Digest as _, Sha256};

use crate::{BuildError, S3Artifacts, S3Config, attributes_of, kept_at, map_error, meta_of_object};

/// The person's files, in a bucket. Cheap to clone: clones share the client.
#[derive(Debug, Clone)]
pub struct S3PersonFiles {
    artifacts: S3Artifacts,
}

impl S3PersonFiles {
    /// The person's files in the bucket, with the credentials and the prefix of `config`. Does
    /// not connect.
    ///
    /// # Errors
    /// [`BuildError`] as [`S3Artifacts::new`].
    pub fn new(config: S3Config) -> Result<Self, BuildError> {
        S3Artifacts::new(config).map(Self::of)
    }

    /// The person's files in the bucket `artifacts` already reaches: the same client, the same
    /// credentials and prefix, a `files/` folder beside its `threads/` folder.
    pub fn of(artifacts: S3Artifacts) -> Self {
        S3PersonFiles { artifacts }
    }

    fn path_of(&self, key: &PersonFileKey) -> Path {
        let account = key.account().as_str();
        let thread = key.thread().to_string();
        let hash = key.id().sha256_hex();
        self.under([account, thread.as_str(), hash.as_str()])
    }

    /// The path under the prefix and `files/`.
    fn under<'a, 'b: 'a>(&'b self, parts: impl IntoIterator<Item = &'a str>) -> Path {
        self.artifacts
            .prefix
            .iter()
            .map(String::as_str)
            .chain([PERSON_FILES_PREFIX])
            .chain(parts)
            .collect()
    }

    /// The key of a listed object, `files/<account>/<thread>/<hash>` under the prefix; any other name is not a person's file.
    fn key_at(&self, location: &Path) -> Option<PersonFileKey> {
        let parts: Vec<_> = location
            .parts()
            .skip(self.artifacts.prefix.len())
            .map(|part| part.as_ref().to_owned())
            .collect();
        PersonFileKey::parse(&parts.join("/")).ok()
    }

    /// Deletes every object under `prefix` and says how many there were.
    async fn delete_under(&self, prefix: &Path) -> Result<u64, ArtifactError> {
        let store = &self.artifacts.store;
        // Each object is one `DELETE` (the bulk call is turned off, see `S3Artifacts::new`).
        let objects = store
            .list(Some(prefix))
            .map_ok(|meta| meta.location)
            .boxed();
        store
            .delete_stream(objects)
            .try_fold(0u64, |n, _| futures::future::ready(Ok(n + 1)))
            .await
            .map_err(|e| map_error(e, "removed"))
    }
}

impl PersonFiles for S3PersonFiles {
    async fn put(
        &self,
        key: &PersonFileKey,
        bytes: Bytes,
        meta: &ArtifactMeta,
    ) -> Result<(), ArtifactError> {
        key.check(meta, &bytes)?;
        let options = PutOptions {
            attributes: attributes_of(meta, key.id().sha256_hex()),
            ..PutOptions::default()
        };
        self.artifacts
            .store
            .put_opts(&self.path_of(key), PutPayload::from_bytes(bytes), options)
            .await
            .map(|_| ())
            .map_err(|e| map_error(e, "written"))
    }

    async fn head(&self, key: &PersonFileKey) -> Result<Option<ArtifactMeta>, ArtifactError> {
        let options = GetOptions {
            head: true,
            ..GetOptions::default()
        };
        let found = match self
            .artifacts
            .store
            .get_opts(&self.path_of(key), options)
            .await
        {
            Ok(found) => found,
            Err(object_store::Error::NotFound { .. }) => return Ok(None),
            Err(e) => return Err(map_error(e, "read")),
        };
        meta_of_object(
            &found.attributes,
            found.meta.size,
            key.id().sha256(),
            &key.id().sha256_hex(),
        )
        .map(Some)
    }

    async fn get(
        &self,
        key: &PersonFileKey,
        max: u64,
    ) -> Result<Option<(ArtifactMeta, Bytes)>, ArtifactError> {
        let found = match self.artifacts.store.get(&self.path_of(key)).await {
            Ok(found) => found,
            Err(object_store::Error::NotFound { .. }) => return Ok(None),
            Err(e) => return Err(map_error(e, "read")),
        };
        // Refused on the size the server states, before the body is read.
        if found.meta.size > max {
            return Err(ArtifactError::Invalid(
                "the file is larger than the caller allowed".to_owned(),
            ));
        }
        let meta = meta_of_object(
            &found.attributes,
            found.meta.size,
            key.id().sha256(),
            &key.id().sha256_hex(),
        )?;
        let bytes = found.bytes().await.map_err(|e| map_error(e, "read"))?;
        if bytes.len() as u64 != meta.size
            || <[u8; 32]>::from(Sha256::digest(&bytes)) != *key.id().sha256()
        {
            return Err(ArtifactError::Corrupt(
                "the file does not hash to its key".into(),
            ));
        }
        Ok(Some((meta, bytes)))
    }

    async fn delete(&self, key: &PersonFileKey) -> Result<(), ArtifactError> {
        match self.artifacts.store.delete(&self.path_of(key)).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(e) => Err(map_error(e, "removed")),
        }
    }

    async fn copy(&self, from: &PersonFileKey, to_thread: ThreadId) -> Result<(), ArtifactError> {
        let to = from.in_thread(to_thread);
        if from == &to {
            // S3 refuses a copy of an object onto itself that changes nothing: say whether the
            // file is there.
            return match self.artifacts.store.head(&self.path_of(from)).await {
                Ok(_) => Ok(()),
                Err(object_store::Error::NotFound { .. }) => Err(ArtifactError::NotFound),
                Err(e) => Err(map_error(e, "read")),
            };
        }
        // One `CopyObject` on the server's side: the bytes do not come here, and the object's
        // content type and user metadata (the hash and the file name) go with it.
        match self
            .artifacts
            .store
            .copy(&self.path_of(from), &self.path_of(&to))
            .await
        {
            Ok(()) => Ok(()),
            Err(object_store::Error::NotFound { .. }) => Err(ArtifactError::NotFound),
            Err(e) => Err(map_error(e, "copied")),
        }
    }

    async fn delete_thread(
        &self,
        account: &AccountSegment,
        thread: ThreadId,
    ) -> Result<u64, ArtifactError> {
        let thread = thread.to_string();
        self.delete_under(&self.under([account.as_str(), thread.as_str()]))
            .await
    }

    async fn delete_account(&self, account: &AccountSegment) -> Result<u64, ArtifactError> {
        self.delete_under(&self.under([account.as_str()])).await
    }

    async fn account_bytes(&self, account: &AccountSegment) -> Result<u64, ArtifactError> {
        let prefix = self.under([account.as_str()]);
        // The meta of an S3 file is an attribute of its object: each listed object is one file.
        self.artifacts
            .store
            .list(Some(&prefix))
            .try_fold(0_u64, |sum, object| {
                futures::future::ready(Ok(sum.saturating_add(object.size)))
            })
            .await
            .map_err(|e| map_error(e, "measured"))
    }

    async fn list_account(
        &self,
        account: &AccountSegment,
        thread: Option<ThreadId>,
    ) -> Result<Vec<KeptPersonFile>, ArtifactError> {
        let thread = thread.map(|thread| thread.to_string());
        let prefix = self.under([account.as_str()].into_iter().chain(thread.as_deref()));
        let mut kept: Vec<_> = self
            .artifacts
            .store
            .list(Some(&prefix))
            .try_filter_map(|object| {
                let file = self.key_at(&object.location).map(|key| KeptPersonFile {
                    key,
                    size: object.size,
                    kept_at: kept_at(&object),
                });
                futures::future::ready(Ok(file))
            })
            .try_collect()
            .await
            .map_err(|e| map_error(e, "listed"))?;
        kept.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(kept)
    }

    async fn list_older(
        &self,
        before: jiff::Timestamp,
        after: Option<&PersonFileKey>,
        limit: u32,
    ) -> Result<Vec<PersonFileKey>, ArtifactError> {
        // In the bucket's order, the keys' text byte by byte, from the object after `after` (S3's `start-after`).
        let prefix = self.under([]);
        let store = &self.artifacts.store;
        let mut listing = match after {
            Some(after) => store.list_with_offset(Some(&prefix), &self.path_of(after)),
            None => store.list(Some(&prefix)),
        };
        let mut out = Vec::new();
        while out.len() < limit as usize {
            let Some(object) = listing
                .try_next()
                .await
                .map_err(|e| map_error(e, "listed"))?
            else {
                break;
            };
            if kept_at(&object).is_none_or(|kept| kept >= before) {
                continue;
            }
            out.extend(self.key_at(&object.location));
        }
        Ok(out)
    }
}
