//! `ApiKeys` conformance cases: what the application relies on from any store of the keys people made
//! (ADR 0083), stated once and run against the in-memory store and every adapter.
//!
//! An implementation supplies a fresh store (`async fn() -> Option<S>`; `None` skips the suite). Each case
//! uses people of its own and gives up after 60 seconds. Time is the caller's.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_core::{Classify, ErrorClass, UserId};
use uuid::Uuid;

use crate::{ApiKeyError, ApiKeyId, ApiKeys, KeyDigest, NewApiKey};

const CASE_TIMEOUT: Duration = Duration::from_secs(60);
const SENTINEL: &str = "sentinel-7c1e90aa-this-must-never-be-printed";

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

fn owner() -> UserId {
    UserId::new(&format!("{}@example.test", Uuid::now_v7()))
}

fn t0() -> Timestamp {
    Timestamp::from_second(1_790_000_000).expect("a timestamp")
}

fn digest() -> KeyDigest {
    let hex: String = Uuid::now_v7().simple().to_string() + &Uuid::now_v7().simple().to_string();
    KeyDigest::from_hex(&hex).expect("64 hex characters")
}

fn key(name: &str, created: Timestamp, days: i64) -> NewApiKey {
    NewApiKey {
        id: ApiKeyId(Uuid::now_v7()),
        name: name.to_owned(),
        scopes: vec!["thread.read".to_owned(), "agent.read".to_owned()],
        digest: digest(),
        last4: "a1b2".to_owned(),
        created_at: created,
        expires_at: created + SignedDuration::from_hours(24 * days),
    }
}

/// A kept key reads back with what a person lists, newest first, and a stranger sees none.
pub async fn a_key_reads_back_and_a_stranger_sees_none<S: ApiKeys>(store: S) {
    within(async {
        let (alice, bob) = (owner(), owner());
        let first = key("one", t0(), 30);
        let second = key("two", t0() + SignedDuration::from_secs(5), 30);
        let kept = store.insert(&alice, &first, 10).await.unwrap();
        store.insert(&alice, &second, 10).await.unwrap();
        assert_eq!(kept.id, first.id);
        assert_eq!(kept.name, "one");
        assert_eq!(kept.scopes, first.scopes);
        assert_eq!(kept.last4, "a1b2");
        assert_eq!(kept.expires_at, first.expires_at);
        let listed = store.list(&alice).await.unwrap();
        assert_eq!(
            listed.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(),
            ["two", "one"]
        );
        assert_eq!(listed[1], kept);
        assert!(store.list(&bob).await.unwrap().is_empty());
    })
    .await;
}

/// Another person's key is not there to revoke; one's own is deleted, and a second revoke says it is gone.
pub async fn a_stranger_cannot_revoke_and_a_revoked_key_is_gone<S: ApiKeys>(store: S) {
    within(async {
        let (alice, bob) = (owner(), owner());
        let mine = key("mine", t0(), 30);
        store.insert(&alice, &mine, 10).await.unwrap();
        assert!(!store.revoke(&bob, mine.id).await.unwrap());
        assert_eq!(store.list(&alice).await.unwrap().len(), 1);
        assert!(store.revoke(&alice, mine.id).await.unwrap());
        assert!(store.list(&alice).await.unwrap().is_empty());
        assert!(!store.revoke(&alice, mine.id).await.unwrap());
        assert!(
            !store
                .revoke(&alice, ApiKeyId(Uuid::now_v7()))
                .await
                .unwrap()
        );
    })
    .await;
}

/// The cap counts keys that are still good at the new key's time; an expired one is taken away first.
pub async fn the_cap_counts_only_keys_still_good<S: ApiKeys>(store: S) {
    within(async {
        let alice = owner();
        store
            .insert(&alice, &key("short", t0(), 1), 2)
            .await
            .unwrap();
        store
            .insert(&alice, &key("long", t0(), 30), 2)
            .await
            .unwrap();
        let refused = store
            .insert(
                &alice,
                &key("third", t0() + SignedDuration::from_hours(1), 30),
                2,
            )
            .await
            .unwrap_err();
        assert!(matches!(refused, ApiKeyError::TooMany { limit: 2 }));
        assert_eq!(refused.class(), ErrorClass::Rejected);
        assert_eq!(store.list(&alice).await.unwrap().len(), 2);
        // two days on, "short" has expired: it goes, and the new key fits
        let later = t0() + SignedDuration::from_hours(48);
        store
            .insert(&alice, &key("fourth", later, 30), 2)
            .await
            .unwrap();
        let names: Vec<String> = store
            .list(&alice)
            .await
            .unwrap()
            .into_iter()
            .map(|k| k.name)
            .collect();
        assert_eq!(names, ["fourth", "long"]);
    })
    .await;
}

/// Of many inserts at once for one person, no more than the cap are kept.
pub async fn concurrent_inserts_keep_no_more_than_the_cap<S: ApiKeys>(store: S) {
    within(async {
        let store = Arc::new(store);
        let alice = owner();
        let mut tasks = Vec::new();
        for n in 0..12 {
            let (store, alice) = (Arc::clone(&store), alice.clone());
            tasks.push(tokio::spawn(async move {
                store
                    .insert(&alice, &key(&format!("k{n}"), t0(), 30), 3)
                    .await
            }));
        }
        let mut kept = 0;
        for task in tasks {
            match task.await.unwrap() {
                Ok(_) => kept += 1,
                Err(ApiKeyError::TooMany { .. }) => {}
                Err(other) => panic!("unexpected: {other}"),
            }
        }
        assert_eq!(kept, 3);
        assert_eq!(store.list(&alice).await.unwrap().len(), 3);
    })
    .await;
}

/// Erasing one person's keys leaves the others', and is idempotent.
pub async fn erase_owner_removes_only_that_owners_keys<S: ApiKeys>(store: S) {
    within(async {
        let (alice, bob) = (owner(), owner());
        store
            .insert(&alice, &key("a1", t0(), 30), 10)
            .await
            .unwrap();
        store
            .insert(&alice, &key("a2", t0(), 30), 10)
            .await
            .unwrap();
        store.insert(&bob, &key("b1", t0(), 30), 10).await.unwrap();
        assert_eq!(store.erase_owner(&alice).await.unwrap(), 2);
        assert_eq!(store.erase_owner(&alice).await.unwrap(), 0);
        assert!(store.list(&alice).await.unwrap().is_empty());
        assert_eq!(store.list(&bob).await.unwrap().len(), 1);
    })
    .await;
}

/// No `Debug` shows a digest, and the cap's error names no owner.
pub async fn nothing_printed_names_the_owner_or_the_digest<S: ApiKeys>(store: S) {
    within(async {
        let alice = UserId::new(&format!("{SENTINEL}@example.test"));
        let new = key("named", t0(), 30);
        let hex = new.digest.as_str().to_owned();
        assert!(!format!("{:?}", new.digest).contains(&hex));
        assert!(!format!("{new:?}").contains(&hex));
        store.insert(&alice, &new, 1).await.unwrap();
        let refused = store
            .insert(&alice, &key("two", t0(), 30), 1)
            .await
            .unwrap_err();
        let printed = format!("{refused} {refused:?}");
        assert!(!printed.contains(SENTINEL) && !printed.contains(&hex));
        let listed = format!("{:?}", store.list(&alice).await.unwrap());
        assert!(!listed.contains(&hex));
    })
    .await;
}
