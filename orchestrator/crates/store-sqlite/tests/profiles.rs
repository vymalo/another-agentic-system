//! The `ProfileAssignments` conformance against SQLite (ADR 0009, issue #282).
//!
//! A test binary of its own, as `tests/pending_authorizations.rs` is: two store macros in one binary
//! define the same case names, so each port's suite gets a target.
//!
//! Every case gets a store of its own, on a file of its own in the process's temporary directory:
//! the suite needs no docker, no Postgres and no `ORCH_TEST_DATABASE_URL`. `make` returns `Some`,
//! never `None`: a skipped suite prints green and proves nothing.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use orch_cell::OnceCell;
use std::sync::atomic::{AtomicU32, Ordering};

use orch_store_sqlite::SqliteStore;

/// The directory of this process's stores, made once.
fn directory() -> &'static std::path::Path {
    static DIR: OnceCell<std::path::PathBuf> = OnceCell::const_new();
    orch_cell::get_or_init(&DIR, || {
        let path =
            std::env::temp_dir().join(format!("orch-store-sqlite-profiles-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap_or_else(|e| panic!("a temporary directory: {e}"));
        path
    })
}

/// A fresh, migrated store on a file of its own.
async fn make() -> Option<SqliteStore> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = directory().join(format!("store-{n}.sqlite"));
    let store = SqliteStore::open(&path).unwrap_or_else(|e| panic!("the store opens: {e}"));
    store
        .migrate()
        .await
        .unwrap_or_else(|e| panic!("the schema migrates: {e}"));
    Some(store)
}

orch_ports::profiles_conformance!(make);
