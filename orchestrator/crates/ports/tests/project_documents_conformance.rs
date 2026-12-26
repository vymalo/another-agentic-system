//! The in-memory `ProjectDocuments` against its conformance cases.
#![allow(missing_docs)]

use orch_ports::memory::MemoryProjectDocuments;

orch_ports::project_documents_conformance!(MemoryProjectDocuments::new);
