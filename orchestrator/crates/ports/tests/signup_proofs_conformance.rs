//! Runs the `SignupProofs` conformance testkit against the in-memory adapter.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::UserId;
use orch_ports::SignupProofs;
use orch_ports::memory::MemorySignupProofs;

async fn make() -> Option<MemorySignupProofs> {
    Some(MemorySignupProofs::new())
}

orch_ports::signup_proofs_conformance!(make);

/// A store that is down says so, and never that a person is not proven.
#[tokio::test]
async fn a_taken_down_store_is_unavailable() {
    let store = MemorySignupProofs::new();
    store.set_down(true);
    let alice = UserId::new("alice@example.test");
    assert!(store.is_proven(&alice).await.is_err());
    assert!(
        store
            .record(&alice, jiff::Timestamp::UNIX_EPOCH)
            .await
            .is_err()
    );
}
