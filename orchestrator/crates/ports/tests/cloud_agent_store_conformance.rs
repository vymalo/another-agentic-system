//! The in-memory `CloudAgentStore` passes the conformance cases.

use orch_ports::memory::MemoryCloudAgentStore;

orch_ports::cloud_agent_store_conformance!(MemoryCloudAgentStore::new);
