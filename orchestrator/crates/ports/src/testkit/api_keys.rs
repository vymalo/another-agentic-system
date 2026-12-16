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

use crate::{ApiKeyError, ApiKeyId, ApiKeyRolesMode, ApiKeys, KeyDigest, NewApiKey};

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
        roles: vec!["user".to_owned(), "team lead".to_owned()],
        roles_mode: ApiKeyRolesMode::Snapshot,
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

/// A digest finds its key while the key is good, with the maker, the roles and the scopes it was kept with; a
/// revoked key, an expired one, one that never was and an erased owner's are the same `None`.
pub async fn find_reads_a_good_key_by_its_digest_and_nothing_else<S: ApiKeys>(store: S) {
    within(async {
        let (alice, bob) = (owner(), owner());
        let mine = key("mine", t0(), 30);
        let other = key("other", t0(), 30);
        store.insert(&alice, &mine, 10).await.unwrap();
        store.insert(&bob, &other, 10).await.unwrap();
        let now = t0() + SignedDuration::from_hours(1);
        let found = store.find(&mine.digest, now).await.unwrap().expect("good");
        assert_eq!(found.id, mine.id);
        assert_eq!(found.owner, alice);
        assert_eq!(found.roles, mine.roles, "a role with a space survives");
        assert_eq!(found.scopes, mine.scopes);
        assert_eq!(found.expires_at, mine.expires_at);
        assert_eq!(found.last_used_at, None);
        let printed = format!("{found:?}");
        assert!(!printed.contains(alice.as_str()) && !printed.contains("team lead"));
        // the digest of another key is another key
        assert_eq!(
            store.find(&other.digest, now).await.unwrap().unwrap().owner,
            bob
        );
        // a digest that was never kept
        assert!(store.find(&digest(), now).await.unwrap().is_none());
        // expired: good until expires_at, and not at it
        assert!(
            store
                .find(&mine.digest, mine.expires_at - SignedDuration::from_secs(1))
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            store
                .find(&mine.digest, mine.expires_at)
                .await
                .unwrap()
                .is_none()
        );
        // revoked
        assert!(store.revoke(&alice, mine.id).await.unwrap());
        assert!(store.find(&mine.digest, now).await.unwrap().is_none());
        // erased
        assert_eq!(store.erase_owner(&bob).await.unwrap(), 1);
        assert!(store.find(&other.digest, now).await.unwrap().is_none());
    })
    .await;
}

/// A use is written when none is recorded or the recorded one is stale, and not otherwise; a key that is gone is
/// not written.
pub async fn touch_writes_only_when_the_last_use_is_stale<S: ApiKeys>(store: S) {
    within(async {
        let alice = owner();
        let mine = key("mine", t0(), 30);
        store.insert(&alice, &mine, 10).await.unwrap();
        let hour = SignedDuration::from_hours(1);
        let first = t0() + hour;
        assert!(store.touch(mine.id, first, first - hour).await.unwrap());
        let found = store.find(&mine.digest, first).await.unwrap().unwrap();
        assert_eq!(found.last_used_at, Some(first));
        // a minute later, with an hour of grace: no write
        let soon = first + SignedDuration::from_mins(1);
        assert!(!store.touch(mine.id, soon, soon - hour).await.unwrap());
        let found = store.find(&mine.digest, soon).await.unwrap().unwrap();
        assert_eq!(found.last_used_at, Some(first));
        // two hours later it is stale
        let later = first + hour + hour;
        assert!(store.touch(mine.id, later, later - hour).await.unwrap());
        let found = store.find(&mine.digest, later).await.unwrap().unwrap();
        assert_eq!(found.last_used_at, Some(later));
        // a key that is gone
        assert!(store.revoke(&alice, mine.id).await.unwrap());
        assert!(!store.touch(mine.id, later + hour, later).await.unwrap());
        assert!(
            !store
                .touch(ApiKeyId(Uuid::now_v7()), later, later)
                .await
                .unwrap()
        );
    })
    .await;
}

/// A key's mode reads back in the list, in `find` and in `find_by_id`: `snapshot` keeps its roles, `follow` keeps
/// none, and the mode of a kept key is never another's.
pub async fn the_roles_mode_reads_back_and_a_follow_key_keeps_no_roles<S: ApiKeys>(store: S) {
    within(async {
        let alice = owner();
        let snapshot = key("snapshot", t0(), 30);
        let mut follow = key("follow", t0() + SignedDuration::from_secs(5), 30);
        follow.roles_mode = ApiKeyRolesMode::Follow;
        follow.roles = Vec::new();
        let kept = store.insert(&alice, &snapshot, 10).await.unwrap();
        assert_eq!(kept.roles_mode, ApiKeyRolesMode::Snapshot);
        let kept = store.insert(&alice, &follow, 10).await.unwrap();
        assert_eq!(kept.roles_mode, ApiKeyRolesMode::Follow);
        let listed = store.list(&alice).await.unwrap();
        assert_eq!(listed[0].roles_mode, ApiKeyRolesMode::Follow);
        assert_eq!(listed[1].roles_mode, ApiKeyRolesMode::Snapshot);
        let now = t0() + SignedDuration::from_hours(1);
        let found = store.find(&follow.digest, now).await.unwrap().unwrap();
        assert_eq!(found.roles_mode, ApiKeyRolesMode::Follow);
        assert!(found.roles.is_empty());
        let found = store.find(&snapshot.digest, now).await.unwrap().unwrap();
        assert_eq!(found.roles_mode, ApiKeyRolesMode::Snapshot);
        assert_eq!(found.roles, snapshot.roles);
    })
    .await;
}

/// `find_by_id` reads a good key by its id, with what `find` reads, and nothing else: not an expired one, not a
/// revoked one, not one that never was.
pub async fn find_by_id_reads_a_good_key_and_nothing_else<S: ApiKeys>(store: S) {
    within(async {
        let (alice, bob) = (owner(), owner());
        let mine = key("mine", t0(), 30);
        let other = key("other", t0(), 30);
        store.insert(&alice, &mine, 10).await.unwrap();
        store.insert(&bob, &other, 10).await.unwrap();
        let now = t0() + SignedDuration::from_hours(1);
        let found = store.find_by_id(mine.id, now).await.unwrap().expect("good");
        assert_eq!(found.id, mine.id);
        assert_eq!(found.owner, alice);
        assert_eq!(found.roles, mine.roles);
        assert_eq!(found.scopes, mine.scopes);
        assert_eq!(found.expires_at, mine.expires_at);
        assert_eq!(
            found,
            store.find(&mine.digest, now).await.unwrap().unwrap(),
            "the same grant as the digest names"
        );
        assert_eq!(
            store
                .find_by_id(other.id, now)
                .await
                .unwrap()
                .unwrap()
                .owner,
            bob
        );
        assert!(
            store
                .find_by_id(ApiKeyId(Uuid::now_v7()), now)
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            store
                .find_by_id(mine.id, mine.expires_at - SignedDuration::from_secs(1))
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            store
                .find_by_id(mine.id, mine.expires_at)
                .await
                .unwrap()
                .is_none()
        );
        assert!(store.revoke(&alice, mine.id).await.unwrap());
        assert!(store.find_by_id(mine.id, now).await.unwrap().is_none());
        assert_eq!(store.erase_owner(&bob).await.unwrap(), 1);
        assert!(store.find_by_id(other.id, now).await.unwrap().is_none());
    })
    .await;
}
