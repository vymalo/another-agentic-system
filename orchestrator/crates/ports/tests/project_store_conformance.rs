//! The in-memory `ProjectStore` passes the conformance cases.

use orch_ports::memory::MemoryProjectStore;

orch_ports::project_store_conformance!(MemoryProjectStore::new);
