//! Runs the `AccountLinks` conformance testkit against the in-memory adapter, and looks at what only
//! the in-memory adapter has: a store taken down, and links that are shared between clones.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::Timestamp;
use orch_core::{Classify, ErrorClass, UserId};
use orch_ports::memory::MemoryAccountLinks;
use orch_ports::{
    AccountLinkError, AccountLinks, ExternalId, ExternalLogin, LinkProvider, NoAccountLinks,
};

async fn make() -> Option<MemoryAccountLinks> {
    Some(MemoryAccountLinks::new())
}

orch_ports::account_links_conformance!(make);

fn now() -> Timestamp {
    Timestamp::from_second(1_790_000_000).unwrap()
}

#[tokio::test]
async fn clones_share_the_links() {
    let store = MemoryAccountLinks::new();
    let clone = store.clone();
    let alice = UserId::new("alice@example.test");
    store
        .put(
            &alice,
            LinkProvider::GitHub,
            ExternalId::new(7),
            &ExternalLogin::new("octocat").unwrap(),
            now(),
        )
        .await
        .unwrap();
    assert_eq!(clone.len(), 1);
    assert!(!clone.is_empty());
}

#[tokio::test]
async fn a_store_that_is_down_is_unavailable_and_changes_nothing() {
    let store = MemoryAccountLinks::new();
    let alice = UserId::new("alice@example.test");
    let (id, login) = (ExternalId::new(7), ExternalLogin::new("octocat").unwrap());
    store
        .put(&alice, LinkProvider::GitHub, id, &login, now())
        .await
        .unwrap();
    store.set_down(true);
    let provider = LinkProvider::GitHub;
    for error in [
        store.get(&alice, provider).await.map(|_| ()).unwrap_err(),
        store
            .put(&alice, provider, id, &login, now())
            .await
            .map(|_| ())
            .unwrap_err(),
        store
            .mark_needs_relink(&alice, provider, id, now())
            .await
            .map(|_| ())
            .unwrap_err(),
        store
            .remove(&alice, provider)
            .await
            .map(|_| ())
            .unwrap_err(),
    ] {
        assert!(matches!(error, AccountLinkError::Unavailable { .. }));
        assert_eq!(error.class(), ErrorClass::Transient);
    }
    store.set_down(false);
    assert!(store.get(&alice, provider).await.unwrap().is_some());
}

#[tokio::test]
async fn the_refusing_store_refuses_every_call_and_the_memory_one_can_stand_for_it() {
    let alice = UserId::new("alice@example.test");
    let provider = LinkProvider::GitHub;
    assert!(NoAccountLinks.get(&alice, provider).await.is_err());
    assert!(NoAccountLinks.remove(&alice, provider).await.is_err());
    let standing = MemoryAccountLinks::from(NoAccountLinks);
    assert!(standing.get(&alice, provider).await.is_err());
}

#[test]
fn a_provider_and_a_state_have_one_word_each() {
    use orch_ports::LinkState;
    assert_eq!(LinkProvider::parse("github"), Some(LinkProvider::GitHub));
    assert_eq!("github".parse::<LinkProvider>(), Ok(LinkProvider::GitHub));
    assert_eq!(LinkProvider::parse("GitHub"), None);
    assert_eq!(LinkProvider::GitHub.to_string(), "github");
    for state in [LinkState::Linked, LinkState::NeedsRelink] {
        assert_eq!(LinkState::parse(state.as_str()), Some(state));
    }
    assert_eq!(LinkState::parse("unlinked"), None, "unlinked is no row");
}

#[test]
fn a_login_is_a_short_line_without_control_characters() {
    assert!(ExternalLogin::new("octocat").is_ok());
    assert!(ExternalLogin::new("").is_err());
    assert!(ExternalLogin::new("a\nb").is_err());
    assert!(ExternalLogin::new(&"a".repeat(100)).is_ok());
    assert!(ExternalLogin::new(&"a".repeat(101)).is_err());
}
