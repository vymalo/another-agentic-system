//! [`PersonFiles`] over a directory (ADR 0128, amended; ADR 0009): the store for development and
//! for a single node, beside [`FsArtifacts`] and in the same root.
//!
//! ```text
//! <root>/files/<account segment>/<thread uuid>/<sha256>             the bytes, mode 0600
//! <root>/files/<account segment>/<thread uuid>/<sha256>.meta.json   the meta, mode 0600
//! ```
//!
//! The writes are atomic as [`FsArtifacts`]'s are (a temporary file, fsync, rename; the meta first
//! and the bytes last). Every path is built from an [`AccountSegment`] (64 hex digits), a thread
//! UUID and 64 hex digits, never from text of a person, so no path leaves the root. A read hashes
//! what it read: bytes that are not the key's hash are `Corrupt` and are not returned.
//! `delete_thread` and `delete_account` remove one directory each, built from those parts alone.

use std::path::PathBuf;

use bytes::Bytes;
use orch_core::ThreadId;
use orch_ports::{
    AccountSegment, ArtifactError, ArtifactMeta, KeptPersonFile, PERSON_FILES_PREFIX,
    PersonFileKey, PersonFiles,
};
use sha2::{Digest as _, Sha256};

use crate::{
    FsArtifacts, META_SUFFIX, Sidecar, create_dirs, io_error, is_hash_name, kept_before,
    link_or_copy, not_found, sync_dir, write_atomic,
};

/// The person's files, in a directory. Cheap to clone.
#[derive(Debug, Clone)]
pub struct FsPersonFiles {
    root: PathBuf,
}

impl FsPersonFiles {
    /// The person's files in the root `artifacts` already uses: the same directory, the same
    /// checks at startup, a `files` folder beside its `threads` folder.
    pub fn of(artifacts: &FsArtifacts) -> Self {
        FsPersonFiles {
            root: artifacts.root().to_path_buf(),
        }
    }

    fn account_dir(&self, account: &AccountSegment) -> PathBuf {
        self.root.join(PERSON_FILES_PREFIX).join(account.as_str())
    }

    fn dir_of(&self, key: &PersonFileKey) -> PathBuf {
        self.account_dir(key.account())
            .join(key.thread().to_string())
    }

    /// The file that holds the bytes, and the file that holds the meta.
    fn paths_of(&self, key: &PersonFileKey) -> (PathBuf, PathBuf) {
        let dir = self.dir_of(key);
        let name = key.id().sha256_hex();
        (dir.join(&name), dir.join(format!("{name}{META_SUFFIX}")))
    }

    /// The hash-named files of `dir`, counted; a directory that is not there holds none.
    async fn count_files(dir: &std::path::Path) -> Result<u64, ArtifactError> {
        let fail = |source| io_error("the files could not be counted", source);
        let mut entries = match tokio::fs::read_dir(dir).await {
            Ok(entries) => entries,
            Err(e) if not_found(&e) => return Ok(0),
            Err(e) => return Err(fail(e)),
        };
        let mut files = 0;
        while let Some(entry) = entries.next_entry().await.map_err(fail)? {
            if is_hash_name(&entry.file_name().to_string_lossy()) {
                files += 1;
            }
        }
        Ok(files)
    }

    /// The bytes of the hash-named files of `dir`; a directory that is not there holds none.
    async fn sum_files(dir: &std::path::Path) -> Result<u64, ArtifactError> {
        let fail = |source| io_error("the files could not be measured", source);
        let mut entries = match tokio::fs::read_dir(dir).await {
            Ok(entries) => entries,
            Err(e) if not_found(&e) => return Ok(0),
            Err(e) => return Err(fail(e)),
        };
        let mut bytes = 0_u64;
        while let Some(entry) = entries.next_entry().await.map_err(fail)? {
            if is_hash_name(&entry.file_name().to_string_lossy()) {
                match entry.metadata().await {
                    Ok(meta) => bytes = bytes.saturating_add(meta.len()),
                    // removed between the listing and the read: it is no longer kept
                    Err(e) if not_found(&e) => {}
                    Err(e) => return Err(fail(e)),
                }
            }
        }
        Ok(bytes)
    }

