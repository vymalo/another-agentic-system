//! The `CommentStore` testkit against `MemoryStore` (invariant 6).
#![allow(missing_docs)]

use orch_ports::memory::MemoryStore;

async fn make_store() -> Option<MemoryStore> {
    Some(MemoryStore::new())
}

orch_ports::comment_store_conformance!(make_store);
