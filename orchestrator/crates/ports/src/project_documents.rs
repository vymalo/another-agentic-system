//! The `ProjectDocuments` port: the documents of shared projects, which a service of their own keeps (ADR 0139).
//!
//! The people of a project add, list and remove them at that service, which asks who they are here. The one thing it cannot
//! learn by asking is that a project is gone, so it is told.

use std::future::Future;

use orch_core::ProjectId;

use crate::StoreError;

/// The documents of shared projects.
pub trait ProjectDocuments: Send + Sync + 'static {
    /// Deletes every document of the project. One with none is no failure, so a call that failed is made again.
    ///
    /// # Errors
    /// [`StoreError::Unavailable`] when the service did not say that nothing is left.
    fn erase(&self, project: ProjectId) -> impl Future<Output = Result<(), StoreError>> + Send;
}
