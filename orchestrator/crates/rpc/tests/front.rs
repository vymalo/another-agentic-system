//! The front of the chat schema (`src/front.rs`): `/rpc/...` over five module routers (ADR 0125, amended 2026-12-19).
//!
//! A call of one op goes to its module, a name no module holds gets CrateStack's own 404, and `/rpc/batch` holds the
//! operations of one module: a batch of two is refused with a 400 before any frame runs.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{Method, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::Response;
use axum::routing::any;
use orch_core::UserId;
use orch_ports::Principal;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn identity(mut request: Request, next: Next) -> Response {
    request
        .extensions_mut()
        .insert(Principal::of(UserId::new("ada@example.org")));
    next.run(request).await
}

/// The handlers behind two modules: `listAgents` (agents) and `listBlocks` (identity).
fn router() -> Router {
    let internal = Router::new()
        .route("/api/agents", any(|| async { axum::Json(json!([])) }))
        .route(
            "/api/admin/blocks",
            any(|| async { axum::Json(json!({"blocks": []})) }),
        );
    orch_rpc::chat_router(internal).layer(from_fn(identity))
}

async fn send(media: &str, uri: &str, body: Vec<u8>) -> (StatusCode, Value, String) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header(header::CONTENT_TYPE, media)
        .header(header::ACCEPT, "application/json")
        .body(Body::from(body))
        .unwrap();
    let response = router().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        text,
    )
}

fn frames(ops: &[&str]) -> Vec<Value> {
    ops.iter()
        .enumerate()
        .map(|(id, op)| json!({"id": id + 1, "op": format!("procedure.{op}"), "input": {}}))
        .collect()
}

#[tokio::test]
async fn a_call_goes_to_the_module_that_holds_its_op() {
    for (op, answer) in [
        ("listAgents", json!([])),
        ("listBlocks", json!({"blocks": []})),
    ] {
        let (status, body, text) = send(
            "application/json",
            &format!("/rpc/procedure.{op}"),
            b"{}".to_vec(),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{text}");
        assert_eq!(body, answer);
    }
}

#[tokio::test]
async fn a_name_no_module_holds_gets_cratestacks_own_404() {
    let (status, _, text) =
        send("application/json", "/rpc/procedure.nothing", b"{}".to_vec()).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{text}");
    assert!(
        text.contains("unknown RPC op `procedure.nothing`"),
        "{text}"
    );
}

#[tokio::test]
async fn a_batch_of_one_module_is_served() {
    let body = serde_json::to_vec(&frames(&["listAgents", "listAgents"])).unwrap();
    let (status, answer, text) = send("application/json", "/rpc/batch", body).await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert_eq!(answer.as_array().unwrap().len(), 2, "{text}");
    assert!(
        answer
            .as_array()
            .unwrap()
            .iter()
            .all(|frame| frame["output"] == json!([])),
        "{text}"
    );
}

#[tokio::test]
async fn a_batch_of_two_modules_is_refused_before_any_frame_runs() {
    let ops = frames(&["listAgents", "listBlocks"]);
    let mut cbor = Vec::new();
    ciborium::into_writer(&ops, &mut cbor).unwrap();
    let mut seq = Vec::new();
    for frame in &ops {
        ciborium::into_writer(frame, &mut seq).unwrap();
    }
    for (media, body) in [
        ("application/json", serde_json::to_vec(&ops).unwrap()),
        ("application/cbor", cbor),
        ("application/cbor-seq", seq),
    ] {
        let (status, _, text) = send(media, "/rpc/batch", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{media}: {text}");
        assert!(
            text.contains("a batch holds the operations of one module")
                && text.contains("listBlocks")
                && text.contains("agents"),
            "{media}: {text}"
        );
    }
}

#[tokio::test]
async fn an_unknown_op_in_a_batch_is_a_frame_error_and_does_not_make_it_mixed() {
    let body = serde_json::to_vec(&frames(&["listAgents", "nothing"])).unwrap();
    let (status, answer, text) = send("application/json", "/rpc/batch", body).await;
    assert_eq!(status, StatusCode::OK, "{text}");
    let answer = answer.as_array().unwrap();
    assert_eq!(answer[0]["output"], json!([]), "{text}");
    assert!(answer[1]["error"].is_object(), "{text}");
}

#[tokio::test]
async fn a_body_the_front_cannot_read_is_the_modules_to_refuse() {
    let (status, _, text) = send("application/json", "/rpc/batch", b"not a batch".to_vec()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{text}");
}
