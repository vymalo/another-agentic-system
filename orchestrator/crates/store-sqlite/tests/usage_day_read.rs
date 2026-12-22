//! A row's day is read as the Postgres store reads it (`UsageDay::read`): a day that is missing, outside
//! the row's month or not a day is the month's first day, so the days of a month add up to the month.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::{ThreadId, UserId};
use orch_ports::UsageLedger;
use orch_store_sqlite::SqliteStore;
use rusqlite::Connection;

#[tokio::test]
async fn a_day_that_is_not_one_of_the_rows_month_reads_as_its_first_day() {
    let path = std::env::temp_dir().join(format!(
        "orch-usage-day-{}-{}.db",
        std::process::id(),
        uuid::Uuid::now_v7()
    ));
    let store = SqliteStore::open(&path).unwrap();
    store.migrate().await.unwrap();
    let thread = ThreadId(uuid::Uuid::from_u128(7));
    let conn = Connection::open(&path).unwrap();
    let insert = |task: &str, day: Option<&str>| {
        conn.execute(
            "INSERT INTO usage_tasks (owner, thread_id, agent, task, month, source, seq) \
             VALUES ('o', ?1, 'a', ?2, '2026-02', 'total', 1)",
            rusqlite::params![thread.0.to_string(), task],
        )
        .unwrap();
        if let Some(day) = day {
            conn.execute(
                "UPDATE usage_tasks SET day = ?1 WHERE task = ?2",
                [day, task],
            )
            .unwrap();
        }
    };
    insert("t1-default", None);
    insert("t2-outside", Some("2026-03-05"));
    insert("t3-no-such-day", Some("2026-02-30"));
    insert("t4-inside", Some("2026-02-17"));
    drop(conn);

    let rows = store.thread_rows(&UserId::new("o"), thread).await.unwrap();
    let days: Vec<String> = rows.iter().map(|r| r.day.to_string()).collect();
    assert_eq!(
        days,
        ["2026-02-01", "2026-02-01", "2026-02-01", "2026-02-17"]
    );
}
