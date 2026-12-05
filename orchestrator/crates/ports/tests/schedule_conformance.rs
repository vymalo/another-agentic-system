//! The `ScheduleStore` testkit against `MemoryStore` (issue #414, invariant 6).
#![allow(missing_docs)]

use orch_ports::memory::MemoryStore;

async fn make_store() -> Option<MemoryStore> {
    Some(MemoryStore::new())
}

orch_ports::schedule_store_conformance!(make_store);
