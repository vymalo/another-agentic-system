//! `0033_thread_idle.sql` rebuilds `threads` to let its state CHECK take `idle` (ADR 0074, amended
//! 2026-12-15): SQLite cannot alter a CHECK. The rows of `threads` and of the tables that point at
//! it must survive, the foreign keys must hold, the indexes must come back, and `idle` must be
//! the only new state. Needs no server.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use rusqlite::Connection;

const THE_MIGRATION: &str = "0033_thread_idle.sql";

/// A database with every migration before the one under test, holding a thread and a fork of it,
/// an event and an outbox row, then the migration.
fn upgraded() -> Connection {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".sql"))
        .collect();
    names.sort();
    let conn = Connection::open_in_memory().unwrap();
    // The runner turns the foreign keys off around a migration, as the rebuild needs.
    conn.pragma_update(None, "foreign_keys", false).unwrap();
    for name in names.iter().filter(|n| n.as_str() < THE_MIGRATION) {
        let sql = std::fs::read_to_string(format!("{dir}/{name}")).unwrap();
        conn.execute_batch(&sql)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    conn.execute(
        "INSERT INTO threads (id, owner, title, agent_id, state, version, rail_rank, created_at, \
         updated_at, temporary) VALUES ('t', 'o', 'ti', 'a', 'done', 1, 'a', 1, 1, 1)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO threads (id, owner, title, agent_id, state, version, rail_rank, created_at, \
         updated_at, forked_from, forked_at, fork_kind) \
         VALUES ('f', 'o', 'fork', 'a', 'blocked', 1, 'b', 1, 1, 't', 1, 'fork')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO events (thread_id, seq, at, kind, actor, data) \
         VALUES ('t', 1, 1, 'thread_described', '{}', '{}')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO outbox (id, ord, thread_id, owner, kind, payload, status, attempts, \
         next_attempt_at, created_at, updated_at) \
         VALUES ('x', 1, 't', 'o', 'description', '{}', 'delivered', 1, 1, 1, 1)",
        [],
    )
    .unwrap();
    conn.execute_batch(&std::fs::read_to_string(format!("{dir}/{THE_MIGRATION}")).unwrap())
        .unwrap();
    conn
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
        row.get(0)
    })
    .unwrap()
}

#[test]
fn the_rebuild_keeps_every_row_and_every_foreign_key() {
    let conn = upgraded();
    assert_eq!(count(&conn, "threads"), 2);
    assert_eq!(count(&conn, "events"), 1);
    assert_eq!(count(&conn, "outbox"), 1);
    let (state, temporary, forked_from): (String, i64, Option<String>) = conn
        .query_row(
            "SELECT state, temporary, forked_from FROM threads WHERE id = 't'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!((state.as_str(), temporary, forked_from), ("done", 1, None));
    let fork_of: Option<String> = conn
        .query_row("SELECT forked_from FROM threads WHERE id = 'f'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fork_of.as_deref(), Some("t"));
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    let violations: i64 = conn
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(violations, 0);
}

#[test]
fn the_indexes_come_back() {
    let conn = upgraded();
    let indexes: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'index' AND tbl_name = 'threads'")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for wanted in [
        "threads_owner_id",
        "threads_forked_from",
        "threads_share_nonce",
        "threads_rail",
        "threads_rail_parent",
        "threads_child",
        "threads_child_of",
        "threads_temporary_idle",
    ] {
        assert!(
            indexes.iter().any(|name| name == wanted),
            "{wanted} is missing: {indexes:?}"
        );
    }
}

#[test]
fn idle_is_a_state_and_a_made_up_one_is_not() {
    let conn = upgraded();
    let set = |state: &str| conn.execute("UPDATE threads SET state = ?1 WHERE id = 't'", [state]);
    for state in [
        "queued",
        "working",
        "verifying",
        "blocked",
        "idle",
        "done",
        "failed",
        "cancelled",
    ] {
        assert_eq!(set(state).unwrap(), 1, "{state}");
    }
    assert!(set("resting").is_err());
}
