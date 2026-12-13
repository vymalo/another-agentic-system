//! `POST /api/threads/{id}/checkpoints/{n}` (`decideCheckpoint`, ADR 0074 decision 11, amended
//! 2026-12-13): the person continues the checkpoint of a team that waits for them. The route is the
//! internal path the forwarder of `orch-rpc` calls; the contract is the procedure
//! (`schema/chat/teams.cstack`).
//!
//! The rules are `orch_core::TeamLedger::decide_checkpoint` and the application is
//! `orch_app::App::decide_checkpoint`; this module reads the request and writes the answer. **No
//! word of a reason is logged or echoed**: a body that does not parse is answered in fixed words,
//! and the sentences of a refusal hold a number and a code, never the member's text.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use orch_core::CheckpointDecision;
use orch_ports::{Ports, Principal};
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::problem::{ApiError, Problem};
use crate::routes::parse_thread_id;

type ApiResult<T> = Result<T, ApiError>;

/// The largest request body: an answer is one word.
const MAX_REQUEST_BYTES: usize = 1024;

/// The person's answer (`CheckpointAnswer` of the contract).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    decision: Choice,
}

/// `CheckpointChoice` of the contract: what a person may answer.
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Choice {
    Continue,
}

/// What was written (`CheckpointDecided` of the contract).
#[derive(Serialize)]
pub(crate) struct Decided {
    checkpoint: u32,
    decision: Choice,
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

/// `POST /api/threads/{id}/checkpoints/{n}` (`decideCheckpoint`): 200 with what was written. 415,
/// 400 for a body or a number that is not of this route, 404 for a thread that is not the caller's,
/// 422 `not_team_thread`, 409 `no_pending_checkpoint` and `stale_checkpoint`.
pub(crate) async fn decide<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, checkpoint)): Path<(String, String)>,
    request: Request,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let checkpoint: u32 = checkpoint
        .parse()
        .map_err(|_| bad_request("a checkpoint number is a whole number"))?;
    require_json(&request)?;
    let bytes = axum::body::to_bytes(request.into_body(), MAX_REQUEST_BYTES)
        .await
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    let answer: Answer = serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not the answer to a checkpoint"))?;
    let decision = match answer.decision {
        Choice::Continue => CheckpointDecision::Continue,
    };
    let done = state
        .app
        .decide_checkpoint(&principal, thread, checkpoint, decision)
        .await?;
    Ok(Json(Decided {
        checkpoint: done.checkpoint,
        decision: match done.decision {
            CheckpointDecision::Continue => Choice::Continue,
        },
    })
    .into_response())
}
