//! What `App::person_said`'s read costs (ANR-1717): the measurement the ticket asks for, kept so
//! that the numbers can be taken again on either side of the change.
//!
//! `#[ignore]`d: it is a measurement, not a check. Run it against `ORCH_TEST_DATABASE_URL`, one
//! test at a time, and read the numbers on stderr:
//!
//! ```sh
//! ORCH_TEST_DATABASE_URL=postgres://… cargo test -p orch-store-postgres --test kind_read \
//!   -- --ignored --nocapture --test-threads 1
//! ```
//!
//! It seeds one thread of [`EVENTS`] events, one in [`EVERY`] of them a person's message and the
//! rest an agent's, then times the two reads `person_said` makes: the log paged and filtered in
//! Rust (what it did before, and what a store that has not overridden `list_events_of_kind` still
//! does), and `list_events_of_kind` for `user_message` alone. Each is timed [`ROUNDS`] times, and
//! the rows each asks the server for are counted, so the faster read is also the one that reads
//! less. It ends by holding the two to the same words, so a cheaper read that lost a message
//! cannot look like a win. `EXPLAIN (ANALYZE, BUFFERS)` of the kind-filtered statement is printed
//! beside them, which is where the index (`events_thread_kind_seq`, migration `0045`) shows.
//!
//! The statement count is the second metric and the server's own: with
//! `ALTER DATABASE <db> SET log_statement = 'all'` every statement is logged, so counting the
//! `SELECT seq, at, kind, actor, data FROM events` lines over one run counts the round trips each
//! read spends. The wall clock moves with the machine; the rows and the statements do not.
//!
//! What it printed on 2026-12-01 (PostgreSQL 18 in a container on the same host, 5 000 events, 500
//! of them the person's, page 500):
//!
//! ```text
//! log read (before):  29.628 ms, 5000 rows over 10 statements
//! kind read (after):   2.678 ms,  500 rows over  2 statements
//! Limit  (actual time=0.008..0.092 rows=500)
//!   ->  Index Scan Backward using events_thread_kind_seq on events
//!         Index Cond: ((thread_id = …) AND (kind = 'user_message'::text) AND (seq > '0'::bigint))
//!         Buffers: shared hit=119
//! ```
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    missing_docs,
    clippy::print_stderr
)]

mod support;

use std::time::Instant;

use jiff::Timestamp;
use orch_core::{
    Actor, AgentId, AgentTarget, EventBody, EventKind, ThreadId, ThreadState, UserId,
    UserMessageData,
};
use orch_ports::{Commit, NewEvent, NewThreadRecord, ThreadStore};
use orch_store_postgres::PgStore;
use orch_store_postgres::sql::query_as;
use support::TestDb;
use uuid::Uuid;

/// The thread's log: the size the ticket names.
const EVENTS: usize = 5_000;
/// One event in this many is the person's; the rest are the agent's.
const EVERY: usize = 10;
/// How many times each read is timed.
const ROUNDS: u32 = 10;
/// The page `App::person_said` reads with.
const PAGE: u32 = 500;

fn t0() -> Timestamp {
    "2026-01-01T00:00:00Z".parse().unwrap()
}

fn alice() -> UserId {
    UserId::new("alice@example.com")
}

fn id(n: u128) -> ThreadId {
    ThreadId(Uuid::from_u128(
        0x0190_0000_0000_7000_8000_0000_0000_0000 + n,
    ))
}

fn person(i: usize) -> NewEvent {
    NewEvent {
        at: t0(),
        actor: Actor::user(&alice()),
        body: EventBody::UserMessage(UserMessageData::new(format!("message {i}"))),
        idempotency_key: None,
    }
}

fn agent(i: usize) -> NewEvent {
    NewEvent {
        at: t0(),
        actor: Actor::agent(&AgentId::new("coder"), None),
        body: EventBody::AgentMessage(orch_core::AgentMessageData::plain(
            format!("m{i}"),
            format!("answer {i}"),
        )),
        idempotency_key: None,
    }
}

/// What a read costs and what it answered: the rows the store returned, the statements it took to
/// get them, and the person's words.
struct Cost {
    rows: usize,
    statements: usize,
    said: Vec<String>,
}

/// `person_said` as it read before ANR-1717: the log in pages, filtered in Rust.
async fn the_log_read(store: &PgStore, thread: ThreadId, last_seq: i64) -> Cost {
    let mut cost = Cost {
        rows: 0,
        statements: 0,
        said: Vec::new(),
    };
    let mut after = 0;
    while after < last_seq {
        let page = store.list_events(thread, after, PAGE).await.unwrap();
        cost.statements += 1;
        let Some(last) = page.last() else { break };
        after = last.seq;
        cost.rows += page.len();
        for event in page {
            if let EventBody::UserMessage(m) = &event.body
                && m.origin.is_person()
            {
                cost.said.push(m.text.clone());
            }
        }
    }
    cost
}

