//! The statement timeout every transaction sets (ANR-845, `database.statementTimeoutMs`): a
//! statement the planner or a lock makes misbehave is canceled by the server (`57014`) and its
//! pooled connection comes back, instead of holding the pool. Skipped unless
//! `ORCH_TEST_DATABASE_URL` is set; each test runs in its own schema.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::Duration;

use orch_store_postgres::PgPool;
use orch_store_postgres::sql::query;
use support::TestDb;

#[tokio::test]
async fn a_statement_past_the_timeout_is_canceled_and_its_connection_comes_back() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL unset");
        return;
    };
    // A pool of one connection, so that the second transaction below can only run if the first
    // connection went back.
    let pool = PgPool::with_statement_timeout(db.options(), 1, Some(Duration::from_millis(250)))
        .expect("a pool");

    // Through the request path: a transaction of the pool, as every store call opens one.
    let error = {
        let mut tx = pool.begin().await.expect("a transaction");
        query("SELECT pg_sleep(5)")
            .execute(&mut *tx)
            .await
            .expect_err("the server canceled the statement")
    };
    assert_eq!(
        error.code(),
        Some("57014"),
        "not a statement timeout: {error:?}"
    );

    // The connection came back: the one-connection pool serves the next transaction at once.
    let mut tx = pool
        .begin()
        .await
        .expect("the connection came back to the pool");
    query("SELECT 1").execute(&mut *tx).await.expect("a row");
    tx.commit().await.expect("commit");
}

#[tokio::test]
async fn a_pool_with_no_timeout_lets_a_slow_statement_finish() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL unset");
        return;
    };
    let pool = PgPool::with_statement_timeout(db.options(), 1, None).expect("a pool");
    let mut tx = pool.begin().await.expect("a transaction");
    // 300 ms, past the 250 ms the first test sets and short enough for a test: it finishes.
    query("SELECT pg_sleep(0.3)")
        .execute(&mut *tx)
        .await
        .expect("no bound, no cancel");
    tx.commit().await.expect("commit");
}
