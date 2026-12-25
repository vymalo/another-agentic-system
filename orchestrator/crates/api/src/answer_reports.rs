//! The handler behind the procedure `reportAnswer`: a person flags an answer they found bad. The procedure is
//! the API (ADR 0133: procedures, not REST); this route is the implementation it forwards to.
//!
//! | Route | Procedure | Needs | Success |
//! |---|---|---|---|
//! | `POST /api/answer-reports` | `reportAnswer` | `thread.read` | 201 `{id}` |
//!
//! The body always holds the question and the answer text, a reason (`kind`) and, optionally, a note of at most
//! 500 characters. `home` says where the thread lives: `cloud` names it with `threadId`, which must be the
//! caller's (404 otherwise, as for every thread); `device` is a thread on the person's computer and names none.
//! A report is kept 90 days. The body is the person's text, so no refusal quotes a value, and the request
//! logging records the method and the path, never a body. Every answer is `no-store`.

use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse as _, Response};
use orch_app::{AnswerReportRequest, App, AppError};
use orch_core::ThreadId;
use orch_ports::{AnswerReportCursor, Ports, Principal, ReportHome, ReportKind};
use serde::{Deserialize, Serialize};

use crate::extract::ApiJson;
use crate::links::{no_store, to_the_end};
use crate::problem::ApiError;

type ApiResult<T> = Result<T, ApiError>;

/// Contract `ReportAnswerRequest`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Body {
    home: String,
    thread_id: Option<String>,
    seq: Option<i64>,
    run_id: Option<String>,
    model: Option<String>,
    billing_id: Option<String>,
    kind: String,
    note: Option<String>,
    question_text: String,
    answer_text: String,
}

#[derive(Serialize)]
struct Reported {
    id: String,
}

fn closed<T>(found: Option<T>, member: &str, words: &str) -> Result<T, AppError> {
    found.ok_or_else(|| AppError::Unprocessable(format!("`{member}` is one of {words}")))
}

/// `POST /api/answer-reports` (`reportAnswer`): 201 `{id}`. 404 for a thread that is not the caller's, 422 for
/// a note over 500 characters, a missing or oversized text, an unknown `home` or `kind`, a cloud report with no
/// thread or a device report that names one.
pub(crate) async fn report<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    ApiJson(body): ApiJson<Body>,
) -> ApiResult<Response> {
    let home = closed(ReportHome::parse(&body.home), "home", "cloud, device")?;
    let kind = closed(
        ReportKind::parse(&body.kind),
        "kind",
        "wrong, harmful, unhelpful, other",
    )?;
    let thread_id = body
        .thread_id
        .map(|id| {
            uuid::Uuid::parse_str(&id)
                .map(ThreadId)
                .map_err(|_| AppError::Unprocessable("`threadId` is a UUID".to_owned()))
        })
        .transpose()?;
    let request = AnswerReportRequest {
        home,
        thread_id,
        seq: body.seq,
        run_id: body.run_id,
        model: body.model,
        billing_id: body.billing_id,
        kind,
        note: body.note,
        question_text: body.question_text,
        answer_text: body.answer_text,
    };
    let app = Arc::clone(&state.app);
    let id = to_the_end(async move { app.report_answer(&principal, request).await }).await?;
    Ok(no_store(
        StatusCode::CREATED,
        Reported { id: id.to_string() },
    ))
}

use crate::ApiState;

/// A report in the list a service reads. It holds nothing a person wrote.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    home: &'static str,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    has_note: bool,
    created_at: String,
    delete_after: String,
}

/// A page of the list, and what to send back as `after` for the next one.
#[derive(Serialize)]
struct ListedPage {
    reports: Vec<Listed>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<String>,
}

/// Lists everybody's reports without their text, for the service an operator's support staff use, on the
/// internal listener. **It authenticates nobody**: mount it only behind `orch_credential_broker::report_router`,
/// which lets that one service through.
///
/// 200 `{reports, next?}`, newest first; 503 when the store cannot be reached.
pub async fn list_answer_reports_for_service<P: Ports>(
    app: Arc<App<P>>,
    after: Option<AnswerReportCursor>,
    limit: u32,
) -> Response {
    // one more than asked says whether a page follows
    let mut found = match app
        .answer_reports_for_service(after, limit.saturating_add(1))
        .await
    {
        Ok(found) => found,
        Err(refused) => return ApiError::from(refused).into_response(),
    };
    let more = found.len() > limit as usize;
    found.truncate(limit as usize);
    let next = found
        .last()
        .filter(|_| more)
        .map(|last| AnswerReportCursor::from(last).to_string());
    let reports = found
        .into_iter()
        .map(|r| Listed {
            id: r.id.to_string(),
            home: r.home.as_str(),
            kind: r.kind.as_str(),
            model: r.model,
            has_note: r.has_note,
            created_at: r.created_at.to_string(),
            delete_after: r.delete_after.to_string(),
        })
        .collect();
    no_store(StatusCode::OK, ListedPage { reports, next })
}

/// One report as a service reads it: what the person sent, and not who sent it, from which thread or run.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Opened {
    id: String,
    home: &'static str,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    question_text: String,
    answer_text: String,
    created_at: String,
    delete_after: String,
}

/// Opens one report with its text, for the same service and behind the same door as
/// [`list_answer_reports_for_service`]. **It authenticates nobody.**
///
/// 200 the report; 404 `{"code":"report_not_found"}` for an id nobody reported or a report past its 90 days, which is not
/// the `not_found` of a caller that has no such route; 503 when the store cannot be reached.
pub async fn open_answer_report_for_service<P: Ports>(
    app: Arc<App<P>>,
    id: uuid::Uuid,
) -> Response {
    #[derive(Serialize)]
    struct Code {
        code: &'static str,
    }
    match app.answer_report_for_service(id).await {
        Ok(r) => no_store(
            StatusCode::OK,
            Opened {
                id: r.id.to_string(),
                home: r.home.as_str(),
                kind: r.kind.as_str(),
                model: r.model,
                note: r.note,
                question_text: r.question_text,
                answer_text: r.answer_text,
                created_at: r.created_at.to_string(),
                delete_after: r.delete_after.to_string(),
            },
        ),
        Err(AppError::NotFound) => no_store(
            StatusCode::NOT_FOUND,
            Code {
                code: "report_not_found",
            },
        ),
        Err(refused) => ApiError::from(refused).into_response(),
    }
}
