//! `PgProjects` against a real Postgres (ADR 0139): the conformance cases of the `ProjectStore` port, and
//! that a delete leaves no row. Skipped unless `ORCH_TEST_DATABASE_URL` is set.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use orch_ports::testkit::project_store as kit;
use orch_store_postgres::sql::query_scalar;
use orch_store_postgres::{PgPool, PgProjects};
use support::TestDb;

async fn fresh() -> Option<(PgProjects, PgPool)> {
    let db = TestDb::new().await?;
    drop(db.store().await);
    let options = support::named(db.options(), "orch-projects-test");
    let pool = PgPool::with_wait(options, 8, Duration::from_secs(3)).expect("build pool");
    Some((PgProjects::from_pool(pool.clone()), pool))
}

macro_rules! case {
    ($($name:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $name() {
                let Some((store, _)) = fresh().await else {
                    eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
                    return;
                };
                kit::$name(store).await;
            }
        )*
    };
}

case!(a_project_reads_back_whole a_refused_change_keeps_nothing a_person_has_the_projects_they_are_in
    a_digest_finds_its_project a_deleted_project_is_gone one_of_many_takes_an_invitation
    an_erase_leaves_no_row_of_the_person);

/// Nothing of a deleted project is left in any table.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_delete_leaves_no_row_behind() {
    let Some((store, pool)) = fresh().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
        return;
    };
    kit::a_deleted_project_is_gone(store).await;
    for (table, left) in [
        ("projects", 1_i64),
        ("project_people", 1),
        ("project_invitations", 0),
    ] {
        let rows: i64 = query_scalar(format!("SELECT count(*) FROM {table}"))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(rows, left, "{table}");
    }
}
