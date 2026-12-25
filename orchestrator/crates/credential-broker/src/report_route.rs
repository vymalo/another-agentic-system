//! The door of the list of reports on an answer, on the internal listener only: `GET /internal/answer-reports`.
//!
//! An operator's support staff work in a console of their own. Its service lists the reports here with one
//! token and no role. This module says who may ask and reads what is asked; the list is the caller's `list`,
//! so this crate knows no application.
//!
//! | Caller | Answer |
//! |---|---|
//! | the report reader (`SharedTokens::with_report_reader`) | what `list` answers |
//! | any other caller the listener knows | `404 not_found`: for them there is no such route |
//! | no token, or one nobody holds | `401 unauthenticated` |
//!
//! `limit` is 1 to [`MAX_REPORT_PAGE`], and [`DEFAULT_PAGE`] when absent. `after` is the `next` of the page before.
//! Anything else is `422 invalid_page`. Nothing here logs.

use std::future::Future;
use std::sync::Arc;

use axum::Router;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use orch_ports::{AnswerReportCursor, RunCaller};
use serde::Deserialize;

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

/// The list's route over `list`, for the one caller `auth` knows as [`RunCaller::ReportReader`].
pub fn report_router<A, F, R>(auth: Arc<A>, list: F) -> Router
where
    A: RunCallerAuth,
    F: Fn(ReportPageAsk) -> R + Clone + Send + Sync + 'static,
    R: Future<Output = Response> + Send + 'static,
{
    Router::new()
        .route("/internal/answer-reports", get(ask::<A, F, R>))
        .with_state((auth, list))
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
    match auth.caller(&headers) {
        Some(RunCaller::ReportReader) => {}
        Some(
            RunCaller::Orchestrator
            | RunCaller::Agent(_)
            | RunCaller::Injector
            | RunCaller::Meter
            | RunCaller::Eraser
            | RunCaller::Blocker,
        ) => return refuse(StatusCode::NOT_FOUND, "not_found"),
        None => return unauthenticated(),
    }
    match page.ok().and_then(|Query(page)| parse(&page)) {
        Some(page) => list(page).await,
        None => refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_page"),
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
