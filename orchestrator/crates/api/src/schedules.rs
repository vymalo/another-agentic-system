//! `/api/schedules`: a person's schedules (issue #414, `docs/api/schedules-v1.md`).
//!
//! | Route | What | Answer |
//! |---|---|---|
//! | `GET /api/schedules?agent=` | the caller's schedules, by id | 200 `{limit, held, items}` |
//! | `POST /api/schedules` | makes one | 201 with the schedule |
//! | `GET /api/schedules/{id}` | one of the caller's | 200 |
//! | `DELETE /api/schedules/{id}` | deletes one of the caller's | 204 |
//!
//! The rules are `orch_core::schedule` and the application is `orch_app::App::*_schedule`; this module
//! reads the request and writes the answer. **No word of a prompt is logged**: a body that does not
//! parse is answered in fixed words.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use jiff::Timestamp;
use orch_app::{NewSchedule, TimetableInput};
use orch_core::{
    AgentId, MAX_SCHEDULES, Schedule, ScheduleId, ScheduleRefusal, ScheduleSource, ScheduleState,
    Timetable,
};
use orch_ports::{Ports, Principal};
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::problem::{ApiError, Problem};

type ApiResult<T> = Result<T, ApiError>;

/// The largest request body: a prompt is at most 100 000 characters.
const MAX_REQUEST_BYTES: usize = 512 * 1024;

fn bad_request(detail: &str) -> ApiError {
    Problem::bad_request(detail).with_code("bad_request").into()
}

fn parse_id(text: &str) -> ApiResult<ScheduleId> {
    ScheduleId::parse(text)
        .map_err(|_| bad_request("the schedule id is `s-` and 12 lowercase letters or digits"))
}

fn query_value(uri: &Uri, name: &str) -> Option<String> {
    uri.query().and_then(|q| {
        url::form_urlencoded::parse(q.as_bytes())
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    })
}

/// A timetable as the contract spells it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TimetableBody {
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cron: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    zone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateBody {
    agent: String,
    prompt: String,
    timetable: TimetableBody,
    /// `orchestrator` or `agent`; absent, the agent keeps it when it offers to.
    #[serde(default)]
    source: Option<String>,
}

impl TimetableBody {
    /// What the application is asked for. A body that names neither kind, or a member that does not
    /// go with its kind, is a request that is not the contract's: 400.
    fn input(self) -> ApiResult<TimetableInput> {
        match (self.kind.as_str(), self.cron, self.zone, self.at) {
            ("cron", Some(expr), zone, None) => Ok(TimetableInput::Cron {
                expr,
                zone: zone.unwrap_or_else(|| "UTC".to_owned()),
            }),
            ("at", None, None, Some(at)) => at
                .parse::<Timestamp>()
                .map(TimetableInput::At)
                // an instant that is not an instant has no valid time: the field's own refusal
                .map_err(|_| {
                    ApiError::from(orch_app::AppError::Schedule(ScheduleRefusal::AtInPast))
                }),
            _ => Err(bad_request(
                "a timetable is `cron` with `cron` and `zone`, or `at` with `at`",
            )),
        }
    }
}

