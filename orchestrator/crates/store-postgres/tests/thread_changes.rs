//! What only Postgres can get wrong in `ThreadStore::thread_changes`: two transactions open at once, a
//! writer that is not this build, marks past their age, and a database that was copied from another.
//! Skipped unless `ORCH_TEST_DATABASE_URL` is set.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use jiff::Timestamp;
use orch_core::{AgentId, AgentTarget, ThreadId, ThreadState, UserId};
use orch_ports::{Commit, NewThreadRecord, ThreadChangeCursor, ThreadStore};
use orch_store_postgres::PgStore;
use orch_store_postgres::sql::{query, query_scalar};
use support::TestDb;
use uuid::Uuid;

fn ana() -> UserId {
    UserId::new("ana@example.test")
}

fn id(n: u128) -> ThreadId {
    ThreadId(Uuid::from_u128(
        0x0190_0000_0000_7000_8000_0000_0000_0000 + n,
    ))
}

fn now() -> Timestamp {
    Timestamp::now()
}

async fn make(store: &PgStore, n: u128) {
    let new = NewThreadRecord {
        id: id(n),
        owner: ana(),
        title: format!("thread {n}"),
        description: None,
        target: AgentTarget {
            agent_id: AgentId::new("coder"),
            release: None,
        },
        context_id: None,
        rail_parent: None,
        child_of: None,
        temporary: false,
        main: false,
        hook: None,
        now: now(),
    };
    let first = Commit {
        new_state: ThreadState::Done,
        job: None,
        events: Vec::new(),
        outbox: Vec::new(),
        binding: None,
        now: now(),
        lease: None,
        watches: Vec::new(),
        timers: Vec::new(),
        inbox: None,
        finishes_outbox: None,
        title: None,
        description: None,
        sharing: None,
        skip_unsent_delegates: false,
    };
    store.create_thread(new, first).await.unwrap();
}

/// The changed and the removed threads after `cursor`, and the next cursor.
async fn after(
    store: &PgStore,
    cursor: &ThreadChangeCursor,
) -> (Vec<ThreadId>, Vec<ThreadId>, ThreadChangeCursor) {
    let page = store
        .thread_changes(&ana(), Some(cursor), 100, true, now())
        .await
        .unwrap();
    assert!(!page.reset && !page.more);
    (
        page.changed.iter().map(|t| t.id).collect(),
        page.removed,
        page.cursor,
    )
}

/// A cursor past everything written so far, whatever else runs on the server.
async fn caught_up(store: &PgStore) -> ThreadChangeCursor {
    let start = store
        .thread_changes(&ana(), None, 100, true, now())
        .await
        .unwrap();
    let mut cursor = start.cursor;
    for _ in 0..400 {
        let (changed, removed, next) = after(store, &cursor).await;
        cursor = next;
        if changed.is_empty() && removed.is_empty() {
            return cursor;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("the changes never came to rest");
}

/// The transaction that takes its number first commits last. A client that reads in between is told of it by
/// its next read: with a time or a sequence for a mark it never would be.
#[tokio::test]
async fn a_change_that_commits_late_is_not_missed() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = db.store().await;
    make(&store, 1).await;
    make(&store, 2).await;
    let cursor = caught_up(&store).await;

    let mut slow = store.pool().begin().await.unwrap();
    query("UPDATE threads SET version = version + 1 WHERE id = $1")
        .bind(id(1).0)
        .execute(&mut *slow)
        .await
        .unwrap();
    make(&store, 3).await;
    let (changed, _, cursor) = after(&store, &cursor).await;
    assert_eq!(changed, [id(3)]);
    slow.commit().await.unwrap();

    let (changed, _, _) = after(&store, &cursor).await;
    assert!(changed.contains(&id(1)), "{changed:?}");
}

/// A build without this feature writes the thread and erases it with its own statements, during a rollout.
#[tokio::test]
async fn a_writer_that_knows_nothing_of_the_marks_leaves_them() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = db.store().await;
    make(&store, 1).await;
    make(&store, 2).await;
    let cursor = caught_up(&store).await;
    query("UPDATE threads SET title = 'x', version = version + 1 WHERE id = $1")
        .bind(id(1).0)
        .execute(store.pool())
        .await
        .unwrap();
    query("DELETE FROM threads WHERE id = $1")
        .bind(id(2).0)
        .execute(store.pool())
        .await
        .unwrap();
    // the index and the ledger write the row too, and nobody sees that
    let (changed, removed, _) = after(&store, &cursor).await;
    assert_eq!((changed, removed), (vec![id(1)], vec![id(2)]));

    let cursor = caught_up(&store).await;
    query("UPDATE threads SET usage_through = 7, search_through = 7")
        .execute(store.pool())
        .await
        .unwrap();
    assert_eq!(after(&store, &cursor).await.0, []);
}

/// A delete takes away the marks no cursor can ask for, and leaves the rest.
#[tokio::test]
async fn old_marks_go_with_the_next_delete() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = db.store().await;
    for n in 1..=3 {
        make(&store, n).await;
    }
    store
        .delete_threads(&ana(), &[(id(1), 1), (id(2), 1)], now())
        .await
        .unwrap();
    query(
        "UPDATE thread_removals SET removed_at = now() - interval '92 days' WHERE thread_id = $1",
    )
    .bind(id(1).0)
    .execute(store.pool())
    .await
    .unwrap();
    store
        .delete_threads(&ana(), &[(id(3), 1)], now())
        .await
        .unwrap();
    let mut left: Vec<Uuid> = query_scalar("SELECT thread_id FROM thread_removals")
        .fetch_all(store.pool())
        .await
        .unwrap();
    left.sort_unstable();
    assert_eq!(left, [id(2).0, id(3).0]);
}

/// A dump carries the marks of the cluster it was made on, which may be far ahead of this one's: they are not
/// told again with every answer.
#[tokio::test]
async fn marks_of_another_cluster_are_not_told() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = db.store().await;
    make(&store, 1).await;
    // the update of `changed_in` alone fires no trigger, as a restore that loads rows first does not
    query("UPDATE threads SET changed_in = 4000000000000000000")
        .execute(store.pool())
        .await
        .unwrap();
    let cursor = caught_up(&store).await;
    assert_eq!(after(&store, &cursor).await.0, []);
    query("UPDATE threads SET version = version + 1")
        .execute(store.pool())
        .await
        .unwrap();
    assert_eq!(after(&store, &cursor).await.0, [id(1)]);
}
