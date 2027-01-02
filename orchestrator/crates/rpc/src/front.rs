//! The front of the chat schema: one `/rpc/...` space over six module routers (ADR 0125).
//!
//! Each module of `chat.cstack` is its own CrateStack schema with its own router, because the generated dispatcher of a
//! schema has one stack frame that grows with its procedures. Two module routers cannot be merged at one prefix, so this
//! router sits in front of them and hands each call to the module that serves it:
//!
//! - `POST /rpc/{op_id}` and `/rpc/subscribe/{op_id}` go to the module whose table holds the op. A name no table holds
//!   goes to the identity module, which answers CrateStack's own `unknown RPC op` 404.
//! - `POST /rpc/batch` goes to the module of its operations. A batch of operations of two modules is refused with a 400
//!   before any frame runs. A frame that names no known op does not count: the module answers it with a 404 frame.
//!
//! The request is passed on as it is, so the module sees the same path, headers and extensions (the caller's
//! `Principal`) as it did when it was the only router.

use axum::Router;
use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use cratestack::{CborCodec, CodecSet, CratestackError, JsonCodec};
use serde::Deserialize;
use tower::ServiceExt;

use crate::error::bad_request;
use crate::registry::Module;

/// The one member of a batch frame that picks a module.
#[derive(Deserialize)]
struct Frame {
    op: String,
}

#[derive(Clone)]
struct Front {
    conversation: Router,
    collab: Router,
    agents: Router,
    identity: Router,
    projects: Router,
    files: Router,
    codec: CodecSet<CborCodec, JsonCodec>,
}

impl Front {
    fn router(&self, module: Module) -> Router {
        match module {
            Module::Conversation => self.conversation.clone(),
            Module::Collab => self.collab.clone(),
            Module::Agents => self.agents.clone(),
            Module::Identity => self.identity.clone(),
            Module::Projects => self.projects.clone(),
            Module::Files => self.files.clone(),
        }
    }

    async fn send(&self, module: Module, request: Request) -> Response {
        match self.router(module).oneshot(request).await {
            Ok(response) => response,
            Err(never) => match never {},
        }
    }
}

/// The router that serves `/rpc/...` over the six module routers, in the order of [`Module::ALL`].
pub(crate) fn front(
    conversation: Router,
    collab: Router,
    agents: Router,
    identity: Router,
    projects: Router,
    files: Router,
) -> Router {
    let state = Front {
        conversation,
        collab,
        agents,
        identity,
        projects,
        files,
        codec: CodecSet::new(CborCodec, JsonCodec),
    };
    Router::new()
        .route("/rpc/batch", post(batch))
        .route("/rpc/subscribe/{op_id}", get(by_op).post(by_op))
        .route("/rpc/{op_id}", post(by_op))
        .with_state(state)
}

/// A call of one op: to the module that holds it.
async fn by_op(
    State(front): State<Front>,
    Path(mut params): Path<Vec<String>>,
    request: Request,
) -> Response {
    let op_id = params.pop().unwrap_or_default();
    let module = Module::of_op(&op_id).unwrap_or(Module::Identity);
    front.send(module, request).await
}

/// A batch: to the module of its operations, or refused when they are of more than one.
async fn batch(State(front): State<Front>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, crate::MAX_BODY_BYTES).await else {
        return (StatusCode::PAYLOAD_TOO_LARGE, "length limit exceeded").into_response();
    };
    let module = match module_of_batch(&parts.headers, &bytes) {
        Ok(module) => module.unwrap_or(Module::Identity),
        Err(error) => {
            return cratestack::rpc::encode_rpc_error(&front.codec, &parts.headers, &error);
        }
    };
    let request = Request::from_parts(parts, axum::body::Body::from(bytes));
    front.send(module, request).await
}

/// The module of a batch's operations: `None` when no frame names a known op (or the body is not a batch the front can
/// read, which the module then refuses in its own words).
fn module_of_batch(
    headers: &http::HeaderMap,
    body: &[u8],
) -> Result<Option<Module>, CratestackError> {
    let mut found: Option<Module> = None;
    for op in ops_of(headers, body).unwrap_or_default() {
        let Some(module) = Module::of_op(&op) else {
            continue;
        };
        match found {
            Some(first) if first != module => {
                return Err(bad_request(format!(
                    "a batch holds the operations of one module: `{}` is in `{}` and the batch also holds one of `{}`",
                    op.trim_start_matches("procedure."),
                    module.name(),
                    first.name(),
                )));
            }
            _ => found = Some(module),
        }
    }
    Ok(found)
}

/// The `op` of each frame, read from the body as the module will read it; `None` when it is not readable.
fn ops_of(headers: &http::HeaderMap, body: &[u8]) -> Option<Vec<String>> {
    let media = headers
        .get(CONTENT_TYPE)?
        .to_str()
        .ok()?
        .split(';')
        .next()?
        .trim()
        .to_ascii_lowercase();
    match media.as_str() {
        "application/json" => serde_json::from_slice::<Vec<Frame>>(body)
            .ok()
            .map(|frames| frames.into_iter().map(|frame| frame.op).collect()),
        "application/cbor" => ciborium::from_reader::<Vec<Frame>, _>(body)
            .ok()
            .map(|frames| frames.into_iter().map(|frame| frame.op).collect()),
        "application/cbor-seq" => {
            let mut rest = body;
            let mut ops = Vec::new();
            while !rest.is_empty() {
                let frame: Frame = ciborium::from_reader(&mut rest).ok()?;
                ops.push(frame.op);
            }
            Some(ops)
        }
        _ => None,
    }
}
