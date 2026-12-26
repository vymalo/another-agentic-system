//! `ProjectDocuments` conformance cases (ADR 0139). Each takes a fresh service with no documents;
//! [`project_documents_conformance!`](crate::project_documents_conformance) runs them all.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::future::Future;

use orch_core::ProjectId;
use uuid::Uuid;

use crate::ProjectDocuments;
use crate::memory::MemoryProjectDocuments;

/// A service the cases can look into.
pub trait DocumentsUnderTest: Send + Sync {
    /// The port.
    type Port: ProjectDocuments;
    /// The adapter under test.
    fn port(&self) -> &Self::Port;
    /// Adds a document to a project, as its people do.
    fn add(&self, project: ProjectId, name: &str) -> impl Future<Output = ()> + Send;
    /// The names of a project's documents.
    fn names(&self, project: ProjectId) -> impl Future<Output = Vec<String>> + Send;
    /// Takes the service down, or brings it back.
    fn down(&self, down: bool) -> impl Future<Output = ()> + Send;
}

impl DocumentsUnderTest for MemoryProjectDocuments {
    type Port = Self;

    fn port(&self) -> &Self {
        self
    }

    async fn add(&self, project: ProjectId, name: &str) {
        MemoryProjectDocuments::add(self, project, name);
    }

    async fn names(&self, project: ProjectId) -> Vec<String> {
        MemoryProjectDocuments::names(self, project)
    }

    async fn down(&self, down: bool) {
        self.set_unavailable(down);
    }
}

const ONE: ProjectId = ProjectId(Uuid::from_u128(1));
const TWO: ProjectId = ProjectId(Uuid::from_u128(2));

/// The documents of one project go, and no other's.
pub async fn an_erase_takes_one_projects_documents<U: DocumentsUnderTest>(under: U) {
    under.add(ONE, "a.pdf").await;
    under.add(ONE, "b.pdf").await;
    under.add(TWO, "c.pdf").await;
    under.port().erase(ONE).await.unwrap();
    assert!(under.names(ONE).await.is_empty());
    assert_eq!(under.names(TWO).await, ["c.pdf"]);
}

/// A project with nothing, and one that is erased already, are no failure.
pub async fn an_erase_can_be_asked_again<U: DocumentsUnderTest>(under: U) {
    under.add(ONE, "a.pdf").await;
    for project in [ONE, ONE, TWO] {
        under.port().erase(project).await.unwrap();
    }
}

/// A service that is away is an error that is worth another try, and nothing is taken for erased.
pub async fn a_service_that_is_away_is_an_error<U: DocumentsUnderTest>(under: U) {
    under.add(ONE, "a.pdf").await;
    under.down(true).await;
    let error = under.port().erase(ONE).await.unwrap_err();
    assert!(
        matches!(error, crate::StoreError::Unavailable { .. }),
        "{error:?}"
    );
    under.down(false).await;
    assert_eq!(under.names(ONE).await, ["a.pdf"]);
    under.port().erase(ONE).await.unwrap();
    assert!(under.names(ONE).await.is_empty());
}