/// Contract `ScheduleCredential`: what the schedule was made with. `id` is the key's, for `api_key`.
#[derive(Serialize)]
struct CredentialView {
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScheduleView {
    id: String,
    source: &'static str,
    agent: String,
    prompt: String,
    timetable: TimetableBody,
    created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_due: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_fired: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thread_id: Option<String>,
    credential: CredentialView,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    stopped_reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stopped_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_refusal: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_refusal_at: Option<String>,
    /// Present (and `true`) while the kill switch holds the owner and the schedule is `active`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    paused_by_block: bool,
}

impl ScheduleView {
    fn of(s: &Schedule, owner_blocked: bool) -> Self {
        let timetable = match &s.spec.timetable {
            Timetable::Cron { expr, zone, .. } => TimetableBody {
                kind: "cron".to_owned(),
                cron: Some(expr.clone()),
                zone: Some(zone.clone()),
                at: None,
            },
            Timetable::At(at) => TimetableBody {
                kind: "at".to_owned(),
                cron: None,
                zone: None,
                at: Some(at.to_string()),
            },
        };
        ScheduleView {
            id: s.id.to_string(),
            source: s.source.as_str(),
            agent: s.spec.agent.to_string(),
            prompt: s.spec.prompt.clone(),
            timetable,
            created_at: s.created_at.to_string(),
            next_due: s.next_due.map(|t| t.to_string()),
            last_fired: s.last_fired.map(|t| t.to_string()),
            thread_id: s.thread.map(|t| t.to_string()),
            credential: CredentialView {
                kind: s.credential.kind(),
                id: s.credential.key_id().map(|id| id.to_string()),
            },
            state: s.state.as_str(),
            stopped_reason: match s.state {
                ScheduleState::Stopped { reason, .. } => Some(reason.as_str()),
                ScheduleState::Active => None,
            },
            stopped_at: match s.state {
                ScheduleState::Stopped { at, .. } => Some(at.to_string()),
                ScheduleState::Active => None,
            },
            last_refusal: s.last_refusal.map(|r| r.reason.as_str()),
            last_refusal_at: s.last_refusal.map(|r| r.at.to_string()),
            paused_by_block: owner_blocked && s.state.is_active(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListView {
    limit: usize,
    held: usize,
    items: Vec<ScheduleView>,
}

fn no_store(mut response: Response) -> Response {
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("private, no-store"),
    );
    response
}

/// `GET /api/schedules` (`listSchedules`).
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    uri: Uri,
) -> ApiResult<Response> {
    let agent = query_value(&uri, "agent").map(AgentId::new);
    let items = state.app.list_schedules(&principal, agent.as_ref()).await?;
    let held = items.len();
    let blocked = state.app.schedules_paused_by_block(&principal).await;
    Ok(no_store(
        Json(ListView {
            limit: MAX_SCHEDULES,
            held,
            items: items.iter().map(|s| ScheduleView::of(s, blocked)).collect(),
        })
        .into_response(),
    ))
}

/// `POST /api/schedules` (`createSchedule`): 201. 415 and 400 for a body that is not the contract's,
/// 422 with the refusal's `code` and `at`, 403 without the rights, 409 `too_many_schedules`.
pub(crate) async fn create<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    request: Request,
) -> ApiResult<Response> {
    let json = request
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|e| e.trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return Err(Problem::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "the body is application/json",
        )
        .into());
    }
    let bytes = axum::body::to_bytes(request.into_body(), MAX_REQUEST_BYTES)
        .await
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    let body: CreateBody = serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not the schedule of this route"))?;
    let source = match body.source.as_deref() {
        None => None,
        Some(text) => Some(ScheduleSource::parse(text).ok_or_else(|| {
            ApiError::from(orch_app::AppError::Invalid(
                "`source` is `orchestrator` or `agent`".to_owned(),
            ))
        })?),
    };
    let schedule = state
        .app
        .create_schedule(
            &principal,
            NewSchedule {
                agent: AgentId::new(body.agent),
                prompt: body.prompt,
                timetable: body.timetable.input()?,
                source,
            },
        )
        .await?;
    Ok(no_store(
        (
            StatusCode::CREATED,
            Json(ScheduleView::of(&schedule, false)),
        )
            .into_response(),
    ))
}

/// `GET /api/schedules/{id}` (`getSchedule`): 404 for one that is not the caller's.
pub(crate) async fn get<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let schedule = state.app.get_schedule(&principal, &parse_id(&id)?).await?;
    let blocked = state.app.schedules_paused_by_block(&principal).await;
    Ok(no_store(
        Json(ScheduleView::of(&schedule, blocked)).into_response(),
    ))
}

/// `DELETE /api/schedules/{id}` (`deleteSchedule`): 204; 404 for one that is not the caller's.
pub(crate) async fn delete<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    state
        .app
        .delete_schedule(&principal, &parse_id(&id)?)
        .await?;
    Ok(no_store(StatusCode::NO_CONTENT.into_response()))
}
