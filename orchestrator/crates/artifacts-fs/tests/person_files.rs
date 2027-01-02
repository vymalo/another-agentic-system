//! The `PersonFiles` testkit against a directory, and what only a directory has: the layout,
//! modes, files that survive a reopen, damage that is reported and not served, and a root shared
//! with the artifact store.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use bytes::Bytes;
use orch_artifacts_fs::{FsArtifacts, FsPersonFiles};
use orch_core::{Classify as _, ErrorClass, ThreadId};
use orch_ports::{
    AccountSegment, ArtifactKey, ArtifactMeta, ArtifactStore, FileId, PersonFileKey, PersonFiles,
};
use tempfile::TempDir;

/// A store over a directory of its own, removed with the store.
struct Held {
    store: FsPersonFiles,
    _dir: TempDir,
}

impl PersonFiles for Held {
    async fn put(
        &self,
        key: &PersonFileKey,
        bytes: Bytes,
        meta: &ArtifactMeta,
    ) -> Result<(), orch_ports::ArtifactError> {
        self.store.put(key, bytes, meta).await
    }

    async fn head(
        &self,
        key: &PersonFileKey,
    ) -> Result<Option<ArtifactMeta>, orch_ports::ArtifactError> {
        self.store.head(key).await
    }

    async fn get(
        &self,
        key: &PersonFileKey,
        max: u64,
    ) -> Result<Option<(ArtifactMeta, Bytes)>, orch_ports::ArtifactError> {
        self.store.get(key, max).await
    }

    async fn delete(&self, key: &PersonFileKey) -> Result<(), orch_ports::ArtifactError> {
        self.store.delete(key).await
    }

    async fn copy(
        &self,
        from: &PersonFileKey,
        to_thread: ThreadId,
    ) -> Result<(), orch_ports::ArtifactError> {
        self.store.copy(from, to_thread).await
    }

    async fn delete_thread(
        &self,
        account: &AccountSegment,
        thread: ThreadId,
    ) -> Result<u64, orch_ports::ArtifactError> {
        self.store.delete_thread(account, thread).await
    }

    async fn delete_account(
        &self,
        account: &AccountSegment,
    ) -> Result<u64, orch_ports::ArtifactError> {
        self.store.delete_account(account).await
    }

    async fn account_bytes(
        &self,
        account: &AccountSegment,
    ) -> Result<u64, orch_ports::ArtifactError> {
        self.store.account_bytes(account).await
    }

    async fn list_account(
        &self,
        account: &AccountSegment,
        thread: Option<ThreadId>,
    ) -> Result<Vec<orch_ports::KeptPersonFile>, orch_ports::ArtifactError> {
        self.store.list_account(account, thread).await
    }

    async fn list_older(
        &self,
        before: jiff::Timestamp,
        after: Option<&PersonFileKey>,
        limit: u32,
    ) -> Result<Vec<PersonFileKey>, orch_ports::ArtifactError> {
        self.store.list_older(before, after, limit).await
    }
}

async fn make() -> Option<Held> {
    let dir = TempDir::new().unwrap();
    let artifacts = FsArtifacts::open(dir.path()).await.unwrap();
    Some(Held {
        store: FsPersonFiles::of(&artifacts),
        _dir: dir,
    })
}

orch_ports::person_files_conformance!(make);

fn thread(n: u128) -> ThreadId {
    ThreadId(uuid::Uuid::from_u128(n))
}

fn sample(account: &AccountSegment, n: u128, bytes: &[u8]) -> (PersonFileKey, ArtifactMeta) {
    let meta = ArtifactMeta::of("text/plain", Some("a.txt".to_owned()), bytes);
    let key = PersonFileKey::new(account.clone(), FileId::new(thread(n), meta.sha256));
    (key, meta)
}

#[tokio::test]
async fn the_layout_is_files_account_thread_hash_and_the_files_are_private() {
    let dir = TempDir::new().unwrap();
    let store = FsPersonFiles::of(&FsArtifacts::open(dir.path()).await.unwrap());
    let account = AccountSegment::of("alice");
    let (key, meta) = sample(&account, 1, b"hello");
    store
        .put(&key, Bytes::from_static(b"hello"), &meta)
        .await
        .unwrap();
    let blob = dir.path().join(key.to_string());
    assert_eq!(std::fs::read(&blob).unwrap(), b"hello");
    assert!(std::fs::metadata(format!("{}.meta.json", blob.display())).is_ok());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&blob), 0o600);
        assert_eq!(mode(blob.parent().unwrap()), 0o700);
    }
    // no temporary file is left behind
    let names: Vec<_> = std::fs::read_dir(blob.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
}

