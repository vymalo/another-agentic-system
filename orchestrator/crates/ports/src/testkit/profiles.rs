//! `ProfileAssignments` conformance cases: what the application relies on from any store of assignments
//! (issue #282), stated once and run against the in-memory store and every adapter.
//!
//! An implementation supplies a fresh store (`async fn() -> Option<S>`; `None` skips the suite). Each case uses
//! people of its own and gives up after 60 seconds. Time is the caller's.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_core::UserId;
use uuid::Uuid;

use crate::{NewAssignment, ProfileAssignments};

const CASE_TIMEOUT: Duration = Duration::from_secs(60);
const SENTINEL: &str = "sentinel-5d20f1bb-this-must-never-be-printed";

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

fn person() -> UserId {
    UserId::new(&format!("{}@example.test", Uuid::now_v7()))
}

fn operator() -> UserId {
    UserId::new("operator@example.test")
}

fn t0() -> Timestamp {
    Timestamp::from_second(1_790_000_000).expect("a timestamp")
}

fn new(who: &UserId, profile: &str, secs: i64) -> NewAssignment {
    NewAssignment {
        person: who.clone(),
        profile: profile.to_owned(),
        by: operator(),
        at: t0() + SignedDuration::from_secs(secs),
    }
}

/// A profile is its person's only, and assigning again replaces it.
pub async fn an_assignment_is_the_persons_only_and_assigning_again_replaces_it<
    S: ProfileAssignments,
>(
    store: S,
) {
    within(async {
        let (alice, bob) = (person(), person());
        assert_eq!(store.get(&alice).await.unwrap(), None);
        store.assign(&new(&alice, "free", 0)).await.unwrap();
        assert_eq!(store.get(&alice).await.unwrap().as_deref(), Some("free"));
        assert_eq!(store.get(&bob).await.unwrap(), None);
        store.assign(&new(&alice, "team", 5)).await.unwrap();
        assert_eq!(store.get(&alice).await.unwrap().as_deref(), Some("team"));
        let mine: Vec<_> = store
            .list()
            .await
            .unwrap()
            .into_iter()
            .filter(|a| a.person == alice)
            .collect();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].profile, "team");
        assert_eq!(mine[0].assigned_by, operator());
        assert_eq!(mine[0].assigned_at, t0() + SignedDuration::from_secs(5));
    })
    .await;
}

/// Of many assigns of one person at once, one row remains.
pub async fn concurrent_assigns_of_one_person_leave_one_row<S: ProfileAssignments>(store: S) {
    within(async {
        let store = Arc::new(store);
        let alice = person();
        let mut tasks = Vec::new();
        for n in 0..12_i64 {
            let (store, alice) = (Arc::clone(&store), alice.clone());
            tasks.push(tokio::spawn(async move {
                store.assign(&new(&alice, &format!("p{n}"), n)).await
            }));
        }
        for task in tasks {
            task.await.unwrap().unwrap();
        }
        let rows = store
            .list()
            .await
            .unwrap()
            .into_iter()
            .filter(|a| a.person == alice)
            .count();
        assert_eq!(rows, 1);
        assert!(store.get(&alice).await.unwrap().is_some());
    })
    .await;
}

/// Unassigning takes the profile away once; a second says there was none.
pub async fn unassign_takes_the_profile_away_once<S: ProfileAssignments>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        assert!(!store.unassign(&alice).await.unwrap());
        store.assign(&new(&alice, "free", 0)).await.unwrap();
        store.assign(&new(&bob, "free", 0)).await.unwrap();
        assert!(store.unassign(&alice).await.unwrap());
        assert!(!store.unassign(&alice).await.unwrap());
        assert_eq!(store.get(&alice).await.unwrap(), None);
        assert_eq!(store.get(&bob).await.unwrap().as_deref(), Some("free"));
    })
    .await;
}

/// The list is the newest first.
pub async fn the_assignment_list_is_newest_first<S: ProfileAssignments>(store: S) {
    within(async {
        let (a, b, c) = (person(), person(), person());
        for (who, secs) in [(&a, 0), (&b, 5), (&c, 9)] {
            store.assign(&new(who, "free", secs)).await.unwrap();
        }
        let mine: Vec<UserId> = store
            .list()
            .await
            .unwrap()
            .into_iter()
            .map(|x| x.person)
            .filter(|p| [&a, &b, &c].contains(&p))
            .collect();
        assert_eq!(mine, [c, b, a]);
    })
    .await;
}

/// Erasing a person deletes their row only, and is idempotent.
pub async fn erase_person_removes_the_row_of_that_person_only<S: ProfileAssignments>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        store.assign(&new(&alice, "free", 0)).await.unwrap();
        store.assign(&new(&bob, "free", 0)).await.unwrap();
        assert_eq!(store.erase_person(&alice).await.unwrap(), 1);
        assert_eq!(store.erase_person(&alice).await.unwrap(), 0);
        assert_eq!(store.get(&alice).await.unwrap(), None);
        assert_eq!(store.get(&bob).await.unwrap().as_deref(), Some("free"));
    })
    .await;
}

/// No `Debug` shows a person.
pub async fn nothing_printed_names_the_person<S: ProfileAssignments>(store: S) {
    within(async {
        let alice = UserId::new(&format!("{SENTINEL}@example.test"));
        let assignment = new(&alice, "free", 0);
        assert!(!format!("{assignment:?}").contains(SENTINEL));
        store.assign(&assignment).await.unwrap();
        let listed = format!("{:?}", store.list().await.unwrap());
        assert!(!listed.contains(SENTINEL));
    })
    .await;
}
