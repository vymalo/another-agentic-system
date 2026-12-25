//! Shared projects (ADR 0139): the routes the procedures of `schema/chat/projects.cstack` forward to.
//!
//! **Not built.** No deployment can turn projects on yet, so every route answers 404 `projects_off`, as a
//! feature that is off does. The parts that build them put their handlers in place of [`off`], one route at a
//! time, and keep the code for a deployment that has projects off. The contract is
//! `docs/api/shared-projects-v1.md`.

use axum::Router;
use axum::http::header::{CACHE_CONTROL, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::any;

use crate::problem::Problem;

/// Every route of a project, whatever its method.
pub(crate) fn routes<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/api/projects", any(off))
        .route("/api/projects/{*rest}", any(off))
        .route("/api/project-invitations", any(off))
        .route("/api/project-invitations/{*rest}", any(off))
}

/// The answer while the deployment has no projects.
async fn off() -> Response {
    let mut response = Problem::not_found("this deployment has no shared projects")
        .with_code("projects_off")
        .into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}
