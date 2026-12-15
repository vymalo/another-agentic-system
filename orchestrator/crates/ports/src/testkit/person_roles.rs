//! `PersonRoles` conformance cases: what the application relies on from any store of the roles a person was
//! last seen with, stated once and run against the in-memory store and every adapter.
//!
//! An implementation supplies a fresh store (`async fn() -> Option<S>`; `None` skips the suite). Each case
//! uses people of its own and gives up after 60 seconds. Time is the caller's.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_core::{Classify, ErrorClass, UserId};
use uuid::Uuid;

use crate::{PersonRoles, PersonRolesError};

const CASE_TIMEOUT: Duration = Duration::from_secs(60);
const SENTINEL: &str = "sentinel-3d52f0c1-this-must-never-be-printed";

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

fn person() -> UserId {
    UserId::new(&format!("{}@example.test", Uuid::now_v7()))
}

fn t0() -> Timestamp {
    Timestamp::from_second(1_790_000_000).expect("a timestamp")
}

fn roles(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// A recorded set reads back sorted, each role once, with the time it was written; a stranger has none.
pub async fn a_recorded_set_reads_back_sorted_and_a_stranger_has_none<S: PersonRoles>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        assert!(store.current(&alice).await.unwrap().is_none());
        let stale = t0() - SignedDuration::from_hours(1);
        assert!(
            store
                .record(&alice, &roles(&["user", "admin", "user", ""]), t0(), stale)
                .await
                .unwrap()
        );
        let seen = store.current(&alice).await.unwrap().expect("a row");
        assert_eq!(seen.roles, roles(&["admin", "user"]));
        assert_eq!(seen.seen_at, t0());
        assert!(store.current(&bob).await.unwrap().is_none());
    })
    .await;
}

/// A new set replaces the old at once, however recent the old one is; a removed role is gone.
pub async fn a_changed_set_replaces_and_a_removed_role_is_gone<S: PersonRoles>(store: S) {
    within(async {
        let alice = person();
        let stale = t0() - SignedDuration::from_hours(1);
        store
            .record(&alice, &roles(&["user", "admin"]), t0(), stale)
            .await
            .unwrap();
        let later = t0() + SignedDuration::from_secs(5);
        assert!(
            store
                .record(&alice, &roles(&["user"]), later, stale)
                .await
                .unwrap()
        );
        let seen = store.current(&alice).await.unwrap().expect("a row");
        assert_eq!(seen.roles, roles(&["user"]));
        assert_eq!(seen.seen_at, later);
    })
    .await;
}

/// The same set writes nothing while the last write is newer than `stale_before`, and writes once it is not.
pub async fn an_unchanged_set_writes_only_when_the_last_write_is_stale<S: PersonRoles>(store: S) {
    within(async {
        let alice = person();
        let hour = SignedDuration::from_hours(1);
        assert!(
            store
                .record(&alice, &roles(&["user"]), t0(), t0() - hour)
                .await
                .unwrap()
        );
        // the same set, a minute on: nothing to write
        let soon = t0() + SignedDuration::from_mins(1);
        assert!(
            !store
                .record(&alice, &roles(&["user"]), soon, soon - hour)
                .await
                .unwrap()
        );
        assert_eq!(store.current(&alice).await.unwrap().unwrap().seen_at, t0());
        // an hour on, the recorded time is at the edge: it is written (at or before `stale_before`)
        let later = t0() + hour;
        assert!(
            store
                .record(&alice, &roles(&["user"]), later, later - hour)
                .await
                .unwrap()
        );
        assert_eq!(store.current(&alice).await.unwrap().unwrap().seen_at, later);
    })
    .await;
}

/// A set of no role, or of none a store keeps, is never written, and it does not take a kept set away.
pub async fn an_empty_set_is_never_written<S: PersonRoles>(store: S) {
    within(async {
        let alice = person();
        let stale = t0() + SignedDuration::from_hours(1);
        assert!(!store.record(&alice, &[], t0(), stale).await.unwrap());
        assert!(
            !store
                .record(&alice, &roles(&[""]), t0(), stale)
                .await
                .unwrap()
        );
        assert!(store.current(&alice).await.unwrap().is_none());
        store
            .record(&alice, &roles(&["user"]), t0(), stale)
            .await
            .unwrap();
        assert!(!store.record(&alice, &[], t0(), stale).await.unwrap());
        assert_eq!(
            store.current(&alice).await.unwrap().unwrap().roles,
            roles(&["user"])
        );
    })
    .await;
}

/// Of any number of records of one new set at once, exactly one writes.
pub async fn concurrent_records_of_one_set_write_once<S: PersonRoles>(store: S) {
    within(async {
        let store = Arc::new(store);
        let alice = person();
        let stale = t0() - SignedDuration::from_hours(1);
        let mut tasks = Vec::new();
        for _ in 0..8 {
            let store = Arc::clone(&store);
            let alice = alice.clone();
            tasks.push(tokio::spawn(async move {
                store
                    .record(&alice, &roles(&["user", "admin"]), t0(), stale)
                    .await
                    .unwrap()
            }));
        }
        let mut wrote = 0;
        for task in tasks {
            if task.await.unwrap() {
                wrote += 1;
            }
        }
        assert_eq!(wrote, 1);
    })
    .await;
}

/// Erasing a person deletes their row and nobody else's, and a second erase finds none.
pub async fn erase_person_removes_only_that_person<S: PersonRoles>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        let stale = t0() - SignedDuration::from_hours(1);
        store
            .record(&alice, &roles(&["user"]), t0(), stale)
            .await
            .unwrap();
        store
            .record(&bob, &roles(&["user"]), t0(), stale)
            .await
            .unwrap();
        assert_eq!(store.erase_person(&alice).await.unwrap(), 1);
        assert_eq!(store.erase_person(&alice).await.unwrap(), 0);
        assert!(store.current(&alice).await.unwrap().is_none());
        assert!(store.current(&bob).await.unwrap().is_some());
    })
    .await;
}

/// No `Debug` or error text names the person or a role.
pub async fn nothing_printed_names_the_person_or_a_role<S: PersonRoles>(store: S) {
    within(async {
        let alice = UserId::new(&format!("{SENTINEL}@example.test"));
        let stale = t0() - SignedDuration::from_hours(1);
        store
            .record(&alice, &roles(&[SENTINEL]), t0(), stale)
            .await
            .unwrap();
        let seen = store.current(&alice).await.unwrap().expect("a row");
        assert!(!format!("{seen:?}").contains(SENTINEL));
        let error = PersonRolesError::unavailable("the store failed");
        assert!(!format!("{error} {error:?}").contains(SENTINEL));
        assert_eq!(error.class(), ErrorClass::Transient);
    })
    .await;
}
