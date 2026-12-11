//! Migration `0017_usage_day_and_kind.sql` on a database that already holds a person's usage (ADR 0065,
//! amended 2026-12-11): every month's totals are equal before and after, each row takes the UTC day and
//! the kind of the log event it was last changed by, a row whose thread was erased is placed on the
//! first day of its month, and the columns refuse a word or a day that is not one. Needs no server.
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
    (
        "0013",
        include_str!("../migrations/0013_tool_approvals.sql"),
    ),
    (
        "0014",
        include_str!("../migrations/0014_pending_link_target.sql"),
    ),
    ("0015", include_str!("../migrations/0015_notifications.sql")),
    ("0016", include_str!("../migrations/0016_team_log.sql")),
];

/// 2026-01-31T23:30:00Z and 2026-03-03T08:00:00Z in microseconds.
const JAN_31: i64 = 1_769_902_200_000_000;
const MAR_3: i64 = 1_772_524_800_000_000;

fn at_sixteen() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", false).unwrap();
    for (name, sql) in BEFORE {
        conn.execute_batch(sql)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    conn.execute(
        "INSERT INTO threads (id, owner, title, agent_id, state, version, last_seq, rail_rank, created_at, \
         updated_at) VALUES ('t', 'alice', 'ti', 'a', 'done', 1, 3, 'a', 1, 1)",
        [],
    )
    .unwrap();
    // the log: a total of the coder's task late on the 31st (UTC), and an asked agent's on the 3rd of March
    for (seq, at, kind, data) in [
        (1, 1, "user_message", "{}"),
        (
            2,
            JAN_31,
            "model_usage_total",
            r#"{"agent":"coder","task":"t1"}"#,
        ),
        (
            3,
            MAR_3,
            "model_usage_total",
            r#"{"agent":"reviewer","task":"t3","path":["ask-1"]}"#,
        ),
    ] {
        conn.execute(
            "INSERT INTO events (thread_id, seq, at, kind, actor, data) VALUES ('t', ?1, ?2, ?3, '{}', ?4)",
            rusqlite::params![seq, at, kind, data],
        )
        .unwrap();
    }
    for (owner, thread, agent, task, month, seq, tokens) in [
        ("alice", Some("t"), "coder", "t1", "2026-01", 2, 15),
        ("alice", Some("t"), "reviewer", "t3", "2026-03", 3, 2),
        // the task of an erased thread: no thread, no log
        ("alice", None, "coder", "t9", "2026-01", 1, 40),
        ("bob", Some("gone"), "coder", "t1", "2026-01", 1, 900),
    ] {
        conn.execute(
            "INSERT INTO usage_tasks (owner, thread_id, agent, task, month, source, seq) \
             VALUES (?1, ?2, ?3, ?4, ?5, 'total', ?6)",
            rusqlite::params![owner, thread, agent, task, month, seq],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO usage_lines (task_id, provider, model, input_tokens, output_tokens, total_tokens) \
             VALUES (?1, 'openai', 'glm', ?2, 0, ?2)",
            rusqlite::params![id, tokens],
        )
        .unwrap();
    }
    conn
}

fn sums(conn: &Connection) -> Vec<(String, String, i64, i64)> {
    conn.prepare(
        "SELECT t.owner, t.month, count(DISTINCT t.id), COALESCE(SUM(l.total_tokens), 0) \
         FROM usage_tasks t LEFT JOIN usage_lines l ON l.task_id = t.id \
         GROUP BY t.owner, t.month ORDER BY t.owner, t.month",
    )
    .unwrap()
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

#[test]
fn migration_0017_gives_the_rows_a_day_and_a_kind_and_the_months_do_not_move() {
    let conn = at_sixteen();
    let before = sums(&conn);
    assert_eq!(before.len(), 3);
    conn.execute_batch(include_str!("../migrations/0017_usage_day_and_kind.sql"))
        .unwrap();
    assert_eq!(sums(&conn), before, "no month moved");

    let placed: Vec<(String, String, String, String)> = conn
        .prepare("SELECT task, month, day, kind FROM usage_tasks WHERE owner = 'alice' ORDER BY month, task")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let placed: Vec<(&str, &str, &str, &str)> = placed
        .iter()
        .map(|(a, b, c, d)| (a.as_str(), b.as_str(), c.as_str(), d.as_str()))
        .collect();
    assert_eq!(
        placed,
        [
            ("t1", "2026-01", "2026-01-31", "agent"),
            ("t9", "2026-01", "2026-01-01", "agent"),
            ("t3", "2026-03", "2026-03-03", "asked_agent"),
        ]
    );
}

#[test]
fn the_columns_refuse_a_kind_that_is_not_in_the_set_and_a_day_that_is_not_written_as_one() {
    let conn = at_sixteen();
    conn.execute_batch(include_str!("../migrations/0017_usage_day_and_kind.sql"))
        .unwrap();
    for sql in [
        "UPDATE usage_tasks SET kind = 'toaster'",
        "UPDATE usage_tasks SET kind = 'Agent'",
        "UPDATE usage_tasks SET day = '2026-5-02'",
        "UPDATE usage_tasks SET day = ''",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql}");
    }
    for word in [
        "agent",
        "sub_agent",
        "asked_agent",
        "title",
        "description",
        "embedding",
        "memory_refinement",
        "speech",
    ] {
        conn.execute("UPDATE usage_tasks SET kind = ?1", [word])
            .unwrap();
    }
}