    /// The names in `dir`; a directory that is not there holds none.
    async fn names_in(dir: &std::path::Path) -> Result<Vec<String>, ArtifactError> {
        let fail = |source| io_error("the files could not be listed", source);
        let mut entries = match tokio::fs::read_dir(dir).await {
            Ok(entries) => entries,
            Err(e) if not_found(&e) => return Ok(Vec::new()),
            Err(e) => return Err(fail(e)),
        };
        let mut names = Vec::new();
        while let Some(entry) = entries.next_entry().await.map_err(fail)? {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
        names.sort();
        Ok(names)
    }

    /// Removes `dir` and everything under it, and makes that durable. Absent is removed.
    async fn remove_dir(dir: &std::path::Path) -> Result<(), ArtifactError> {
        let fail = |source| io_error("the files could not be removed", source);
        match tokio::fs::remove_dir_all(dir).await {
            Ok(()) => {}
            Err(e) if not_found(&e) => return Ok(()),
            Err(e) => return Err(fail(e)),
        }
        if let Some(parent) = dir.parent() {
            match sync_dir(parent).await {
                Ok(()) => {}
                Err(e) if not_found(&e) => {}
                Err(e) => return Err(fail(e)),
            }
        }
        Ok(())
    }

    /// The meta of `key` from its sidecar text, whose hash and size are checked against the key
    /// and the bytes' own file.
    fn read_meta(text: &[u8], key: &PersonFileKey) -> Result<ArtifactMeta, ArtifactError> {
        Sidecar::from_slice(text)?.into_meta(&orch_ports::ArtifactKey::new(
            key.thread(),
            *key.id().sha256(),
        ))
    }
}

impl PersonFiles for FsPersonFiles {
    async fn put(
        &self,
        key: &PersonFileKey,
        bytes: Bytes,
        meta: &ArtifactMeta,
    ) -> Result<(), ArtifactError> {
        key.check(meta, &bytes)?;
        let (blob, _) = self.paths_of(key);
        let dir = self.dir_of(key);
        let fail = |source| io_error("the file could not be written", source);
        let hash = key.id().sha256_hex();
        let artifact_key = orch_ports::ArtifactKey::new(key.thread(), *key.id().sha256());

        let wanted = serde_json::to_vec(&Sidecar::of(meta, &artifact_key))
            .map_err(|e| ArtifactError::Invalid(format!("the meta cannot be written: {e}")))?;
        create_dirs(&dir).await.map_err(fail)?;

        // The bytes are there already (the key is their hash): only the meta may differ.
        let kept = tokio::fs::metadata(&blob)
            .await
            .is_ok_and(|m| m.is_file() && m.len() == meta.size);
        // The meta is written each time: its time is the age of the file, which a put starts again.
        write_atomic(&dir, &format!("{hash}{META_SUFFIX}"), &wanted)
            .await
            .map_err(fail)?;
        if !kept {
            write_atomic(&dir, &hash, &bytes).await.map_err(fail)?;
        }
        sync_dir(&dir).await.map_err(fail)
    }

    async fn head(&self, key: &PersonFileKey) -> Result<Option<ArtifactMeta>, ArtifactError> {
        let (blob, sidecar) = self.paths_of(key);
        let fail = |source| io_error("the file could not be read", source);
        let size = match tokio::fs::metadata(&blob).await {
            Ok(found) => found.len(),
            Err(e) if not_found(&e) => return Ok(None),
            Err(e) => return Err(fail(e)),
        };
        let text = match tokio::fs::read(&sidecar).await {
            Ok(text) => text,
            // bytes with no meta are what a delete in progress leaves
            Err(e) if not_found(&e) => return Ok(None),
            Err(e) => return Err(fail(e)),
        };
        let meta = Self::read_meta(&text, key)?;
        if size != meta.size {
            return Err(ArtifactError::Corrupt(
                "the file is not the size its meta says".into(),
            ));
        }
        Ok(Some(meta))
    }

