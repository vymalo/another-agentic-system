//! Runs the `ProfileAssignments` conformance testkit against the in-memory adapter, and looks at what only it has.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::memory::MemoryProfileAssignments;
use orch_ports::{NewAssignment, ProfileAssignments};

async fn make() -> Option<MemoryProfileAssignments> {
    Some(MemoryProfileAssignments::new())
}

orch_ports::profiles_conformance!(make);

/// A taken-down store answers every call with an error, never with "no profile".
#[tokio::test]
async fn a_taken_down_store_is_unavailable_and_never_says_no_profile() {
    let store = MemoryProfileAssignments::new();
    let alice = UserId::new("alice@example.test");
    store
        .assign(&NewAssignment {
            person: alice.clone(),
            profile: "free".into(),
            by: UserId::new("operator@example.test"),
            at: Timestamp::from_second(1_790_000_000).unwrap(),
        })
        .await
        .unwrap();
    store.set_down(true);
    assert!(store.get(&alice).await.is_err());
    assert!(store.list().await.is_err());
    store.set_down(false);
    assert_eq!(store.get(&alice).await.unwrap().as_deref(), Some("free"));
}
