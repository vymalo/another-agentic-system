//! `POST /api/threads/{id}/members` (`addTeamMember`) and `DELETE /api/threads/{id}/members/{name}`
//! (`removeTeamMember`, ADR 0074 decision 14): the owner of a team thread adds a member or takes one
//! off while it runs. The routes are the internal paths the forwarder of `orch-rpc` calls; the contract
//! is the procedures (`schema/chat/teams.cstack`).
//!
//! The rules are `orch_core::check_new_member` and the ledger's; the application is
//! `orch_app::App::add_team_member` and `remove_team_member`. **The role is the person's text**: a
//! body that does not parse is answered in fixed words and no refusal quotes it. Both answer with the
//! roster, `no-store`.

use axum::Extension;
use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::Response;
use orch_app::TeamRosterView;
use orch_core::TeamMemberInput;
use orch_ports::{Ports, Principal};
use serde::Serialize;

use crate::ApiState;
use crate::links::no_store;
use crate::problem::{ApiError, Problem};
use crate::routes::parse_thread_id;

type ApiResult<T> = Result<T, ApiError>;

/// A member is a name, an agent, a role of at most 280 characters: a kilobyte is far over it.
const MAX_REQUEST_BYTES: usize = 8 * 1024;

/// `RosterMember` of the contract.
#[derive(Serialize)]
pub(crate) struct MemberView {
    name: String,
    agent: String,
    role: String,
}

/// `TeamRoster` of the contract.
#[derive(Serialize)]
pub(crate) struct RosterView {
    #[serde(skip_serializing_if = "Option::is_none")]
    lead: Option<String>,
    members: Vec<MemberView>,
}

impl RosterView {
    pub(crate) fn of(roster: &TeamRosterView) -> Self {
        RosterView {
            lead: roster.lead.as_ref().map(|n| n.as_str().to_owned()),
            members: roster
                .members
                .iter()
                .map(|m| MemberView {
                    name: m.name.as_str().to_owned(),
                    agent: m.agent.as_str().to_owned(),
                    role: m.role.clone(),
                })
                .collect(),
        }
    }
}

fn bad_request(detail: &str) -> ApiError {
    Problem::bad_request(detail).with_code("bad_request").into()
}

fn require_json(request: &Request) -> ApiResult<()> {
    let json = request
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|essence| essence.trim().eq_ignore_ascii_case("application/json"));
    if json {
        Ok(())
    } else {
        Err(Problem::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "the body is application/json",
        )
        .into())
    }
}

/// `POST /api/threads/{id}/members` (`addTeamMember`): 200 with the roster. 415, 400 for a body that is
/// not a member or a member the rules refuse (the preset's `bad_member_*` codes), 404 for a thread that
/// is not the caller's, 422 `not_team_thread` and `member_agent_refused`, 409 `member_taken` and
/// `team_full`.
pub(crate) async fn add<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    require_json(&request)?;
    let bytes = axum::body::to_bytes(request.into_body(), MAX_REQUEST_BYTES)
        .await
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    let input: TeamMemberInput = serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not a member of a team"))?;
    let roster = state
        .app
        .add_team_member(&principal, thread, &input)
        .await?;
    Ok(no_store(StatusCode::OK, RosterView::of(&roster)))
}

/// `DELETE /api/threads/{id}/members/{name}` (`removeTeamMember`): 200 with the roster. 404 for a
/// thread that is not the caller's, 422 `not_team_thread`, 409 `no_such_member`, `lead_member` and
/// `team_too_small`.
pub(crate) async fn remove<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, name)): Path<(String, String)>,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let roster = state
        .app
        .remove_team_member(&principal, thread, &name)
        .await?;
    Ok(no_store(StatusCode::OK, RosterView::of(&roster)))
}

/// The roster of a thread the caller has read, as the contract's `Thread.team` says it: `None` for a
/// thread that is no team's.
pub(crate) async fn of_thread<P: Ports>(
    state: &ApiState<P>,
    thread: orch_core::ThreadId,
) -> ApiResult<Option<RosterView>> {
    Ok(state
        .app
        .team_roster(thread)
        .await?
        .map(|roster| RosterView::of(&roster)))
}