#[tokio::test]
async fn files_survive_a_reopen() {
    let dir = TempDir::new().unwrap();
    let account = AccountSegment::of("alice");
    let (key, meta) = sample(&account, 2, b"kept");
    let first = FsPersonFiles::of(&FsArtifacts::open(dir.path()).await.unwrap());
    first
        .put(&key, Bytes::from_static(b"kept"), &meta)
        .await
        .unwrap();
    drop(first);
    let again = FsPersonFiles::of(&FsArtifacts::open(dir.path()).await.unwrap());
    let (got, bytes) = again.get(&key, 100).await.unwrap().unwrap();
    assert_eq!(got, meta);
    assert_eq!(&bytes[..], b"kept");
}

#[tokio::test]
async fn bytes_that_no_longer_hash_to_the_key_are_corrupt_and_not_returned() {
    let dir = TempDir::new().unwrap();
    let store = FsPersonFiles::of(&FsArtifacts::open(dir.path()).await.unwrap());
    let account = AccountSegment::of("alice");
    let (key, meta) = sample(&account, 3, b"hello");
    store
        .put(&key, Bytes::from_static(b"hello"), &meta)
        .await
        .unwrap();
    // same size, other content
    std::fs::write(dir.path().join(key.to_string()), b"jello").unwrap();
    let err = store.get(&key, 100).await.unwrap_err();
    assert_eq!(err.class(), ErrorClass::Corrupt, "{err}");
    // another size
    std::fs::write(dir.path().join(key.to_string()), b"hello world").unwrap();
    let err = store.get(&key, 100).await.unwrap_err();
    assert_eq!(err.class(), ErrorClass::Corrupt, "{err}");
}

#[tokio::test]
async fn a_meta_that_cannot_be_read_or_names_another_hash_is_corrupt() {
    let dir = TempDir::new().unwrap();
    let store = FsPersonFiles::of(&FsArtifacts::open(dir.path()).await.unwrap());
    let account = AccountSegment::of("alice");
    let (key, meta) = sample(&account, 4, b"hello");
    store
        .put(&key, Bytes::from_static(b"hello"), &meta)
        .await
        .unwrap();
    let sidecar = dir.path().join(format!("{key}.meta.json"));
    std::fs::write(&sidecar, b"not json").unwrap();
    assert_eq!(
        store.head(&key).await.unwrap_err().class(),
        ErrorClass::Corrupt
    );
    let other = format!(
        r#"{{"mediaType":"text/plain","size":5,"sha256":"{}","filename":null}}"#,
        "0".repeat(64)
    );
    std::fs::write(&sidecar, other).unwrap();
    assert_eq!(
        store.get(&key, 10).await.unwrap_err().class(),
        ErrorClass::Corrupt
    );
}

#[tokio::test]
async fn an_account_whose_id_is_dots_stays_under_the_root() {
    let dir = TempDir::new().unwrap();
    let store = FsPersonFiles::of(&FsArtifacts::open(dir.path()).await.unwrap());
    for id in ["..", ".", "../..", "a/b", ""] {
        let account = AccountSegment::of(id);
        let (key, meta) = sample(&account, 5, b"x");
        store
            .put(&key, Bytes::from_static(b"x"), &meta)
            .await
            .unwrap();
        let path = dir.path().join(key.to_string());
        assert!(path.starts_with(dir.path().join("files")));
        assert!(path.is_file());
    }
}

#[tokio::test]
async fn the_artifact_store_and_the_person_files_share_a_root_and_not_a_file() {
    let dir = TempDir::new().unwrap();
    let artifacts = FsArtifacts::open(dir.path()).await.unwrap();
    let files = FsPersonFiles::of(&artifacts);
    let account = AccountSegment::of("alice");
    let (key, meta) = sample(&account, 6, b"same bytes");
    files
        .put(&key, Bytes::from_static(b"same bytes"), &meta)
        .await
        .unwrap();
    let artifact = ArtifactKey::new(key.thread(), meta.sha256);
    artifacts
        .put(&artifact, Bytes::from_static(b"same bytes"), &meta)
        .await
        .unwrap();

    // erasing the thread's artifacts leaves the person's file, and the other way round
    artifacts.delete_prefix(key.thread()).await.unwrap();
    assert!(files.head(&key).await.unwrap().is_some());
    artifacts
        .put(&artifact, Bytes::from_static(b"same bytes"), &meta)
        .await
        .unwrap();
    assert_eq!(
        files.delete_thread(&account, key.thread()).await.unwrap(),
        1
    );
    assert!(artifacts.get(&artifact).await.unwrap().is_some());
}

#[tokio::test]
async fn a_copy_is_independent_of_the_original() {
    let dir = TempDir::new().unwrap();
    let store = FsPersonFiles::of(&FsArtifacts::open(dir.path()).await.unwrap());
    let account = AccountSegment::of("alice");
    let (key, meta) = sample(&account, 7, b"fork me");
    store
        .put(&key, Bytes::from_static(b"fork me"), &meta)
        .await
        .unwrap();
    store.copy(&key, thread(8)).await.unwrap();
    assert_eq!(store.delete_thread(&account, thread(7)).await.unwrap(), 1);
    let (got, bytes) = store
        .get(&key.in_thread(thread(8)), 100)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(got, meta);
    assert_eq!(&bytes[..], b"fork me");
}
