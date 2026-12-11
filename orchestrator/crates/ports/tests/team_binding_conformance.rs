//! The `TeamBindingStore` testkit against `MemoryStore` (ADR 0074, invariant 6).
#![allow(missing_docs)]

use orch_ports::memory::MemoryStore;

async fn make_store() -> Option<MemoryStore> {
    Some(MemoryStore::new())
}

orch_ports::team_binding_store_conformance!(make_store);