/// `person_said` as it reads now: the person's messages alone, in pages of the same size.
async fn the_kind_read(store: &PgStore, thread: ThreadId, last_seq: i64) -> Cost {
    let mut cost = Cost {
        rows: 0,
        statements: 0,
        said: Vec::new(),
    };
    let mut after = 0;
    while after < last_seq {
        let page = store
            .list_events_of_kind(thread, EventKind::UserMessage, after, PAGE)
            .await
            .unwrap();
        cost.statements += 1;
        let Some(last) = page.last() else { break };
        after = last.seq;
        cost.rows += page.len();
        for event in page {
            if let EventBody::UserMessage(m) = &event.body
                && m.origin.is_person()
            {
                cost.said.push(m.text.clone());
            }
        }
    }
    cost
}

/// The fastest of [`ROUNDS`] runs, in milliseconds: the floor is the number a reader of a page
/// cache wants, and it does not need the sort a median would.
///
/// Written out for each read rather than taken from a closure: a closure returning a future that
/// borrows the store it captured does not compile, and a `block_on` inside the tokio test would
/// deadlock.
#[allow(clippy::too_many_lines)]
#[tokio::test]
#[ignore = "measurement: run with --ignored --nocapture"]
async fn a_long_thread_costs_its_messages_and_not_its_log() {
    let db = match TestDb::new().await {
        Some(db) => db,
        None => {
            eprintln!("skipped: ORCH_TEST_DATABASE_URL unset");
            return;
        }
    };
    let store = db.store().await;
    let events: Vec<NewEvent> = (0..EVENTS)
        .map(|i| if i % EVERY == 0 { person(i) } else { agent(i) })
        .collect();
    let (thread, _) = store
        .create_thread(
            NewThreadRecord {
                id: id(1),
                owner: alice(),
                title: "a long thread".to_owned(),
                description: None,
                target: AgentTarget {
                    agent_id: AgentId::new("coder"),
                    release: None,
                },
                context_id: None,
                rail_parent: None,
                child_of: None,
                now: t0(),
                temporary: false,
                main: false,
                hook: None,
            },
            Commit {
                new_state: ThreadState::Done,
                job: None,
                events,
                outbox: Vec::new(),
                binding: None,
                now: t0(),
                lease: None,
                watches: Vec::new(),
                timers: Vec::new(),
                inbox: None,
                finishes_outbox: None,
                title: None,
                description: None,
                sharing: None,
                skip_unsent_delegates: false,
            },
        )
        .await
        .unwrap();
    let last_seq = thread.last_seq;

    // One of each before the clock starts, so neither reads a cold page.
    let mut log = the_log_read(&store, id(1), last_seq).await;
    let kind = the_kind_read(&store, id(1), last_seq).await;
    assert_eq!(
        log.said, kind.said,
        "the cheaper read must answer the same words"
    );
    assert_eq!(kind.said.len(), EVENTS / EVERY, "every tenth event");

    let mut log_ms = f64::MAX;
    let mut kind_ms = f64::MAX;
    for _ in 0..ROUNDS {
        let start = Instant::now();
        log = the_log_read(&store, id(1), last_seq).await;
        log_ms = log_ms.min(start.elapsed().as_secs_f64() * 1_000.0);
        let start = Instant::now();
        let kind = the_kind_read(&store, id(1), last_seq).await;
        kind_ms = kind_ms.min(start.elapsed().as_secs_f64() * 1_000.0);
        // The same words from both, every round: a read that lost a message cannot look cheap.
        assert_eq!(log.said, kind.said);
    }
    let kind = the_kind_read(&store, id(1), last_seq).await;

    let plan: Vec<(String,)> = query_as(
        "EXPLAIN (ANALYZE, BUFFERS) SELECT seq, at, kind, actor, data FROM events \
         WHERE thread_id = $1 AND kind = $2 AND seq > $3 ORDER BY seq LIMIT $4",
    )
    .bind(id(1).0)
    .bind("user_message")
    .bind(0_i64)
    .bind(i64::from(PAGE))
    .fetch_all(store.pool())
    .await
    .unwrap();
    eprintln!(
        "\n{EVENTS} events, {} of them the person's (one in {EVERY}), page {PAGE}\n\
         log read (before):  {log_ms:.3} ms, {} rows over {} statements\n\
         kind read (after):  {kind_ms:.3} ms, {} rows over {} statements\n\
         plan:\n{}",
        kind.said.len(),
        log.rows,
        log.statements,
        kind.rows,
        kind.statements,
        plan.into_iter()
            .map(|(line,)| line)
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        log.rows > kind.rows,
        "the point of the change: the log read is the larger one"
    );
}
