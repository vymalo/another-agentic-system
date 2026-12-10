//! An upgrade to the event kinds of `approvals/v1` (ADR 0135): SQLite cannot alter a CHECK
//! constraint, so `0013_tool_approvals.sql` rebuilds `events`. A database that already holds a log
//! keeps every row, `message_terms` (which points at `events`) still holds, the index comes back, the
//! kinds of `questions/v1` stay, and the two new kinds are accepted, where the schema before it
//! refused them (an embedded orchestrator could not log an approval: the commit of a paused run
//! failed). Needs no server.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use rusqlite::Connection;

/// Every migration before the one under test, in order.
const BEFORE: &[(&str, &str)] = &[
    ("0001", include_str!("../migrations/0001_init.sql")),
    (
        "0002",
        include_str!("../migrations/0002_usage_and_search.sql"),
    ),
    ("0003", include_str!("../migrations/0003_user_prompts.sql")),
    ("0004", include_str!("../migrations/0004_thread_pick.sql")),
    (
        "0005",
        include_str!("../migrations/0005_user_tool_servers.sql"),
    ),
    (
        "0006",
        include_str!("../migrations/0006_user_tool_oauth_pending.sql"),
    ),
    (
        "0007",
        include_str!("../migrations/0007_user_team_presets.sql"),
    ),
    (
        "0008",
        include_str!("../migrations/0008_user_tool_server_last4.sql"),
    ),
    (
        "0009",
        include_str!("../migrations/0009_outbox_refunded.sql"),
    ),
    (
        "0010",
        include_str!("../migrations/0010_thread_suggestions.sql"),
    ),
    (
        "0011",
        include_str!("../migrations/0011_usage_client_kind.sql"),
    ),
    ("0012", include_str!("../migrations/0012_questions.sql")),
];

/// A database at version 12 with one thread, one event and one message term.
fn at_twelve() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    // The runner turns the foreign keys off around a migration, as the rebuild needs.
    conn.pragma_update(None, "foreign_keys", false).unwrap();
    for (name, sql) in BEFORE {
        conn.execute_batch(sql)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    conn.execute(
        "INSERT INTO threads (id, owner, title, agent_id, state, version, rail_rank, created_at, \
         updated_at) VALUES ('t', 'o', 'ti', 'a', 'blocked', 1, 'a', 1, 1)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO events (thread_id, seq, at, kind, actor, data, idempotency_key) \
         VALUES ('t', 1, 1, 'user_message', '{}', '{}', 'k1')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO message_terms (thread_id, seq, owner, key) VALUES ('t', 1, 'o', 'word')",
        [],
    )
    .unwrap();
    conn
}

fn insert(conn: &Connection, seq: i64, kind: &str) -> rusqlite::Result<usize> {
    conn.execute(
        "INSERT INTO events (thread_id, seq, at, kind, actor, data) VALUES ('t', ?1, 1, ?2, '{}', '{}')",
        rusqlite::params![seq, kind],
    )
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
        row.get(0)
    })
    .unwrap()
}

#[test]
fn before_0013_a_tool_approval_cannot_be_logged() {
    let conn = at_twelve();
    assert!(insert(&conn, 2, "tool_approval_asked").is_err());
    assert!(insert(&conn, 2, "tool_approval_answered").is_err());
}

#[test]
fn migration_0013_takes_the_kinds_of_approvals_v1_and_keeps_the_log() {
    let conn = at_twelve();
    conn.execute_batch(include_str!("../migrations/0013_tool_approvals.sql"))
        .unwrap();
    // Every row survives the rebuild.
    assert_eq!(count(&conn, "threads"), 1);
    assert_eq!(count(&conn, "events"), 1);
    assert_eq!(count(&conn, "message_terms"), 1);
    // `message_terms` still points at `events`, and deleting the thread still cascades.
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    let violations: i64 = conn
        .prepare("PRAGMA foreign_key_check")
        .unwrap()
        .query_map([], |_| Ok(()))
        .unwrap()
        .count()
        .try_into()
        .unwrap();
    assert_eq!(violations, 0);
    // The index the rebuild dropped is back, and still unique.
    assert!(
        conn.execute(
            "INSERT INTO events (thread_id, seq, at, kind, actor, data, idempotency_key) \
             VALUES ('t', 9, 1, 'user_message', '{}', '{}', 'k1')",
            [],
        )
        .is_err(),
        "the idempotency key is unique again"
    );
    // The two new kinds are accepted; a kind of no meaning is still refused.
    insert(&conn, 2, "tool_approval_asked").unwrap();
    insert(&conn, 3, "tool_approval_answered").unwrap();
    // the kinds of the migration before it stay
    insert(&conn, 4, "questions_asked").unwrap();
    insert(&conn, 5, "questions_answered").unwrap();
    assert!(insert(&conn, 6, "tool_approval_maybe").is_err());
    conn.execute("DELETE FROM threads WHERE id = 't'", [])
        .unwrap();
    assert_eq!(count(&conn, "events"), 0);
    assert_eq!(count(&conn, "message_terms"), 0);
}
