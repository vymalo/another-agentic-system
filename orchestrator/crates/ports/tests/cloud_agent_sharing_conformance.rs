//! The in-memory `CloudAgentSharing` passes the conformance cases.

use orch_ports::memory::MemoryCloudAgentStore;

orch_ports::cloud_agent_sharing_conformance!(MemoryCloudAgentStore::new);
