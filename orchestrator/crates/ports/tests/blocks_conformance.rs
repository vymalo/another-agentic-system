//! Runs the `PersonBlocks` conformance testkit against the in-memory adapter, and looks at what only it has.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::memory::MemoryPersonBlocks;
use orch_ports::{BlockId, NewBlock, PersonBlocks};

async fn make() -> Option<MemoryPersonBlocks> {
    Some(MemoryPersonBlocks::new())
}

orch_ports::blocks_conformance!(make);

/// A taken-down store answers every call with an error, never with "not blocked".
#[tokio::test]
async fn a_taken_down_store_is_unavailable_and_never_says_not_blocked() {
    let store = MemoryPersonBlocks::new();
    let alice = UserId::new("alice@example.test");
    store
        .block(&NewBlock {
            id: BlockId(uuid::Uuid::now_v7()),
            person: alice.clone(),
            by: UserId::new("operator@example.test"),
            at: Timestamp::from_second(1_790_000_000).unwrap(),
            reason: "r".into(),
        })
        .await
        .unwrap();
    store.set_down(true);
    assert!(store.is_blocked(&alice).await.is_err());
    assert!(store.list().await.is_err());
    store.set_down(false);
    assert!(store.is_blocked(&alice).await.unwrap());
}
