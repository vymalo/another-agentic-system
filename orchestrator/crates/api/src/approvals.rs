//! The handlers behind the procedures `answerApproval` and `listPendingApprovals`
//! (`approvals/v1`, ADR 0135). The procedures are the API (ADR 0133); these routes are what they
//! forward to.
//!
//! | Route | Procedure | Needs | Success |
//! |---|---|---|---|
//! | `POST /api/threads/{id}/approvals/{callId}` | `answerApproval` | `thread.write`, the owner | 200 `{callId, decision, seq}` |
//! | `GET /api/threads/{id}/approvals` | `listPendingApprovals` | `thread.read`, the owner | 200, a list |
//!
//! The decision reaches the agent typed, by call id. Another person's thread is a 404. A `reason`
//! is the person's text: it is never logged or echoed in a refusal. Every answer is `no-store`.

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use orch_app::{AppError, ApplyOutcome};
use orch_core::{EventKind, Input, ToolApprovalDecision};
use orch_ports::{Ports, Principal};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::ApiState;
use crate::extract::ApiJson;
use crate::links::{no_store, to_the_end};
use crate::problem::ApiError;
use crate::routes::parse_thread_id;

type ApiResult<T> = Result<T, ApiError>;

/// Contract `ApprovalAnswerRequest`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Body {
    decision: String,
    reason: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answered {
    call_id: String,
    decision: &'static str,
    seq: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pending {
    call_id: String,
    tool: String,
    question: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    arguments: Option<Map<String, Value>>,
    arguments_cut: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    run: Option<String>,
    seq: i64,
    at: String,
}

/// `POST /api/threads/{id}/approvals/{callId}` (`answerApproval`): 200 with what was written. 404 for a
/// thread that is not the caller's, 400 for a decision that is not `allow` or `refuse`, a `reason`
/// with `allow` or over its bound, 409 `approval_answered`, `approval_not_waiting`, `approval_pending`
/// and `approval_of_helper`.
pub(crate) async fn answer<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, call_id)): Path<(String, String)>,
    ApiJson(body): ApiJson<Body>,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let (decision, word) = match (body.decision.as_str(), body.reason) {
        ("allow", None) => (ToolApprovalDecision::Allow, "allow"),
        ("allow", Some(_)) => {
            return Err(AppError::Invalid("a reason goes with a refusal only".to_owned()).into());
        }
        ("refuse", reason) => (ToolApprovalDecision::Refuse { reason }, "refuse"),
        _ => {
            return Err(AppError::Invalid("`decision` is one of allow, refuse".to_owned()).into());
        }
    };
    let input = Input::Approval {
        user: principal.user.clone(),
        call_id: call_id.clone(),
        decision,
        // set by `submit` from the job's tier and the person's role
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
    };
    // a write of a person's decision is not cut short by a client that hangs up
    let app = std::sync::Arc::clone(&state.app);
    let who = principal.clone();
    let seq = to_the_end(async move {
        match app.submit(&who, thread, input, None).await? {
            ApplyOutcome::Applied { events, .. } => events
                .into_iter()
                .find(|e| e.kind() == EventKind::ToolApprovalAnswered)
                .map(|e| e.seq)
                .ok_or_else(|| AppError::internal("the answer is missing from its commit")),
            ApplyOutcome::Duplicate | ApplyOutcome::Fenced => Err(AppError::internal(
                "an answer without a key or a lease was reported as a duplicate or fenced",
            )),
        }
    })
    .await?;
    Ok(no_store(
        StatusCode::OK,
        Answered {
            call_id,
            decision: word,
            seq,
        },
    ))
}

/// `GET /api/threads/{id}/approvals` (`listPendingApprovals`): 200 with the calls that wait. 404 for a
/// thread that is not the caller's.
pub(crate) async fn pending<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let found = state.app.pending_approvals(&principal, thread).await?;
    let list: Vec<Pending> = found
        .into_iter()
        .map(|p| Pending {
            call_id: p.asked.call_id,
            tool: p.asked.tool,
            question: p.asked.question,
            arguments: p.asked.arguments,
            arguments_cut: p.asked.arguments_cut,
            run: p.asked.run,
            seq: p.seq,
            at: p.at.to_string(),
        })
        .collect();
    Ok(no_store(StatusCode::OK, list))
}
