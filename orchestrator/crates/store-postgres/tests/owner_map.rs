//! The owner-key map and its dry run (ANR-1523): `owner_sub_map` and the two read-only functions
//! `orch_owner_report()` and `orch_owner_unmapped()` (migration `0041`). Skipped unless
//! `ORCH_TEST_DATABASE_URL` is set; each test runs in its own schema.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod support;

use orch_store_postgres::PgStore;
use orch_store_postgres::sql::{query, query_scalar};
use support::TestDb;

#[tokio::test]
async fn the_report_counts_every_owner_column_and_names_the_unmapped() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL unset");
        return;
    };
    PgStore::migrate_direct(&db.pinned_direct_url())
        .await
        .expect("migrate");
    let pool = db.pool("owners", 1).await;

    // One mapped owner and one the map does not hold, on the smallest owner table (`usage_tasks`
    // names no thread and has no foreign key).
    query("INSERT INTO owner_sub_map (email, sub) VALUES ('alice@example.com', 'sub-alice')")
        .execute(&pool)
        .await
        .expect("the map");
    for (owner, task) in [("alice@example.com", "t1"), ("bob@example.com", "t2")] {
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

    let store = PgStore::from_pool(pool.clone());
    let report = store.owner_report().await.expect("the report");
    let usage = report
        .relations
        .iter()
        .find(|r| r.relation == "usage_tasks")
        .expect("usage_tasks is reported");
    assert_eq!(usage.total, 2, "both rows are counted");
    assert_eq!(usage.mapped, 1, "alice is mapped");
    assert_eq!(usage.unmapped, 1, "bob is not");
    assert!(!report.is_complete());
    assert_eq!(report.unmapped.len(), 1);
    assert_eq!(report.unmapped[0].owner, "bob@example.com");
    assert_eq!(report.unmapped[0].relation, "usage_tasks");
    assert_eq!(report.unmapped[0].rows, 1);

    // The list is read from the schema, so a table that gains an `owner` column cannot be missed.
    let columns: i64 = query_scalar(
        "SELECT count(*) FROM information_schema.columns \
          WHERE table_schema = current_schema() AND column_name = 'owner' \
            AND table_name <> 'owner_sub_map'",
    )
    .fetch_one(&pool)
    .await
    .expect("the owner columns");
    let reported: i64 = query_scalar("SELECT count(*) FROM orch_owner_report()")
        .fetch_one(&pool)
        .await
        .expect("the report's rows");
    assert_eq!(reported, columns, "every owner column is reported");
}