    async fn get(
        &self,
        key: &PersonFileKey,
        max: u64,
    ) -> Result<Option<(ArtifactMeta, Bytes)>, ArtifactError> {
        let Some(meta) = self.head(key).await? else {
            return Ok(None);
        };
        if meta.size > max {
            return Err(ArtifactError::Invalid(
                "the file is larger than the caller allowed".to_owned(),
            ));
        }
        let (blob, _) = self.paths_of(key);
        let bytes = match tokio::fs::read(&blob).await {
            Ok(bytes) => bytes,
            Err(e) if not_found(&e) => return Ok(None),
            Err(e) => return Err(io_error("the file could not be read", e)),
        };
        if bytes.len() as u64 != meta.size
            || <[u8; 32]>::from(Sha256::digest(&bytes)) != *key.id().sha256()
        {
            return Err(ArtifactError::Corrupt(
                "the file does not hash to its key".into(),
            ));
        }
        Ok(Some((meta, Bytes::from(bytes))))
    }

    async fn delete(&self, key: &PersonFileKey) -> Result<(), ArtifactError> {
        let (blob, sidecar) = self.paths_of(key);
        // The bytes first: a file is found only when both are there.
        for path in [blob, sidecar] {
            match tokio::fs::remove_file(&path).await {
                Ok(()) => {}
                Err(e) if not_found(&e) => {}
                Err(e) => return Err(io_error("the file could not be removed", e)),
            }
        }
        Ok(())
    }

    async fn copy(&self, from: &PersonFileKey, to_thread: ThreadId) -> Result<(), ArtifactError> {
        let to = from.in_thread(to_thread);
        let (src_blob, src_sidecar) = self.paths_of(from);
        let (dst_blob, dst_sidecar) = self.paths_of(&to);
        let dir = self.dir_of(&to);
        let fail = |source| io_error("the file could not be copied", source);

        // The source is two regular files of our own root: a link placed in their stead is not
        // followed.
        for path in [&src_blob, &src_sidecar] {
            match tokio::fs::symlink_metadata(path).await {
                Ok(found) if found.file_type().is_file() => {}
                Ok(_) => return Err(ArtifactError::Corrupt("not a regular file".into())),
                Err(e) if not_found(&e) => return Err(ArtifactError::NotFound),
                Err(e) => return Err(fail(e)),
            }
        }
        let text = match tokio::fs::read(&src_sidecar).await {
            Ok(text) => text,
            Err(e) if not_found(&e) => return Err(ArtifactError::NotFound),
            Err(e) => return Err(fail(e)),
        };
        let meta = Self::read_meta(&text, from)?;
        let size = tokio::fs::symlink_metadata(&src_blob)
            .await
            .map_err(fail)?
            .len();
        if size != meta.size {
            return Err(ArtifactError::Corrupt(
                "the file is not the size its meta says".into(),
            ));
        }
        if from == &to {
            return Ok(());
        }

        create_dirs(&dir).await.map_err(fail)?;
        let kept = tokio::fs::metadata(&dst_blob)
            .await
            .is_ok_and(|m| m.is_file() && m.len() == meta.size);
        if kept
            && tokio::fs::read(&dst_sidecar)
                .await
                .is_ok_and(|found| found == text)
        {
            return Ok(());
        }
        // The meta, then the bytes, as a put writes them: a file is found only when both are whole.
        let hash = to.id().sha256_hex();
        write_atomic(&dir, &format!("{hash}{META_SUFFIX}"), &text)
            .await
            .map_err(fail)?;
        if !kept {
            link_or_copy(&src_blob, &dir, &hash, to.id().sha256()).await?;
        }
        sync_dir(&dir).await.map_err(fail)
    }

    async fn delete_thread(
        &self,
        account: &AccountSegment,
        thread: ThreadId,
    ) -> Result<u64, ArtifactError> {
        let dir = self.account_dir(account).join(thread.to_string());
        let files = Self::count_files(&dir).await?;
        Self::remove_dir(&dir).await?;
        Ok(files)
    }

