//! `HttpProjectDocuments` against a server over HTTP that keeps documents as the port asks, and lets in only the
//! orchestrator's own stamp.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::delete;
use axum::{Router, body::Bytes};
use orch_core::ProjectId;
use orch_ports::memory::MemoryProjectDocuments;
use orch_ports::testkit::project_documents::DocumentsUnderTest;
use orch_ports::{ProjectDocuments, StoreError};
use orch_tools_mcp::HttpProjectDocuments;

async fn erase(
    State(kept): State<MemoryProjectDocuments>,
    Path(id): Path<uuid::Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let stamp = ["x-edge-verified", "x-edge-sub", "x-edge-kind"].map(|name| &headers[name]);
    assert_eq!(stamp, ["1", "svc:orchestrator", "svc"]);
    // no person, and nothing that could be taken for a credential
    for name in ["x-account-id", "x-edge-project", "authorization"] {
        assert!(!headers.contains_key(name), "{name}");
    }
    assert!(body.is_empty());
    match kept.erase(ProjectId(id)).await {
        Ok(()) => StatusCode::NO_CONTENT,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}

async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await });
    format!("http://{address}/projects")
}

struct Served {
    kept: MemoryProjectDocuments,
    port: HttpProjectDocuments,
}

impl Served {
    async fn start() -> Self {
        let kept = MemoryProjectDocuments::new();
        let router = Router::new()
            .route("/projects/{id}", delete(erase))
            .with_state(kept.clone());
        // a `/` at the end of the address is no second one
        let port = HttpProjectDocuments::new(&format!("{}/", serve(router).await)).unwrap();
        Served { kept, port }
    }
}

impl DocumentsUnderTest for Served {
    type Port = HttpProjectDocuments;

    fn port(&self) -> &HttpProjectDocuments {
        &self.port
    }

    async fn add(&self, project: ProjectId, name: &str) {
        self.kept.add(project, name);
    }

    async fn names(&self, project: ProjectId) -> Vec<String> {
        self.kept.names(project)
    }

    async fn down(&self, down: bool) {
        self.kept.set_unavailable(down);
    }
}

use orch_ports::testkit::project_documents as cases;

#[tokio::test]
async fn an_erase_takes_one_projects_documents() {
    cases::an_erase_takes_one_projects_documents(Served::start().await).await;
}

#[tokio::test]
async fn an_erase_can_be_asked_again() {
    cases::an_erase_can_be_asked_again(Served::start().await).await;
}

#[tokio::test]
async fn a_service_that_is_away_is_an_error() {
    cases::a_service_that_is_away_is_an_error(Served::start().await).await;
}

#[tokio::test]
async fn only_the_one_answer_says_that_nothing_is_left() {
    let project = ProjectId(uuid::Uuid::from_u128(7));
    for status in [200, 302, 403, 404, 500] {
        let status = StatusCode::from_u16(status).unwrap();
        let router = Router::new().fallback(move || async move { status });
        let port = HttpProjectDocuments::new(&serve(router).await).unwrap();
        let error = port.erase(project).await.unwrap_err();
        assert!(matches!(error, StoreError::Unavailable { .. }), "{status}");
    }
    // nobody listens
    let port = HttpProjectDocuments::new("http://127.0.0.1:9/projects").unwrap();
    assert!(port.erase(project).await.is_err());
}
