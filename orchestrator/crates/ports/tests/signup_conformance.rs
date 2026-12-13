//! Runs the `SignupInvites` conformance testkit against the in-memory adapter, and looks at what only it has.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::{SignedDuration, Timestamp};
use orch_core::UserId;
use orch_ports::memory::MemorySignupInvites;
use orch_ports::{InvitationId, KeyDigest, NewInvitation, SignupInvites};

async fn make() -> Option<MemorySignupInvites> {
    Some(MemorySignupInvites::new())
}

orch_ports::signup_conformance!(make);

/// The store keeps the digest it was given and answers a taken-down store with `Unavailable`.
#[tokio::test]
async fn a_taken_down_store_is_unavailable_and_keeps_the_digest_only() {
    let store = MemorySignupInvites::new();
    let digest = KeyDigest::from_hex(&"cd".repeat(32)).unwrap();
    let now = Timestamp::from_second(1_790_000_000).unwrap();
    let new = NewInvitation {
        id: InvitationId(uuid::Uuid::now_v7()),
        email: "alice@example.test".into(),
        digest: digest.clone(),
        issued_by: UserId::new("operator@example.test"),
        issued_at: now,
        expires_at: now + SignedDuration::from_hours(24),
    };
    store.insert(&new, 5).await.unwrap();
    assert!(store.holds_digest(&digest));
    store.set_down(true);
    assert!(store.list().await.is_err());
    assert!(
        store
            .is_admitted(&UserId::new("alice@example.test"))
            .await
            .is_err()
    );
}
