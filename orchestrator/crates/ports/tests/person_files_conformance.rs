//! Runs the `PersonFiles` conformance testkit against the in-memory store, and pins `NoPersonFiles`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use bytes::Bytes;
use orch_core::{Classify, ErrorClass, ThreadId};
use orch_ports::memory::MemoryPersonFiles;
use orch_ports::{AccountSegment, ArtifactMeta, FileId, NoPersonFiles, PersonFileKey, PersonFiles};

async fn make() -> Option<MemoryPersonFiles> {
    Some(MemoryPersonFiles::new())
}

orch_ports::person_files_conformance!(make);

#[tokio::test]
async fn no_person_files_refuses_every_call() {
    let store = NoPersonFiles;
    let meta = ArtifactMeta::of("text/plain", None, b"x");
    let thread = ThreadId(uuid::Uuid::from_u128(1));
    let account = AccountSegment::of("alice");
    let key = PersonFileKey::new(account.clone(), FileId::new(thread, meta.sha256));
    let class = |e: orch_ports::ArtifactError| e.class();
    assert_eq!(
        class(
            store
                .put(&key, Bytes::from_static(b"x"), &meta)
                .await
                .unwrap_err()
        ),
        ErrorClass::Unsupported
    );
    assert_eq!(
        class(store.head(&key).await.unwrap_err()),
        ErrorClass::Unsupported
    );
    assert_eq!(
        class(store.get(&key, 1).await.unwrap_err()),
        ErrorClass::Unsupported
    );
    assert_eq!(
        class(store.delete(&key).await.unwrap_err()),
        ErrorClass::Unsupported
    );
    assert_eq!(
        class(store.copy(&key, thread).await.unwrap_err()),
        ErrorClass::Unsupported
    );
    assert_eq!(
        class(store.delete_thread(&account, thread).await.unwrap_err()),
        ErrorClass::Unsupported
    );
    assert_eq!(
        class(store.delete_account(&account).await.unwrap_err()),
        ErrorClass::Unsupported
    );
    assert_eq!(
        class(store.account_bytes(&account).await.unwrap_err()),
        ErrorClass::Unsupported
    );
}
