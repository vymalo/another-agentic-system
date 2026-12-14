//! The handlers behind the procedures of the limit profiles (issue #282), over [`orch_app::App`]. The procedures
//! are the API (`assignProfile`, `unassignProfile`, `listProfileAssignments`; ADR 0133: procedures, not REST);
//! these routes are the implementation they forward to.
//!
//! | Route | Procedure | Needs | Success |
//! |---|---|---|---|
//! | `POST /api/admin/limit-profiles/assign` | `assignProfile` | `admin` | 204 |
//! | `POST /api/admin/limit-profiles/unassign` | `unassignProfile` | `admin` | 204 |
//! | `GET /api/admin/limit-profiles` | `listProfileAssignments` | `admin` | 200 `{profiles: [name], assignments: [{person, profile, assignedBy, assignedAt}]}` |
//!
//! The person's key is in the **body**, never in the path, so that no request line, log or cache key holds it. The
//! body is read without serde's messages, an unknown member is refused without naming it, and every refusal of
//! the body is a fixed sentence. Every answer is `no-store`. A deployment with no `limits` section answers each
//! route 404 `limits_disabled`.

use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_app::LimitsRefusal;
use orch_ports::{Assignment, Ports, Principal};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::ApiState;
use crate::links::{no_store, to_the_end};
use crate::problem::{ApiError, Problem};
use crate::user_tools::SecretBody;

type ApiResult<T> = Result<T, ApiError>;

/// Contract `ProfileAssignmentView`: what an operator sees of an assignment.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AssignmentView<'a> {
    person: &'a str,
    profile: &'a str,
    assigned_by: &'a str,
    assigned_at: String,
}

#[derive(Serialize)]
struct Listed<'a> {
    profiles: Vec<String>,
    assignments: Vec<AssignmentView<'a>>,
}

/// `POST /api/admin/limit-profiles/assign` (`assignProfile`): 204. 403 without `admin`, 404 `limits_disabled`,
/// 400 for a bad key or a profile the file does not define, 503 `limits_unavailable`.
pub(crate) async fn assign<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(body): SecretBody,
) -> ApiResult<Response> {
    let (person, profile) = parse(body, true)?;
    let app = Arc::clone(&state.app);
    to_the_end(async move {
        app.assign_profile(&principal, &person, profile.as_deref().unwrap_or_default())
            .await
    })
    .await?;
    Ok(no_content())
}

/// `POST /api/admin/limit-profiles/unassign` (`unassignProfile`): 204. 404 for a person with no profile.
pub(crate) async fn unassign<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(body): SecretBody,
) -> ApiResult<Response> {
    let (person, _) = parse(body, false)?;
    let app = Arc::clone(&state.app);
    to_the_end(async move { app.unassign_profile(&principal, &person).await }).await?;
    Ok(no_content())
}

/// `GET /api/admin/limit-profiles` (`listProfileAssignments`): the profiles the file defines and the newest
/// assignments.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let (profiles, assignments): (Vec<String>, Vec<Assignment>) =
        state.app.list_profile_assignments(&principal).await?;
    Ok(no_store(
        StatusCode::OK,
        Listed {
            profiles,
            assignments: assignments
                .iter()
                .map(|a| AssignmentView {
                    person: a.person.as_str(),
                    profile: a.profile.as_str(),
                    assigned_by: a.assigned_by.as_str(),
                    assigned_at: a.assigned_at.to_string(),
                })
                .collect(),
        },
    ))
}

fn no_content() -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn bad(sentence: &'static str) -> Problem {
    Problem::bad_request(sentence)
}

/// `{person}` or `{person, profile}`: text, nothing else.
fn parse(
    mut body: Map<String, Value>,
    with_profile: bool,
) -> Result<(String, Option<String>), Problem> {
    if body
        .keys()
        .any(|k| k != "person" && !(with_profile && k == "profile"))
    {
        return Err(bad("the body has a member this request does not take"));
    }
    let Some(Value::String(person)) = body.remove("person") else {
        return Err(bad("`person` is required and is text"));
    };
    if !with_profile {
        return Ok((person, None));
    }
    let Some(Value::String(profile)) = body.remove("profile") else {
        return Err(bad("`profile` is required and is text"));
    };
    Ok((person, Some(profile)))
}

/// The problem a refusal about limits becomes, and its `Retry-After`. Every sentence is fixed: none holds a person.
pub(crate) fn limits_problem(refusal: &LimitsRefusal) -> (Problem, Option<u64>) {
    let (status, code, retry) = match refusal {
        LimitsRefusal::Disabled => (StatusCode::NOT_FOUND, Some("limits_disabled"), None),
        LimitsRefusal::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("limits_unavailable"),
            Some(crate::problem::RETRY_AFTER_UNAVAILABLE),
        ),
        // a refusal added later: a bug until it is mapped
        _ => (StatusCode::INTERNAL_SERVER_ERROR, None, None),
    };
    let problem = Problem::new(status, refusal.to_string());
    (
        match code {
            Some(code) => problem.with_code(code),
            None => problem,
        },
        retry,
    )
}
