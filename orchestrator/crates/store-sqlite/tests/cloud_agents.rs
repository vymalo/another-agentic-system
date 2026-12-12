//! The `CloudAgentStore` testkit against SQLite (ADR 0131, decisions 3 and 5): a store of its own on a
//! file of its own for every case; no Postgres and no docker.
#![allow(missing_docs)]

use orch_cell::OnceCell;
use std::sync::atomic::{AtomicU32, Ordering};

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
