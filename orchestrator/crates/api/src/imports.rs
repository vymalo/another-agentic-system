//! `POST /api/thread-imports` (`importThread`, `docs/api/thread-import-v1.md`): a person's own export file
//! becomes a new thread of the agent they name. The route is the internal path the forwarder of `orch-rpc`
//! calls; the contract is the procedure (`schema/chat/files.cstack`).
//!
//! The file is the body, read in chunks and stopped at [`orch_core::MAX_IMPORT_BYTES`] (a `413`
//! `too_large`, a body that lies about its length too). The rules are `orch_app::App::import_thread`'s
//! and `orch_core::read_export`'s; this module reads the request and writes the answer. **No word of the
//! file is logged or echoed**: a refusal names the rule, never a member of the file.

use axum::Extension;
use axum::Json;
use axum::extract::{Query, Request, State};
use axum::http::HeaderMap;
use orch_core::{AgentId, MAX_IMPORT_BYTES};
use orch_ports::{Ports, Principal};
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::attachments::{content_length, read_body, too_large};
use crate::problem::{ApiError, Problem};

/// The query of the route: the agent that continues the conversation, and an optional title.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportQuery {
    agent_id: String,
    title: Option<String>,
}

/// `ImportedThread` of the contract.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportedView {
    thread_id: orch_core::ThreadId,
    turns: u32,
    omitted: u32,
    cut: u32,
    truncated: bool,
}

/// `POST /api/thread-imports?agentId=…[&title=…]`: 200 with the thread made. 413 `too_large` for a file over
/// the bound, 400 for a file that is not an export or holds no message, 400 for an agent that is not listed, 403 without
/// `agent.invoke` for it or without `thread.write`.
pub(crate) async fn import_thread<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Query(query): Query<ImportQuery>,
    headers: HeaderMap,
    request: Request,
) -> Result<Json<ImportedView>, ApiError> {
    let max = MAX_IMPORT_BYTES as u64;
    if query.agent_id.trim().is_empty() {
        return Err(Problem::bad_request("an agent is needed")
            .with_code("bad_request")
            .into());
    }
    // the cheap half of the size rule: a body that says it is over the bound is not read
    if content_length(&headers).is_some_and(|declared| declared > max) {
        return Err(too_large(max));
    }
    let bytes = read_body(request.into_body(), max).await?;
    // boxed: the future of a request path, kept off the stack of a debug build
    let made = Box::pin(state.app.import_thread(
        &principal,
        &AgentId::new(query.agent_id.trim()),
        query.title.as_deref(),
        &bytes,
    ))
    .await?;
    Ok(Json(ImportedView {
        thread_id: made.thread_id,
        turns: made.turns,
        omitted: made.omitted,
        cut: made.cut,
        truncated: made.truncated,
    }))
}
