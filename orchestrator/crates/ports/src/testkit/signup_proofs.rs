//! `SignupProofs` conformance cases: what the application relies on from any store of the people who proved who
//! they are (issue #295), stated once and run against the in-memory store and every adapter.
//!
//! An implementation supplies a fresh store (`async fn() -> Option<S>`; `None` skips the suite). Each case
//! uses people of its own and gives up after 60 seconds.

use std::fmt::Debug;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_core::UserId;
use uuid::Uuid;

use crate::SignupProofs;

const CASE_TIMEOUT: Duration = Duration::from_secs(60);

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

/// A person is proven once recorded, a second record changes nothing, and nobody else is.
pub async fn a_record_proves_its_person_only<S: SignupProofs>(store: S) {
    within(async {
        let (alice, mallory) = (person(), person());
        assert!(!store.is_proven(&alice).await.unwrap());
        store.record(&alice, t0()).await.unwrap();
        store
            .record(&alice, t0() + SignedDuration::from_secs(9))
            .await
            .unwrap();
        assert!(store.is_proven(&alice).await.unwrap());
        assert!(!store.is_proven(&mallory).await.unwrap());
    })
    .await;
}

/// Any number of records of one person at once succeed.
pub async fn concurrent_records_of_one_person_all_succeed<S: SignupProofs>(store: S) {
    within(async {
        let store = Arc::new(store);
        let alice = person();
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let (store, alice) = (Arc::clone(&store), alice.clone());
                tokio::spawn(async move { store.record(&alice, t0()).await })
            })
            .collect();
        for task in tasks {
            task.await.unwrap().unwrap();
        }
        assert!(store.is_proven(&alice).await.unwrap());
    })
    .await;
}

/// An erase forgets that person only, and a second one finds nothing.
pub async fn erase_person_forgets_that_person_only<S: SignupProofs>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        store.record(&alice, t0()).await.unwrap();
        store.record(&bob, t0()).await.unwrap();
        assert_eq!(store.erase_person(&alice).await.unwrap(), 1);
        assert_eq!(store.erase_person(&alice).await.unwrap(), 0);
        assert!(!store.is_proven(&alice).await.unwrap());
        assert!(store.is_proven(&bob).await.unwrap());
    })
    .await;
}

/// The store's `Debug` names nobody.
pub async fn a_printed_store_of_proofs_names_nobody<S: SignupProofs + Debug>(store: S) {
    within(async {
        let alice = person();
        store.record(&alice, t0()).await.unwrap();
        assert!(!format!("{store:?}").contains(alice.as_str()));
    })
    .await;
}
