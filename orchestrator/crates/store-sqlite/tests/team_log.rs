//! An upgrade to the team log (ADR 0074, slice T1d): SQLite cannot alter a CHECK constraint, so
//! `0016_team_log.sql` rebuilds `events`. A database that already holds a log keeps every row,
//! `message_terms` (which points at `events`) still holds, the index comes back, the kinds before it
//! stay, the ten team kinds are accepted where the schema before it refused them, and the new
//! `team_member_bindings` table goes with its thread. Needs no server.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use rusqlite::Connection;

const TEAM_KINDS: [&str; 10] = [
    "team_formed",
    "team_member_added",
    "team_member_removed",
    "turn_started",
    "turn_finished",
    "handoff_proposed",
    "handoff_decided",
    "fan_in",
    "team_capped",
    "team_checkpoint",
];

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
    (
        "0013",
        include_str!("../migrations/0013_tool_approvals.sql"),
    ),
    (
        "0014",
        include_str!("../migrations/0014_pending_link_target.sql"),
    ),
    ("0015", include_str!("../migrations/0015_notifications.sql")),
];

/// A database at version 15 with one thread, one event and one message term.
fn at_fifteen() -> Connection {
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
fn before_0016_a_team_event_cannot_be_logged() {
    let conn = at_fifteen();
    for (seq, kind) in (2..).zip(TEAM_KINDS) {
        assert!(insert(&conn, seq, kind).is_err(), "{kind}");
    }
}

#[test]
fn migration_0016_takes_the_team_kinds_and_keeps_the_log() {
    let conn = at_fifteen();
    conn.execute_batch(include_str!("../migrations/0016_team_log.sql"))
        .unwrap();
    // Every row survives the rebuild.
    assert_eq!(count(&conn, "threads"), 1);
    assert_eq!(count(&conn, "events"), 1);
    assert_eq!(count(&conn, "message_terms"), 1);
    // `message_terms` still points at `events`, and deleting the thread still cascades.
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    let violations = conn
        .prepare("PRAGMA foreign_key_check")
        .unwrap()
        .query_map([], |_| Ok(()))
        .unwrap()
        .count();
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
    // The ten kinds are accepted; the kinds before them stay; a kind of no meaning is refused.
    for (seq, kind) in (2..).zip(TEAM_KINDS) {
        insert(&conn, seq, kind).unwrap();
    }
    insert(&conn, 20, "tool_approval_asked").unwrap();
    insert(&conn, 21, "questions_answered").unwrap();
    assert!(insert(&conn, 22, "team_lunch").is_err());
    // A binding goes with its thread, and two members of a thread never hold one context.
    conn.execute(
        "INSERT INTO team_member_bindings (thread_id, member, agent_id, context_id, updated_at) \
         VALUES ('t', 'a', 'coder', 'ctx', 1)",
        [],
    )
    .unwrap();
    assert!(
        conn.execute(
            "INSERT INTO team_member_bindings (thread_id, member, agent_id, context_id, updated_at) \
             VALUES ('t', 'b', 'coder', 'ctx', 1)",
            [],
        )
        .is_err()
    );
    conn.execute(
        "INSERT INTO team_member_bindings (thread_id, member, agent_id, updated_at) \
         VALUES ('t', 'b', 'coder', 1), ('t', 'c', 'coder', 1)",
        [],
    )
    .unwrap();
    conn.execute("DELETE FROM threads WHERE id = 't'", [])
        .unwrap();
    assert_eq!(count(&conn, "events"), 0);
    assert_eq!(count(&conn, "message_terms"), 0);
    assert_eq!(count(&conn, "team_member_bindings"), 0);
}
