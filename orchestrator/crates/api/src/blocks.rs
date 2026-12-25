//! The handlers behind the procedures of the kill switch (issue #295), over [`orch_app::App`]. The procedures
//! are the API (`blockPerson`, `unblockPerson`, `listBlocks`; ADR 0133: procedures, not REST); these routes are
//! the implementation they forward to.
//!
//! | Route | Procedure | Needs | Success |
//! |---|---|---|---|
//! | `POST /api/admin/blocks` | `blockPerson` | `admin` | 204 |
//! | `POST /api/admin/blocks/lift` | `unblockPerson` | `admin` | 204 |
//! | `GET /api/admin/blocks` | `listBlocks` | `admin` | 200 `{blocks: [{id, person, reason, blockedBy, blockedAt, state, liftedAt?, liftedBy?, liftReason?}]}` |
//!
//! The person's key is in the **body**, never in the path, so that no request line, log or cache key holds
//! it. The body is read without serde's messages, an unknown member is refused without naming it, and every
//! refusal of the body is a fixed sentence. Every answer is `no-store`. A deployment with no `killSwitch`
//! section answers each route 404 `kill_switch_disabled`.

use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_app::{App, BlockRefusal};
use orch_core::{AccountId, UserId};
use orch_ports::{Block, Ports, Principal};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::ApiState;
use crate::links::{no_store, to_the_end};
use crate::problem::{ApiError, Problem};
use crate::user_tools::SecretBody;

type ApiResult<T> = Result<T, ApiError>;

/// Contract `BlockView`: what an operator sees of a block.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BlockView<'a> {
    id: String,
    person: &'a str,
    reason: &'a str,
    blocked_by: &'a str,
    blocked_at: String,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    lifted_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lifted_by: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lift_reason: Option<&'a str>,
}

impl<'a> BlockView<'a> {
    fn of(block: &'a Block) -> Self {
        BlockView {
            id: block.id.to_string(),
            person: block.person.as_str(),
            reason: block.reason.as_str(),
            blocked_by: block.blocked_by.as_str(),
            blocked_at: block.blocked_at.to_string(),
            state: if block.lifted.is_some() {
                "lifted"
            } else {
                "standing"
            },
            lifted_at: block.lifted.as_ref().map(|l| l.at.to_string()),
            lifted_by: block.lifted.as_ref().map(|l| l.by.as_str()),
            lift_reason: block.lifted.as_ref().map(|l| l.reason.as_str()),
        }
    }
}

#[derive(Serialize)]
struct Listed<'a> {
    blocks: Vec<BlockView<'a>>,
}

/// `POST /api/admin/blocks` (`blockPerson`): 204. 403 without `admin`, 404 `kill_switch_disabled`, 409
/// `already_blocked`, 400 for a bad key or reason, 503 `kill_switch_unavailable`.
pub(crate) async fn block<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(body): SecretBody,
) -> ApiResult<Response> {
    let (person, reason) = parse(body)?;
    let app = Arc::clone(&state.app);
    to_the_end(async move { app.block_person(&principal, &person, &reason).await }).await?;
    Ok(no_content())
}

/// `POST /api/admin/blocks/lift` (`unblockPerson`): 204. 404 for a person with no standing block.
pub(crate) async fn lift<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(body): SecretBody,
) -> ApiResult<Response> {
    let (person, reason) = parse(body)?;
    let app = Arc::clone(&state.app);
    to_the_end(async move { app.unblock_person(&principal, &person, &reason).await }).await?;
    Ok(no_content())
}

/// `GET /api/admin/blocks` (`listBlocks`): the newest blocks, standing and lifted.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let listed = state.app.list_blocks(&principal).await?;
    Ok(no_store(
        StatusCode::OK,
        Listed {
            blocks: listed.iter().map(BlockView::of).collect(),
        },
    ))
}

#[derive(Serialize)]
struct Switched {
    changed: bool,
}

/// Blocks a person, or lifts the block, for the service an operator's staff use, on the internal listener. **It
/// authenticates nobody**: mount it only behind `orch_credential_broker::block_router`, which lets that one
/// service through. `block` blocks, else it lifts; `by` is the staff member, for the record.
///
/// 200 `{changed}`: `false` when the person was in that state already, so the service may ask again. Every other
/// status means the switch is not known to be done: 400 for a bad reason or a person who names themselves, 404
/// `kill_switch_disabled`, and 503 when something it needs cannot be reached.
pub async fn switch_block_for_service<P: Ports>(
    app: Arc<App<P>>,
    block: bool,
    person: AccountId,
    by: UserId,
    reason: String,
) -> Response {
    let done = to_the_end(async move {
        if block {
            app.block_person_for_service(&by, &person, &reason).await
        } else {
            app.unblock_person_for_service(&by, &person, &reason).await
        }
    })
    .await;
    match done {
        Ok(changed) => no_store(StatusCode::OK, Switched { changed }),
        Err(refused) => refused.into_response(),
    }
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

/// `{person, reason}`: both text, nothing else.
fn parse(mut body: Map<String, Value>) -> Result<(String, String), Problem> {
    if body.keys().any(|k| k != "person" && k != "reason") {
        return Err(bad("the body has a member this request does not take"));
    }
    let Some(Value::String(person)) = body.remove("person") else {
        return Err(bad("`person` is required and is text"));
    };
    let Some(Value::String(reason)) = body.remove("reason") else {
        return Err(bad("`reason` is required and is text"));
    };
    Ok((person, reason))
}

/// The problem a refusal about the kill switch becomes, and its `Retry-After`. Every sentence is fixed: none
/// holds a person or a reason.
pub(crate) fn block_problem(refusal: &BlockRefusal) -> (Problem, Option<u64>) {
    let (status, code, retry) = match refusal {
        BlockRefusal::Disabled => (StatusCode::NOT_FOUND, Some("kill_switch_disabled"), None),
        BlockRefusal::Blocked => (StatusCode::FORBIDDEN, Some("person_blocked"), None),
        BlockRefusal::AlreadyBlocked => (StatusCode::CONFLICT, Some("already_blocked"), None),
        BlockRefusal::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("kill_switch_unavailable"),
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
