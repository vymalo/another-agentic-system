//! `PersonBlocks` conformance cases: what the application relies on from any store of blocks (issue #295),
//! stated once and run against the in-memory store and every adapter.
//!
//! An implementation supplies a fresh store (`async fn() -> Option<S>`; `None` skips the suite). Each case
//! uses people of its own and gives up after 60 seconds. Time is the caller's.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_core::UserId;
use uuid::Uuid;

use crate::{BlockId, NewBlock, PersonBlocks};

const CASE_TIMEOUT: Duration = Duration::from_secs(60);
const SENTINEL: &str = "sentinel-7b41c0aa-this-must-never-be-printed";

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

fn new_block(who: &UserId, at: Timestamp, reason: &str) -> NewBlock {
    NewBlock {
        id: BlockId(Uuid::now_v7()),
        person: who.clone(),
        by: operator(),
        at,
        reason: reason.to_owned(),
    }
}

/// A block stops its person and nobody else, and a second block of the same person is refused.
pub async fn a_block_stops_its_person_only_and_stands_once<S: PersonBlocks>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        assert!(!store.is_blocked(&alice).await.unwrap());
        assert!(
            store
                .block(&new_block(&alice, t0(), "first"))
                .await
                .unwrap()
        );
        assert!(store.is_blocked(&alice).await.unwrap());
        assert!(!store.is_blocked(&bob).await.unwrap());
        // one standing block per person: the second is refused and writes nothing
        let again = new_block(&alice, t0() + SignedDuration::from_secs(5), "second");
        assert!(!store.block(&again).await.unwrap());
        let mine: Vec<_> = store
            .list()
            .await
            .unwrap()
            .into_iter()
            .filter(|b| b.person == alice)
            .collect();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].reason, "first");
        assert_eq!(mine[0].blocked_by, operator());
        assert_eq!(mine[0].blocked_at, t0());
        assert!(mine[0].lifted.is_none());
    })
    .await;
}

/// Of many blocks of one person at once, exactly one is written.
pub async fn concurrent_blocks_of_one_person_write_exactly_one<S: PersonBlocks>(store: S) {
    within(async {
        let store = Arc::new(store);
        let alice = person();
        let mut tasks = Vec::new();
        for n in 0..12 {
            let (store, alice) = (Arc::clone(&store), alice.clone());
            tasks.push(tokio::spawn(async move {
                store
                    .block(&new_block(
                        &alice,
                        t0() + SignedDuration::from_secs(n),
                        "race",
                    ))
                    .await
            }));
        }
        let mut written = 0;
        for task in tasks {
            if task.await.unwrap().unwrap() {
                written += 1;
            }
        }
        assert_eq!(written, 1);
        let rows = store
            .list()
            .await
            .unwrap()
            .into_iter()
            .filter(|b| b.person == alice)
            .count();
        assert_eq!(rows, 1);
    })
    .await;
}

/// A lift ends the block, records who lifted it, when and why, keeps the row, and a second lift says
/// there is nothing to lift. The person can be blocked again, as a new row.
pub async fn a_lift_ends_the_block_and_is_recorded<S: PersonBlocks>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        let lifter = UserId::new("second-operator@example.test");
        let at = t0() + SignedDuration::from_secs(90);
        // nothing stands for either yet
        assert!(!store.lift(&alice, &lifter, at, "no block").await.unwrap());
        assert!(store.block(&new_block(&alice, t0(), "why")).await.unwrap());
        assert!(store.block(&new_block(&bob, t0(), "why")).await.unwrap());
        assert!(store.lift(&alice, &lifter, at, "cleared").await.unwrap());
        assert!(!store.is_blocked(&alice).await.unwrap());
        assert!(store.is_blocked(&bob).await.unwrap());
        assert!(!store.lift(&alice, &lifter, at, "again").await.unwrap());
        let read = store
            .list()
            .await
            .unwrap()
            .into_iter()
            .find(|b| b.person == alice)
            .unwrap();
        let lifted = read.lifted.expect("the lift is recorded");
        assert_eq!(
            (lifted.at, lifted.by, lifted.reason.as_str()),
            (at, lifter, "cleared")
        );
        assert_eq!(read.reason, "why");
        // blocked again: a new row, the old one kept
        let later = at + SignedDuration::from_secs(10);
        assert!(
            store
                .block(&new_block(&alice, later, "back"))
                .await
                .unwrap()
        );
        assert!(store.is_blocked(&alice).await.unwrap());
        let rows = store
            .list()
            .await
            .unwrap()
            .into_iter()
            .filter(|b| b.person == alice)
            .count();
        assert_eq!(rows, 2);
    })
    .await;
}

