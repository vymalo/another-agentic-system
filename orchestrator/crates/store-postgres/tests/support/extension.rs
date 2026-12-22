//! Where the tests' `btree_gin` lives. Migration 0045 names no schema, so the first test to migrate
//! would put it in its own schema, and the sweep of that schema (`CASCADE`, an hour later) would
//! take it, and the indexes on its operator class in every other schema of the database.

use orch_store_postgres::sql::{Client, query_scalar, raw_sql};

/// Puts `btree_gin` in `public`, and moves it there from a test schema an earlier run left it in.
/// Call it before a schema is migrated or swept.
pub async fn keep_btree_gin_in_public(conn: &Client) {
    let at: Option<String> = query_scalar(
        "SELECT n.nspname::text FROM pg_extension e \
         JOIN pg_namespace n ON n.oid = e.extnamespace WHERE e.extname = 'btree_gin'",
    )
    .fetch_optional(conn)
    .await
    .expect("where btree_gin is");
    if at.as_deref() == Some("public") {
        return;
    }
    // One transaction (the simple protocol's), under the lock migration 0045 takes to make it.
    raw_sql(
        "SELECT pg_advisory_xact_lock(0x6578_7462, 0); \
         CREATE EXTENSION IF NOT EXISTS btree_gin WITH SCHEMA public; \
         DO $$ BEGIN \
           IF EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'btree_gin' \
                      AND extnamespace::regnamespace::text ~ '^t_[0-9]+_') THEN \
             ALTER EXTENSION btree_gin SET SCHEMA public; \
           END IF; \
         END $$",
        conn,
    )
    .await
    .expect("btree_gin in public");
}
