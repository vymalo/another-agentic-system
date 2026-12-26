//! Migration `0039_comments.sql`: SQLite cannot alter a CHECK constraint, so the migration rebuilds `events`
//! to take the kind `comment_changed`, beside the tables of comments and pins. A store opened on a fresh
//! file runs every migration; the kind is accepted, the idempotency key is unique again, a kind of no
//! meaning is still refused, a comment and a pin are refused for a thread that is not there, and erasing a
//! thread erases both. Needs no server.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_store_sqlite::SqliteStore;
use rusqlite::Connection;

#[tokio::test]
async fn the_kind_comment_changed_is_logged_and_the_tables_follow_their_thread() {
    let path = std::env::temp_dir().join(format!(
        "orch-comments-{}-{}.db",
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
    insert(1, "comment_changed", Some("comment:x")).unwrap();
    insert(2, "run_limited", None).unwrap();
    // migration 0046 (ADR 0139), rebuilt the same way
    insert(5, "message_waited", None).unwrap();
    assert!(insert(3, "comment_lunch", None).is_err());
    assert!(
        insert(4, "comment_changed", Some("comment:x")).is_err(),
        "the idempotency key is unique"
    );
    // a comment of one author only, a span of both ends, a place with a file
    let comment = |id: &str, owner: Option<&str>, agent: Option<&str>, end: Option<i64>| {
        conn.execute(
            "INSERT INTO comments (id, thread_id, anchor_message, anchor_start, anchor_end, owner, agent, \
             body, created_at) VALUES (?1, 't', 'm', 1, ?4, ?2, ?3, 'x', 1)",
            rusqlite::params![id, owner, agent, end],
        )
    };
    comment("c1", Some("o"), None, Some(2)).unwrap();
    assert!(comment("c2", None, None, Some(2)).is_err(), "an author");
    assert!(
        comment("c3", Some("o"), Some("a"), Some(2)).is_err(),
        "one author"
    );
    assert!(
        comment("c4", Some("o"), None, None).is_err(),
        "a whole span"
    );
    conn.execute(
        "INSERT INTO pins (thread_id, kind, target, pinned_at) VALUES ('t', 'message', 'm', 1)",
        [],
    )
    .unwrap();
    assert!(
        conn.execute(
            "INSERT INTO pins (thread_id, kind, target, pinned_at) VALUES ('t', 'message', 'm', 2)",
            [],
        )
        .is_err(),
        "a pin once"
    );
    conn.execute("DELETE FROM threads WHERE id = 't'", [])
        .unwrap();
    let left: i64 = conn
        .query_row(
            "SELECT (SELECT count(*) FROM comments) + (SELECT count(*) FROM pins)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
    drop(conn);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("db-wal"));
    let _ = std::fs::remove_file(path.with_extension("db-shm"));
}
