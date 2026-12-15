//! Runs the `PersonRoles` conformance testkit against the in-memory adapter, and looks at what only it has.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::{SignedDuration, Timestamp};
use orch_core::UserId;
use orch_ports::PersonRoles;
use orch_ports::memory::MemoryPersonRoles;

async fn make() -> Option<MemoryPersonRoles> {
    Some(MemoryPersonRoles::new())
}

orch_ports::person_roles_conformance!(make);

/// A store that is taken down answers `Unavailable`, and answers again once it is set up.
#[tokio::test]
async fn a_taken_down_store_is_unavailable() {
    let store = MemoryPersonRoles::new();
    let alice = UserId::new("alice@example.test");
    let now = Timestamp::from_second(1_790_000_000).unwrap();
    store.set_down(true);
    assert!(store.current(&alice).await.is_err());
    assert!(
        store
            .record(
                &alice,
                &["user".to_owned()],
                now,
                now - SignedDuration::from_hours(1)
            )
            .await
            .is_err()
    );
    store.set_down(false);
    assert!(store.current(&alice).await.unwrap().is_none());
}
