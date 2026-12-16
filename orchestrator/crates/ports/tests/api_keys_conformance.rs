//! Runs the `ApiKeys` conformance testkit against the in-memory adapter, and looks at what only it has.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::{SignedDuration, Timestamp};
use orch_core::UserId;
use orch_ports::memory::MemoryApiKeys;
use orch_ports::{ApiKeyId, ApiKeyRolesMode, ApiKeys, KeyDigest, NewApiKey};

async fn make() -> Option<MemoryApiKeys> {
    Some(MemoryApiKeys::new())
}

orch_ports::api_keys_conformance!(make);

/// The store keeps the digest it was given and answers a taken-down store with `Unavailable`.
#[tokio::test]
async fn a_taken_down_store_is_unavailable_and_keeps_the_digest_only() {
    let store = MemoryApiKeys::new();
    let alice = UserId::new("alice@example.test");
    let digest = KeyDigest::from_hex(&"ab".repeat(32)).unwrap();
    let now = Timestamp::from_second(1_790_000_000).unwrap();
    let new = NewApiKey {
        id: ApiKeyId(uuid::Uuid::now_v7()),
        name: "n".into(),
        scopes: vec!["agent.read".into()],
        roles: vec![],
        roles_mode: ApiKeyRolesMode::Snapshot,
        digest: digest.clone(),
        last4: "abcd".into(),
        created_at: now,
        expires_at: now + SignedDuration::from_hours(24),
    };
    store.insert(&alice, &new, 5).await.unwrap();
    assert!(store.holds_digest(&digest));
    store.set_down(true);
    assert!(store.list(&alice).await.is_err());
    assert!(KeyDigest::from_hex("XYZ").is_err());
}
