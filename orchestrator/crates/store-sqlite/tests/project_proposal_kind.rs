//! Migration `0048_project_proposal.sql`: SQLite cannot alter a CHECK constraint, so the migration rebuilds
//! `events` to take the kind `project_proposal`. A store opened on a fresh file runs every migration; the kind is
//! accepted, the idempotency key is unique again, and a kind of no meaning is still refused. Needs no server.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_store_sqlite::SqliteStore;
use rusqlite::Connection;

#[tokio::test]
async fn the_kind_project_proposal_is_logged() {
    let path = std::env::temp_dir().join(format!(
        "orch-project-proposal-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let store = SqliteStore::open(&path).unwrap();
    store.migrate().await.unwrap();
    drop(store);
    let conn = Connection::open(&path).unwrap();
    conn.execute(
        "INSERT INTO threads (id, owner, title, agent_id, state, version, rail_rank, created_at, \
         updated_at) VALUES ('t', 'o', 'ti', 'a', 'blocked', 1, 'a', 1, 1)",
        [],
    )
    .unwrap();
    let insert = |seq: i64, kind: &str, key: Option<&str>| {
        conn.execute(
            "INSERT INTO events (thread_id, seq, at, kind, actor, data, idempotency_key) \
             VALUES ('t', ?1, 1, ?2, '{}', '{}', ?3)",
            rusqlite::params![seq, kind, key],
        )
    };
    insert(1, "project_proposal", Some("project-proposal:x")).unwrap();
    insert(2, "comment_changed", None).unwrap();
    assert!(insert(3, "project_lunch", None).is_err());
    assert!(
        insert(4, "project_proposal", Some("project-proposal:x")).is_err(),
        "the idempotency key is unique"
    );
    drop(conn);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("db-wal"));
    let _ = std::fs::remove_file(path.with_extension("db-shm"));
}
