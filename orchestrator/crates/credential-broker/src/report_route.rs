//! The door of the reports on an answer, on the internal listener only: `GET /internal/answer-reports` lists them and
//! `GET /internal/answer-reports/{id}` opens one with its text.
//!
//! An operator's support staff work in a console of their own. Its service reads the reports here with one
//! token and no role. This module says who may ask and reads what is asked; the answers are the caller's `list`
//! and `open`, so this crate knows no application.
//!
//! | Caller | Answer |
//! |---|---|
//! | the report reader (`SharedTokens::with_report_reader`) | what `list` or `open` answers |
//! | any other caller the listener knows | `404 not_found`: for them there is no such route |
//! | no token, or one nobody holds | `401 unauthenticated` |
//!
//! `limit` is 1 to [`MAX_REPORT_PAGE`], and [`DEFAULT_PAGE`] when absent. `after` is the `next` of the page before.
//! Anything else is `422 invalid_page`. An `{id}` that is no UUID is `404 report_not_found`, as `open` answers for an id
//! nobody reported. Nothing here logs.

use std::future::Future;
use std::sync::Arc;

use axum::Router;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use orch_ports::{AnswerReportCursor, RunCaller};
use serde::Deserialize;
use uuid::Uuid;

use crate::routes::{RunCallerAuth, refuse, unauthenticated};

/// The most reports of one page.
pub const MAX_REPORT_PAGE: u32 = 100;
/// The reports of a page that names no `limit`.
const DEFAULT_PAGE: u32 = 50;

/// The page the report reader asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportPageAsk {
    /// Where the page before ended; `None` for the first.
    pub after: Option<AnswerReportCursor>,
    /// The most reports to answer, 1 to [`MAX_REPORT_PAGE`].
    pub limit: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    after: Option<String>,
    limit: Option<u32>,
}

/// The reports' routes over `list` and `open`, for the one caller `auth` knows as [`RunCaller::ReportReader`].
pub fn report_router<A, L, LR, O, OR>(auth: Arc<A>, list: L, open: O) -> Router
where
    A: RunCallerAuth,
    L: Fn(ReportPageAsk) -> LR + Clone + Send + Sync + 'static,
    LR: Future<Output = Response> + Send + 'static,
    O: Fn(Uuid) -> OR + Clone + Send + Sync + 'static,
    OR: Future<Output = Response> + Send + 'static,
{
    let lists = Router::new()
        .route("/internal/answer-reports", get(ask::<A, L, LR>))
        .with_state((Arc::clone(&auth), list));
    let opens = Router::new()
        .route("/internal/answer-reports/{id}", get(ask_one::<A, O, OR>))
        .with_state((auth, open));
    lists.merge(opens)
}

async fn ask<A, F, R>(
    State((auth, list)): State<(Arc<A>, F)>,
    headers: HeaderMap,
    page: Result<Query<Page>, QueryRejection>,
) -> Response
where
    A: RunCallerAuth,
    F: Fn(ReportPageAsk) -> R + Clone + Send + Sync + 'static,
    R: Future<Output = Response> + Send + 'static,
{
    if let Some(refusal) = refused(&*auth, &headers) {
        return refusal;
    }
    match page.ok().and_then(|Query(page)| parse(&page)) {
        Some(page) => list(page).await,
        None => refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_page"),
    }
}

async fn ask_one<A, F, R>(
    State((auth, open)): State<(Arc<A>, F)>,
    headers: HeaderMap,
    id: Result<Path<Uuid>, PathRejection>,
) -> Response
where
    A: RunCallerAuth,
    F: Fn(Uuid) -> R + Clone + Send + Sync + 'static,
    R: Future<Output = Response> + Send + 'static,
{
    if let Some(refusal) = refused(&*auth, &headers) {
        return refusal;
    }
    match id {
        Ok(Path(id)) => open(id).await,
        Err(_) => refuse(StatusCode::NOT_FOUND, "report_not_found"),
    }
}

/// The refusal of a caller that is not the report reader; `None` for the report reader.
fn refused(auth: &impl RunCallerAuth, headers: &HeaderMap) -> Option<Response> {
    match auth.caller(headers) {
        Some(RunCaller::ReportReader) => None,
        Some(
            RunCaller::Orchestrator
            | RunCaller::Agent(_)
            | RunCaller::Injector
            | RunCaller::Meter
            | RunCaller::Eraser
            | RunCaller::Blocker
            | RunCaller::ProjectReader,
        ) => Some(refuse(StatusCode::NOT_FOUND, "not_found")),
        None => Some(unauthenticated()),
    }
}

fn parse(page: &Page) -> Option<ReportPageAsk> {
    let limit = page.limit.unwrap_or(DEFAULT_PAGE);
    if !(1..=MAX_REPORT_PAGE).contains(&limit) {
        return None;
    }
    let after = page.after.as_deref().map(str::parse).transpose().ok()?;
    Some(ReportPageAsk { after, limit })
}
