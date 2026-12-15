//! A call that is forwarded to a handler does not stack the handler's frames on the dispatcher's.
//!
//! A worker of the production runtime has tokio's default stack of 2 MiB. In a debug build the
//! generated dispatcher of the schema (`rpc_dispatch_inner`, one `match` arm per procedure) has a frame
//! of about 600 KiB that grows with every procedure the schema adds, and a handler of the HTTP edge
//! (`orch_surface_agui::run::run` is the deepest) needs more than a megabyte below it. Added up they
//! once passed 2 MiB, and the orchestrator aborted with "thread 'tokio-rt-worker' has overflowed its
//! stack" on the first run it served (the system e2e's restart spec, after the memory procedures were
//! added). The forwarder therefore runs the handler as a task of its own, which starts at the base of
//! a worker's stack: the depth is the larger of the two, not their sum.
//!
//! This test runs a call whose handler uses a known amount of stack on a thread whose stack holds
//! either part but not both, on a current-thread runtime. Without the task the process aborts on the
//! overflow. Keep a change that makes the dispatcher or the forwarder deeper under `STACK_BYTES`; do not
//! raise it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::hint::black_box;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{Method, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use orch_core::UserId;
use orch_ports::Principal;
use serde_json::{Value, json};
use tower::ServiceExt;

/// The stack of the thread the call runs on: more than the dispatcher's part of the call, less than
/// the dispatcher's part and the handler's together.
const STACK_BYTES: usize = 1280 * 1024;

/// What the handler uses: as much as a real handler of the edge (`run` and what it calls).
const HANDLER_BYTES: usize = 700 * 1024;

/// Uses `HANDLER_BYTES` of the stack, touching it so that it is not optimised away.
#[inline(never)]
fn use_the_stack() -> u8 {
    let mut frame = [0_u8; HANDLER_BYTES];
    for page in frame.chunks_mut(4096) {
        page[0] = 1;
    }
    black_box(&mut frame);
    frame
        .iter()
        .step_by(4096)
        .fold(0_u8, |sum, byte| sum.wrapping_add(*byte))
}

async fn heavy(_request: Request) -> Response {
    let touched = use_the_stack();
    axum::Json(json!({
        "id": "t1", "owner": "ada@example.org", "title": "t", "target": {"agentId": "plain"},
        "state": "queued", "createdAt": "2026-12-05T00:00:00Z", "updatedAt": "2026-12-05T00:00:00Z",
        "lastSeq": 0, "tools": {"touched": touched},
        "model": "deep", "reasoningEffort": "low",
    }))
    .into_response()
}

async fn identity(mut request: Request, next: Next) -> Response {
    request
        .extensions_mut()
        .insert(Principal::of(UserId::new("ada@example.org")));
    next.run(request).await
}

fn on_a_small_stack<F, Fut>(body: F)
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()>,
{
    std::thread::Builder::new()
        .name("small-stack".to_owned())
        .stack_size(STACK_BYTES)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(body());
        })
        .unwrap()
        .join()
        .expect("the small-stack thread panicked");
}

#[test]
fn a_forwarded_call_does_not_stack_the_handler_on_the_dispatcher() {
    on_a_small_stack(|| async {
        let internal = Router::new().route("/api/threads/{id}", any(heavy));
        let router = orch_rpc::chat_router(internal).layer(from_fn(identity));
        let request = Request::builder()
            .method(Method::POST)
            .uri("/rpc/procedure.patchThread")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json")
            .body(Body::from(
                serde_json::to_vec(&json!({"threadId": "t1", "body": {"title": "t"}})).unwrap(),
            ))
            .unwrap();
        let response = router.oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
        let answer: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(answer["id"], "t1");
    });
}
