use std::collections::BTreeMap;
use std::sync::Arc;

use orch_cell::Cell;
use orch_core::ProjectId;

use crate::{ProjectDocuments, StoreError};

#[derive(Debug, Default)]
struct State {
    names: BTreeMap<ProjectId, Vec<String>>,
    unavailable: bool,
}

/// An in-memory [`ProjectDocuments`]. Clones share the state.
#[derive(Debug, Clone, Default)]
pub struct MemoryProjectDocuments {
    state: Arc<Cell<State>>,
}

impl MemoryProjectDocuments {
    /// No documents.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the service down (`true`) or brings it back.
    pub fn set_unavailable(&self, unavailable: bool) {
        self.state.with(|s| s.unavailable = unavailable);
    }

    /// Adds a document to a project.
    pub fn add(&self, project: ProjectId, name: &str) {
        self.state
            .with(|s| s.names.entry(project).or_default().push(name.to_owned()));
    }

    /// The names of a project's documents.
    pub fn names(&self, project: ProjectId) -> Vec<String> {
        self.state
            .with(|s| s.names.get(&project).cloned().unwrap_or_default())
    }
}

impl ProjectDocuments for MemoryProjectDocuments {
    async fn erase(&self, project: ProjectId) -> Result<(), StoreError> {
        self.state.with(|s| {
            if s.unavailable {
                return Err(StoreError::unavailable("the documents are down"));
            }
            s.names.remove(&project);
            Ok(())
        })
    }
}
