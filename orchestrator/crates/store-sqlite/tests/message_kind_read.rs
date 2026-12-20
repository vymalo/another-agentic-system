//! A `user_message` written before the kind existed, whose idempotency key starts with `github-app:`, reads as a
//! background notification: derived on read, no row rewritten. A person's message reads as it was written.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::{EventBody, ThreadId};
use orch_ports::ThreadStore;
use orch_store_sqlite::SqliteStore;
use rusqlite::Connection;

#[tokio::test]
async fn an_old_github_delivery_reads_as_a_background_notification_and_a_person_message_does_not() {
    let path = std::env::temp_dir().join(format!(
        "orch-kind-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let store = SqliteStore::open(&path).unwrap();
    store.migrate().await.unwrap();
    let thread = ThreadId(uuid::Uuid::from_u128(7));
    let conn = Connection::open(&path).unwrap();
    conn.execute(
        "INSERT INTO threads (id, owner, title, agent_id, state, version, rail_rank, created_at, \
         updated_at) VALUES (?1, 'o', 'ti', 'a', 'blocked', 1, 'a', 1, 1)",
        [thread.0.to_string()],
    )
    .unwrap();
    let actor = r#"{"type":"user","name":"o"}"#;
    let insert = |seq: i64, key: &str| {
        conn.execute(
            "INSERT INTO events (thread_id, seq, at, kind, actor, data, idempotency_key) \
             VALUES (?1, ?2, 1, 'user_message', ?3, '{\"text\":\"x\"}', ?4)",
            rusqlite::params![thread.0.to_string(), seq, actor, key],
        )
        .unwrap();
    };
    insert(1, "github-app:hook:d-1");
    insert(2, "client-key-2");
    drop(conn);

    let events = store.list_events(thread, 0, 10).await.unwrap();
    let source = |i: usize| {
        let EventBody::UserMessage(_) = &events[i].body else {
            panic!("a user message")
        };
        events[i].body.data_value().get("source").cloned()
    };
    assert_eq!(source(0), Some(serde_json::json!("notification")));
    assert_eq!(source(1), None);
}
