//! The in-memory `ModelKeyStore` passes the conformance cases.
#![allow(missing_docs)]

use orch_ports::memory::MemoryModelKeyStore;

orch_ports::model_key_store_conformance!(MemoryModelKeyStore::new);
