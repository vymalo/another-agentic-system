//! The owner-key move and its revert (ANR-1524): `orch_owner_move()` / `orch_owner_revert()`
//! (migration `0042`), over every relation with an `owner` column, through `owner_sub_map`.
//! Skipped unless `ORCH_TEST_DATABASE_URL` is set; each test runs in its own schema.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod support;

use orch_core::Classify as _;
use orch_store_postgres::PgStore;
use orch_store_postgres::sql::{query, query_scalar};
use support::TestDb;

/// The rows `relation` moved in `moved`, or 0 when it is not in the answer.
fn moved(moved: &[orch_store_postgres::OwnerMove], relation: &str) -> i64 {
    moved
        .iter()
        .find(|m| m.relation == relation)
        .map_or(0, |m| m.moved)
}

#[tokio::test]
async fn the_move_takes_every_mapped_owner_and_the_revert_brings_it_back() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL unset");
        return;
    };
    PgStore::migrate_direct(&db.pinned_direct_url())
        .await
        .expect("migrate");
    let pool = db.pool("owner-move", 1).await;
    let store = PgStore::from_pool(pool.clone());

    query("INSERT INTO owner_sub_map (email, sub) VALUES ('alice@example.com', 'sub-alice')")
        .execute(&pool)
        .await
        .expect("the map");
    for (owner, task) in [("alice@example.com", "m1"), ("bob@example.com", "m2")] {
        query(
            "INSERT INTO usage_tasks (owner, agent, task, month, source, seq) \
             VALUES ($1, 'a', $2, '2026-11', 'calls', 1)",
        )
        .bind(owner)
        .bind(task)
        .execute(&pool)
        .await
        .expect("a usage task");
    }

    // The move takes the mapped owner and leaves the one the map does not hold.
    let first = store.owner_move().await.expect("the move");
    assert_eq!(moved(&first, "usage_tasks"), 1);
    let owners: Vec<String> = query("SELECT owner FROM usage_tasks ORDER BY owner")
        .fetch_all(&pool)
        .await
        .expect("the rows")
        .iter()
        .map(|row| row.get(0))
        .collect();
    assert_eq!(owners, ["bob@example.com", "sub-alice"]);

    // A second run moves nothing: the owners are no longer e-mails.
    let second = store.owner_move().await.expect("the second move");
    assert_eq!(moved(&second, "usage_tasks"), 0);
    assert!(second.iter().all(|m| m.moved == 0));

    // The revert reads the map the other way.
    let back = store.owner_revert().await.expect("the revert");
    assert_eq!(moved(&back, "usage_tasks"), 1);
    let owner: String = query_scalar("SELECT owner FROM usage_tasks WHERE task = 'm1'")
        .fetch_one(&pool)
        .await
        .expect("the row");
    assert_eq!(owner, "alice@example.com");
}

#[tokio::test]
async fn a_sub_with_two_e_mails_makes_the_revert_refuse() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL unset");
        return;
    };
    PgStore::migrate_direct(&db.pinned_direct_url())
        .await
        .expect("migrate");
    let pool = db.pool("owner-revert", 1).await;
    let store = PgStore::from_pool(pool.clone());

    query(
        "INSERT INTO owner_sub_map (email, sub) VALUES \
         ('alice@example.com', 'sub-alice'), ('alice2@example.com', 'sub-alice')",
    )
    .execute(&pool)
    .await
    .expect("the map");
    query(
        "INSERT INTO usage_tasks (owner, agent, task, month, source, seq) \
         VALUES ('alice@example.com', 'a', 'r1', '2026-11', 'calls', 1)",
    )
    .execute(&pool)
    .await
    .expect("a usage task");

    store.owner_move().await.expect("the move");
    let error = store
        .owner_revert()
        .await
        .expect_err("an ambiguous map cannot be reverted");
    // OR002 is the orchestrator's own internal error class.
    assert_eq!(error.class(), orch_core::ErrorClass::Internal, "{error:?}");
}
