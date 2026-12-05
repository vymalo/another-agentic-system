//! `ScheduleStore` on `PgStore` against a real Postgres (issue #414): the conformance suite. Like the
//! team presets' suite it **cannot skip**: it is the evidence that the owner predicate is in the query.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_store_postgres::PgStore;
use support::TestDb;

async fn make_store() -> Option<PgStore> {
    let db = TestDb::new().await.expect(
        "ORCH_TEST_DATABASE_URL is unset: the schedule conformance suite cannot skip, so it fails here",
    );
    Some(db.store().await)
}

orch_ports::schedule_store_conformance!(make_store);
