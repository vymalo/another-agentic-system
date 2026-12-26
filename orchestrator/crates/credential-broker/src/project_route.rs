//! The door of what a service that counts the work asks about a shared project, on the internal listener only:
//! `POST /internal/projects/access`.
//!
//! The service that counts the model calls has to know whether a person may use a project's chat, and whom the work counts for. It asks here
//! with one token and no role. This module says who may ask and reads what is asked; the answer is the caller's `access`,
//! so this crate knows no application.
//!
//! | Caller | Answer |
//! |---|---|
//! | the project reader (`SharedTokens::with_project_reader`) | what `access` answers |
//! | any other caller the listener knows | `404 not_found`: for them there is no such route |
//! | no token, or one nobody holds | `401 unauthenticated` |
//!
//! The person is in the body, never in the path. A body that is not `{projectId, threadId, subject}`, all text of at most
//! [`MAX_FIELD_CHARS`] characters, is `422 invalid_ask`. No refusal names anybody, and nothing here logs.

use std::future::Future;
use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::post;
use axum::{Json, Router};
use orch_ports::RunCaller;
use serde::Deserialize;

use crate::routes::{MAX_FIELD_CHARS, RunCallerAuth, refuse, unauthenticated};

/// The most bytes a body has: three short texts.
const MAX_BODY_BYTES: usize = 8 * 1024;

/// What the project reader asks: whether `subject` may use the chat `thread_id` of the project `project_id`. No `Debug`:
/// it names a person.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectAccessAsk {
    /// The project's id.
    pub project_id: String,
    /// The chat's id.
    pub thread_id: String,
    /// The person, by the identity provider's `sub`.
    pub subject: String,
}

/// The route over `access`, for the one caller `auth` knows as [`RunCaller::ProjectReader`].
pub fn project_router<A, F, R>(auth: Arc<A>, access: F) -> Router
where
    A: RunCallerAuth,
    F: Fn(ProjectAccessAsk) -> R + Clone + Send + Sync + 'static,
    R: Future<Output = Response> + Send + 'static,
{
    Router::new()
        .route("/internal/projects/access", post(ask::<A, F, R>))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state((auth, access))
}

async fn ask<A, F, R>(
    State((auth, access)): State<(Arc<A>, F)>,
    headers: HeaderMap,
    body: Result<Json<ProjectAccessAsk>, JsonRejection>,
) -> Response
where
    A: RunCallerAuth,
    F: Fn(ProjectAccessAsk) -> R + Clone + Send + Sync + 'static,
    R: Future<Output = Response> + Send + 'static,
{
    match auth.caller(&headers) {
        Some(RunCaller::ProjectReader) => {}
        Some(
            RunCaller::Orchestrator
            | RunCaller::Agent(_)
            | RunCaller::Injector
            | RunCaller::Meter
            | RunCaller::Eraser
            | RunCaller::Blocker
            | RunCaller::ReportReader,
        ) => return refuse(StatusCode::NOT_FOUND, "not_found"),
        None => return unauthenticated(),
    }
    // The parser's own message can quote the body, so it is dropped.
    let fits = |text: &String| !text.is_empty() && text.chars().count() <= MAX_FIELD_CHARS;
    match body {
        Ok(Json(ask))
            if [&ask.project_id, &ask.thread_id, &ask.subject]
                .into_iter()
                .all(fits) =>
        {
            access(ask).await
        }
        _ => refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_ask"),
    }
}
