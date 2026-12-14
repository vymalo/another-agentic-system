//! Runs the `Meter` conformance testkit against the in-memory store.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_ports::memory::MemoryStore;

async fn make() -> Option<MemoryStore> {
    Some(MemoryStore::new())
}

orch_ports::meters_conformance!(make);
