//! The generated dispatcher of each module of the chat schema, and of the public schema, fits a small stack.
//!
//! `rpc_dispatch_inner` is one `match` arm per procedure, so its frame grows with the procedures of a
//! module. One worker of the production runtime has 2 MiB. This test runs one call of each module on a
//! thread with a stack of `BUDGET_BYTES`, half of that, on a current-thread runtime, with a handler
//! that uses almost no stack. A dispatcher whose frame passes the budget overflows the thread and
//! aborts the test process. Do not raise `BUDGET_BYTES`; split the module (ADR 0125) instead: `tests/schema_modules.rs`
//! keeps each at 40 procedures or fewer.
//! `tests/stack_headroom.rs` is the other guard: the handler's frames are not stacked on these.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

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

/// The id of the thread every handler here answers.
const THREAD: &str = "0192b3a4-0000-7000-8000-000000000001";

/// The most stack a module's dispatcher may need: half of a worker's 2 MiB.
const BUDGET_BYTES: usize = 1024 * 1024;

async fn light(_request: Request) -> Response {
    axum::Json(json!({
        "id": THREAD, "owner": "ada@example.org", "title": "t", "target": {"agentId": "plain"},
        "state": "queued", "createdAt": "2026-12-05T00:00:00Z", "updatedAt": "2026-12-05T00:00:00Z",
        "lastSeq": 0, "tools": {},
        "model": "deep", "reasoningEffort": "low",
    }))
    .into_response()
}

async fn public_auth(_request: Request) -> Response {
    axum::Json(json!({"issuer": "https://issuer.example", "clientId": "web", "scope": "openid"}))
        .into_response()
}

async fn identity(mut request: Request, next: Next) -> Response {
    request
        .extensions_mut()
        .insert(Principal::of(UserId::new("ada@example.org")));
    next.run(request).await
}

/// Runs `call` on a thread of `BUDGET_BYTES` and returns the status and body it answered.
fn on_the_budget<F, Fut>(call: F) -> (StatusCode, Value)
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = (StatusCode, Value)>,
{
    std::thread::Builder::new()
        .name("dispatcher-budget".to_owned())
        .stack_size(BUDGET_BYTES)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(call())
        })
        .unwrap()
        .join()
        .expect("the budget thread panicked")
}

async fn answer(router: Router, method: Method, uri: &str, body: Body) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json")
        .body(body)
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, value)
}

/// One call of a procedure of a chat module, answered by a handler that returns `answer`, on the budget thread.
fn chat_call(
    procedure: &str,
    route: &'static str,
    args: Value,
    answer_with: Value,
) -> (StatusCode, Value) {
    let uri = format!("/rpc/procedure.{procedure}");
    on_the_budget(move || async move {
        let internal = Router::new().route(
            route,
            any(move || {
                let value = answer_with.clone();
                async move { axum::Json(value) }
            }),
        );
        let router = orch_rpc::chat_router(internal).layer(from_fn(identity));
        let json = serde_json::to_vec(&args).unwrap();
        answer(router, Method::POST, &uri, Body::from(json)).await
    })
}

#[test]
fn the_conversation_dispatcher_fits_the_budget() {
    let (status, body) = on_the_budget(|| async {
        let internal = Router::new().route("/api/threads/{id}", any(light));
        let router = orch_rpc::chat_router(internal).layer(from_fn(identity));
        let json =
            serde_json::to_vec(&json!({"threadId": THREAD, "body": {"title": "t"}})).unwrap();
        answer(
            router,
            Method::POST,
            "/rpc/procedure.patchThread",
            Body::from(json),
        )
        .await
    });
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["id"], THREAD);
}

#[test]
fn the_collab_dispatcher_fits_the_budget() {
    let (status, body) = chat_call(
        "listTeams",
        "/api/teams",
        json!({}),
        json!({"limit": 8, "held": 0, "items": []}),
    );
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["limit"], 8);
}

#[test]
fn the_agents_dispatcher_fits_the_budget() {
    let (status, body) = chat_call("listAgents", "/api/agents", json!({}), json!([]));
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!([]));
}

#[test]
fn the_identity_dispatcher_fits_the_budget() {
    let (status, body) = chat_call(
        "listBlocks",
        "/api/admin/blocks",
        json!({}),
        json!({"blocks": []}),
    );
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["blocks"], json!([]));
}

#[test]
fn the_projects_dispatcher_fits_the_budget() {
    let (status, body) = chat_call("listProjects", "/api/projects", json!({}), json!([]));
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!([]));
}

#[test]
fn the_files_dispatcher_fits_the_budget() {
    let none = json!({"files": [], "total": 0, "totalBytes": 0, "truncated": false});
    let (status, body) = chat_call("listMyFiles", "/api/me/files", json!({}), none);
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["files"], json!([]));
}

#[test]
fn the_public_dispatcher_fits_the_budget() {
    let (status, body) = on_the_budget(|| async {
        let internal = Router::new().route("/api/public/auth", any(public_auth));
        let router = orch_rpc::public_router(internal);
        answer(
            router,
            Method::POST,
            "/rpc/procedure.getPublicAuth",
            Body::from("{}"),
        )
        .await
    });
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["clientId"], "web");
}
