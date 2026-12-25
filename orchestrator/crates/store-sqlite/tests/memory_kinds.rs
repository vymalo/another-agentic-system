//! Migration `0046_memory_events.sql`: SQLite cannot alter a CHECK constraint, so the migration rebuilds `events` to
//! take the kinds `memory_switched` and `memory_noted`. A store opened on a fresh file runs every migration; both kinds
//! are accepted, the idempotency key is unique again and a kind of no meaning is still refused. Needs no server.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_store_sqlite::SqliteStore;
use rusqlite::Connection;

#[tokio::test]
async fn the_memory_kinds_are_logged_and_the_table_keeps_its_rules() {
    let path = std::env::temp_dir().join(format!(
        "orch-memory-{}-{}.db",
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
    conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
    conn.execute(
        "INSERT INTO threads (id, owner, title, agent_id, state, version, rail_rank, created_at, \
         updated_at) VALUES ('t', 'o', 'ti', 'a', 'done', 1, 'a', 1, 1)",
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
    insert(1, "memory_switched", None).unwrap();
    insert(2, "memory_noted", Some("memory:saved:m-1")).unwrap();
    insert(3, "comment_changed", None).unwrap();
    assert!(insert(4, "memory_lost", None).is_err());
    assert!(
        insert(5, "memory_noted", Some("memory:saved:m-1")).is_err(),
        "the idempotency key is unique"
    );
    drop(conn);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("db-wal"));
    let _ = std::fs::remove_file(path.with_extension("db-shm"));
}
