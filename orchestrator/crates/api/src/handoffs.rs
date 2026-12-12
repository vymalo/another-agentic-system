//! `POST /api/threads/{id}/handoffs/{n}` (`decideHandoff`, ADR 0074 decision 10, amended 2026-12-12): the
//! person answers the hand-off of a team that waits for them. The route is the internal path the
//! forwarder of `orch-rpc` calls; the contract is the procedure (`schema/chat/teams.cstack`).
//!
//! The rules are `orch_core::TeamLedger::decide` and the application is
//! `orch_app::App::decide_handoff`; this module reads the request and writes the answer. **No word of
//! a note is logged or echoed**: a body that does not parse is answered in fixed words, and the
//! sentences of a refusal hold a number and a code, never the member's text or the person's.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use orch_core::{HandoffDecision, MAX_MEMBERS, MemberName};
use orch_ports::{Ports, Principal};
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::problem::{ApiError, Problem};
use crate::routes::parse_thread_id;

type ApiResult<T> = Result<T, ApiError>;

/// The largest request body: a note is at most 8 KiB and a redirect names at most eight members.
const MAX_REQUEST_BYTES: usize = 32 * 1024;

/// The person's answer (`HandoffAnswer` of the contract).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    decision: Choice,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    to: Option<Vec<String>>,
}

/// `HandoffChoice` of the contract: what a person may answer. `auto` and `expired` are a timer's.
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Choice {
    Approve,
    Edit,
    Redirect,
    Stop,
}

/// What was written (`HandoffDecided` of the contract).
#[derive(Serialize)]
pub(crate) struct Decided {
    proposal: u32,
    decision: Choice,
    to: Vec<String>,
    capped: bool,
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

/// The decision a body says, and nothing else: a note only with `edit`, members only with `redirect`.
fn decision_of(answer: Answer) -> ApiResult<HandoffDecision> {
    match (answer.decision, answer.note, answer.to) {
        (Choice::Approve, None, None) => Ok(HandoffDecision::Approve),
        (Choice::Stop, None, None) => Ok(HandoffDecision::Stop),
        (Choice::Edit, Some(note), None) => Ok(HandoffDecision::Edit { note }),
        (Choice::Redirect, None, Some(names)) => {
            if names.len() > MAX_MEMBERS {
                return Err(orch_app::AppError::arrangement("bad_redirect").into());
            }
            let to = names
                .iter()
                .map(|name| MemberName::new(name))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| ApiError::from(orch_app::AppError::arrangement("bad_redirect")))?;
            Ok(HandoffDecision::Redirect { to })
        }
        (Choice::Edit, None, _) => Err(bad_request("an edit carries the note")),
        (Choice::Redirect, _, None) => Err(bad_request("a redirect carries the members")),
        _ => Err(bad_request(
            "a note goes with an edit and members with a redirect, and nothing else carries either",
        )),
    }
}

fn choice_of(decision: &HandoffDecision) -> Choice {
    match decision {
        HandoffDecision::Edit { .. } => Choice::Edit,
        HandoffDecision::Redirect { .. } => Choice::Redirect,
        HandoffDecision::Stop => Choice::Stop,
        HandoffDecision::Approve | HandoffDecision::Auto | HandoffDecision::Expired => {
            Choice::Approve
        }
    }
}

/// `POST /api/threads/{id}/handoffs/{n}` (`decideHandoff`): 200 with what was written. 415, 400 for a
/// body or a number that is not of this route, 404 for a thread that is not the caller's, 422
/// `not_team_thread` and `bad_redirect`, 409 `no_pending_handoff` and `stale_handoff`.
pub(crate) async fn decide<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, proposal)): Path<(String, String)>,
    request: Request,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let proposal: u32 = proposal
        .parse()
        .map_err(|_| bad_request("a hand-off number is a whole number"))?;
    require_json(&request)?;
    let bytes = axum::body::to_bytes(request.into_body(), MAX_REQUEST_BYTES)
        .await
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    let answer: Answer = serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not the answer to a hand-off"))?;
    let decision = decision_of(answer)?;
    let done = state
        .app
        .decide_handoff(&principal, thread, proposal, decision)
        .await?;
    Ok(Json(Decided {
        proposal: done.proposal,
        decision: choice_of(&done.decision),
        to: done.to.iter().map(|n| n.as_str().to_owned()).collect(),
        capped: done.capped,
    })
    .into_response())
}
