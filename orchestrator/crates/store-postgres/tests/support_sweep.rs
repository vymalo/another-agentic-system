//! The test support itself: every test schema of a database shares one `btree_gin` (migration 0045),
//! so the sweep of an old schema must never take it away. Each test has a database of its own. Set
//! `ORCH_TEST_DATABASE_URL` to run them.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_store_postgres::PgStore;
use orch_store_postgres::sql::{Client, query_scalar, raw_sql};
use support::{TestDb, connect};

/// The schema `btree_gin` is in.
async fn extension_schema(conn: &Client) -> String {
    query_scalar(
        "SELECT n.nspname::text FROM pg_extension e \
         JOIN pg_namespace n ON n.oid = e.extnamespace WHERE e.extname = 'btree_gin'",
    )
    .fetch_one(conn)
    .await
    .expect("the extension")
}

/// Whether `schema` has the index that needs the extension's operator class.
async fn has_index(conn: &Client, schema: &str) -> bool {
    query_scalar(format!(
        "SELECT to_regclass('\"{schema}\".message_terms_owner_terms') IS NOT NULL"
    ))
    .fetch_one(conn)
    .await
    .expect("to_regclass")
}

#[tokio::test]
async fn the_sweep_of_a_stale_schema_leaves_the_indexes_of_the_others() {
    let Some(db) = TestDb::isolated_database().await else {
        return;
    };
    let conn = connect(&db.direct_url).await;
    // What an earlier run left: an old schema that holds the extension, and a schema still in use.
    raw_sql(
        "CREATE SCHEMA t_1_stale; CREATE SCHEMA live; \
         CREATE EXTENSION btree_gin WITH SCHEMA t_1_stale",
        &conn,
    )
    .await
    .unwrap();
    let separator = if db.direct_url.contains('?') {
        '&'
    } else {
        '?'
    };
    let live = format!(
        "{}{separator}options=-c%20search_path%3Dlive",
        db.direct_url
    );
    PgStore::migrate_direct(&live).await.expect("migrate");
    assert!(has_index(&conn, "live").await);

    // the next test starts, and sweeps
    TestDb::in_schema_of(db.direct_url.clone()).await;

    assert!(has_index(&conn, "live").await, "the sweep took the index");
    assert_eq!(extension_schema(&conn).await, "public");
    let stale: bool = query_scalar("SELECT to_regnamespace('t_1_stale') IS NOT NULL")
        .fetch_one(&conn)
        .await
        .unwrap();
    assert!(!stale, "the stale schema is swept all the same");
}

#[tokio::test]
async fn the_first_schema_to_migrate_does_not_take_the_extension() {
    let Some(db) = TestDb::isolated_database().await else {
        return;
    };
    let first = TestDb::in_schema_of(db.direct_url.clone()).await;
    first.store().await;

    let conn = connect(&db.direct_url).await;
    assert!(has_index(&conn, &first.schema).await);
    assert_eq!(extension_schema(&conn).await, "public");
}