    async fn delete_account(&self, account: &AccountSegment) -> Result<u64, ArtifactError> {
        let dir = self.account_dir(account);
        let fail = |source| io_error("the files could not be counted", source);
        let mut threads = match tokio::fs::read_dir(&dir).await {
            Ok(entries) => entries,
            Err(e) if not_found(&e) => return Ok(0),
            Err(e) => return Err(fail(e)),
        };
        let mut files = 0;
        while let Some(entry) = threads.next_entry().await.map_err(fail)? {
            files += Self::count_files(&entry.path()).await?;
        }
        Self::remove_dir(&dir).await?;
        Ok(files)
    }

    async fn account_bytes(&self, account: &AccountSegment) -> Result<u64, ArtifactError> {
        let dir = self.account_dir(account);
        let fail = |source| io_error("the files could not be measured", source);
        let mut threads = match tokio::fs::read_dir(&dir).await {
            Ok(entries) => entries,
            Err(e) if not_found(&e) => return Ok(0),
            Err(e) => return Err(fail(e)),
        };
        let mut bytes = 0_u64;
        while let Some(entry) = threads.next_entry().await.map_err(fail)? {
            bytes = bytes.saturating_add(Self::sum_files(&entry.path()).await?);
        }
        Ok(bytes)
    }

    async fn list_account(
        &self,
        account: &AccountSegment,
        thread: Option<ThreadId>,
    ) -> Result<Vec<KeptPersonFile>, ArtifactError> {
        let fail = |source| io_error("the files could not be listed", source);
        let dir = self.account_dir(account);
        let threads = match thread {
            Some(thread) => vec![thread.to_string()],
            None => Self::names_in(&dir).await?,
        };
        let mut out = Vec::new();
        for thread in threads {
            let files = dir.join(&thread);
            if !files.is_dir() {
                continue;
            }
            for hash in Self::names_in(&files).await? {
                let name = format!("{PERSON_FILES_PREFIX}/{account}/{thread}/{hash}");
                let Ok(key) = PersonFileKey::parse(&name) else {
                    continue;
                };
                let (blob, sidecar) = self.paths_of(&key);
                let size = match tokio::fs::metadata(&blob).await {
                    Ok(found) => found.len(),
                    Err(e) if not_found(&e) => continue,
                    Err(e) => return Err(fail(e)),
                };
                // The meta's time is the age of the file; bytes with no meta are what a delete in progress leaves.
                let kept_at = match tokio::fs::metadata(&sidecar).await {
                    Ok(found) => found
                        .modified()
                        .ok()
                        .and_then(|at| jiff::Timestamp::try_from(at).ok()),
                    Err(e) if not_found(&e) => continue,
                    Err(e) => return Err(fail(e)),
                };
                out.push(KeptPersonFile { key, size, kept_at });
            }
        }
        Ok(out)
    }

    async fn list_older(
        &self,
        before: jiff::Timestamp,
        after: Option<&PersonFileKey>,
        limit: u32,
    ) -> Result<Vec<PersonFileKey>, ArtifactError> {
        let mut out = Vec::new();
        let root = self.root.join(PERSON_FILES_PREFIX);
        for account in Self::names_in(&root).await? {
            let threads = root.join(&account);
            if !threads.is_dir() {
                continue;
            }
            for thread in Self::names_in(&threads).await? {
                let files = threads.join(&thread);
                if !files.is_dir() {
                    continue;
                }
                for hash in Self::names_in(&files).await? {
                    if out.len() >= limit as usize {
                        return Ok(out);
                    }
                    let name = format!("{PERSON_FILES_PREFIX}/{account}/{thread}/{hash}");
                    let Ok(key) = PersonFileKey::parse(&name) else {
                        continue;
                    };
                    if after.is_some_and(|after| key <= *after) {
                        continue;
                    }
                    // A time that cannot be read is not an age.
                    let (_, sidecar) = self.paths_of(&key);
                    if kept_before(&sidecar, before).await.unwrap_or(false) {
                        out.push(key);
                    }
                }
            }
        }
        Ok(out)
    }
}
