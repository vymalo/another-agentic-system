//! The `CloudAgentStore` testkit against SQLite (ADR 0131, decisions 3 and 5): a store of its own on a
//! file of its own for every case; no Postgres and no docker.
#![allow(clippy::unwrap_used, missing_docs)]

use orch_cell::OnceCell;
use std::sync::atomic::{AtomicU32, Ordering};

use orch_core::{AgentId, AgentTarget, ThreadId, ThreadState, Timestamp, UserId};
use orch_ports::{CloudAgentStore, Commit, NewThreadRecord, ThreadStore};
use orch_store_sqlite::SqliteStore;

fn directory() -> &'static std::path::Path {
    static DIR: OnceCell<std::path::PathBuf> = OnceCell::const_new();
    orch_cell::get_or_init(&DIR, || {
        let path = std::env::temp_dir().join(format!(
            "orch-store-sqlite-cloud-agents-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap_or_else(|e| panic!("a temporary directory: {e}"));
        path
    })
}

/// A fresh, migrated store, with the migration run synchronously on a runtime of its own.
fn make() -> SqliteStore {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = directory().join(format!("store-{n}.sqlite"));
    let store = SqliteStore::open(&path).unwrap_or_else(|e| panic!("the store opens: {e}"));
    let migrating = store.clone();
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap_or_else(|e| panic!("a runtime: {e}"))
            .block_on(migrating.migrate())
            .unwrap_or_else(|e| panic!("the schema migrates: {e}"));
    })
    .join()
    .unwrap_or_else(|_| panic!("the migration thread"));
    store
}

orch_ports::cloud_agent_store_conformance!(make);
orch_ports::cloud_agent_sharing_conformance!(make);

/// A thread of `owner` with nothing in it, and the commit that makes it.
fn a_thread(owner: &UserId, n: u128) -> (NewThreadRecord, Commit) {
    let now = Timestamp::UNIX_EPOCH;
    let thread = NewThreadRecord {
        id: ThreadId(uuid::Uuid::from_u128(n)),
        owner: owner.clone(),
        title: "a thread".to_owned(),
        description: None,
        target: AgentTarget {
            agent_id: AgentId::new("coder"),
            release: None,
        },
        context_id: None,
        rail_parent: None,
        child_of: None,
        now,
        temporary: false,
        main: false,
        hook: None,
    };
    let commit = Commit {
        new_state: ThreadState::Queued,
        job: None,
        events: Vec::new(),
        outbox: Vec::new(),
        binding: None,
        now,
        lease: None,
        watches: Vec::new(),
        timers: Vec::new(),
        inbox: None,
        finishes_outbox: None,
        title: None,
        description: None,
        sharing: None,
        skip_unsent_delegates: false,
    };
    (thread, commit)
}

/// A person with a thread and no agent is one of the people: the report of agents with no row asks for
/// them too.
#[tokio::test]
async fn the_people_include_the_owners_of_threads_each_once() {
    let store = make();
    let person = UserId::new("thread-only@example.com");
    for n in [1, 2] {
        let (thread, commit) = a_thread(&person, n);
        store.create_thread(thread, commit).await.unwrap();
    }
    assert_eq!(CloudAgentStore::people(&store).await.unwrap(), [person]);
}