/// The list is the newest first, standing and lifted together.
pub async fn the_list_is_newest_first<S: PersonBlocks>(store: S) {
    within(async {
        let (a, b, c) = (person(), person(), person());
        let first = new_block(&a, t0(), "a");
        let second = new_block(&b, t0() + SignedDuration::from_secs(5), "b");
        let third = new_block(&c, t0() + SignedDuration::from_secs(9), "c");
        for block in [&first, &second, &third] {
            assert!(store.block(block).await.unwrap());
        }
        assert!(
            store
                .lift(
                    &b,
                    &operator(),
                    t0() + SignedDuration::from_secs(20),
                    "done"
                )
                .await
                .unwrap()
        );
        let mine: Vec<BlockId> = store
            .list()
            .await
            .unwrap()
            .iter()
            .map(|b| b.id)
            .filter(|id| [first.id, second.id, third.id].contains(id))
            .collect();
        assert_eq!(mine, [third.id, second.id, first.id]);
    })
    .await;
}

/// `blocks_of` holds one person's blocks only, newest first, and `covers` is the half-open time the person
/// was stopped: the instant of the block is inside, the instant of the lift is not, a standing block has no end.
pub async fn blocks_of_one_person_say_when_they_were_stopped<S: PersonBlocks>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        assert!(store.blocks_of(&alice).await.unwrap().is_empty());
        let at = |s: i64| t0() + SignedDuration::from_secs(s);
        assert!(store.block(&new_block(&alice, at(10), "x")).await.unwrap());
        assert!(
            store
                .lift(&alice, &operator(), at(20), "lifted")
                .await
                .unwrap()
        );
        assert!(store.block(&new_block(&alice, at(30), "y")).await.unwrap());
        assert!(store.block(&new_block(&bob, at(5), "z")).await.unwrap());
        let mine = store.blocks_of(&alice).await.unwrap();
        assert_eq!(mine.len(), 2);
        assert!(mine.iter().all(|b| b.person == alice));
        assert_eq!(mine[0].blocked_at, at(30));
        assert!(mine[0].lifted.is_none());
        assert_eq!(mine[1].blocked_at, at(10));
        assert!(!mine[1].covers(at(9)));
        assert!(mine[1].covers(at(10)));
        assert!(mine[1].covers(at(19)));
        assert!(!mine[1].covers(at(20)));
        assert!(!mine[0].covers(at(29)));
        assert!(mine[0].covers(at(30)));
        assert!(mine[0].covers(at(10_000)));
    })
    .await;
}

/// Erasing a person deletes every block that names them, standing or lifted, leaves the others', and is
/// idempotent.
pub async fn erase_person_removes_every_block_of_that_person<S: PersonBlocks>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        assert!(store.block(&new_block(&alice, t0(), "x")).await.unwrap());
        assert!(
            store
                .lift(&alice, &operator(), t0(), "lifted")
                .await
                .unwrap()
        );
        assert!(
            store
                .block(&new_block(&alice, t0() + SignedDuration::from_secs(1), "y"))
                .await
                .unwrap()
        );
        assert!(store.block(&new_block(&bob, t0(), "z")).await.unwrap());
        assert_eq!(store.erase_person(&alice).await.unwrap(), 2);
        assert_eq!(store.erase_person(&alice).await.unwrap(), 0);
        assert!(!store.is_blocked(&alice).await.unwrap());
        assert!(store.is_blocked(&bob).await.unwrap());
        assert!(
            store
                .list()
                .await
                .unwrap()
                .iter()
                .all(|b| b.person != alice)
        );
    })
    .await;
}

/// No `Debug` shows a person or a reason.
pub async fn nothing_printed_names_the_person_or_the_reason<S: PersonBlocks>(store: S) {
    within(async {
        let alice = UserId::new(&format!("{SENTINEL}@example.test"));
        let new = new_block(&alice, t0(), SENTINEL);
        assert!(!format!("{new:?}").contains(SENTINEL));
        assert!(store.block(&new).await.unwrap());
        let listed = format!("{:?}", store.list().await.unwrap());
        assert!(!listed.contains(SENTINEL));
    })
    .await;
}
