//! [`ProjectDocuments`] over HTTP: the server of documents is told that a project is gone (ADR 0139).
//!
//! It is the server the agents of a project read through MCP. This is its one address beside MCP, `DELETE <url>/<project>`,
//! with a stamp that names the orchestrator and no person. As with the person's stamp, the server's network policy decides
//! who may send one.

use std::time::Duration;

use orch_core::ProjectId;
use orch_ports::{ProjectDocuments, StoreError, ToolServerError};
use reqwest::StatusCode;

use crate::McpToolClient;

/// How long the server may take: an erase of many documents is one statement of its database.
const TIMEOUT: Duration = Duration::from_secs(30);

/// The subject of the stamp: the orchestrator itself.
const SERVICE: &str = "svc:orchestrator";

/// The documents of shared projects on the server at one URL.
#[derive(Debug, Clone)]
pub struct HttpProjectDocuments {
    http: reqwest::Client,
    url: String,
}

impl HttpProjectDocuments {
    /// The documents at `url`, to which a `/` and the project's id are added.
    ///
    /// # Errors
    /// [`ToolServerError::Misconfigured`] when the HTTP client cannot be built.
    pub fn new(url: &str) -> Result<Self, ToolServerError> {
        let http = McpToolClient::builder()
            .timeout(TIMEOUT)
            .build()
            .map_err(|_| ToolServerError::Misconfigured("no HTTP client".to_owned()))?;
        Ok(HttpProjectDocuments {
            http,
            url: url.trim_end_matches('/').to_owned(),
        })
    }
}

impl ProjectDocuments for HttpProjectDocuments {
    async fn erase(&self, project: ProjectId) -> Result<(), StoreError> {
        let answer = self
            .http
            .delete(format!("{}/{project}", self.url))
            .header("x-edge-verified", "1")
            .header("x-edge-sub", SERVICE)
            .header("x-edge-kind", "svc")
            .send()
            .await
            .map_err(|error| StoreError::unavailable(error.without_url()))?;
        // Any other answer, a 404 of a wrong address included, does not say that nothing is left.
        if answer.status() == StatusCode::NO_CONTENT {
            Ok(())
        } else {
            Err(StoreError::unavailable(format!(
                "the server of documents answered {} to an erase",
                answer.status().as_u16()
            )))
        }
    }
}
