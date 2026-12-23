//! The layer on a router: a signed call of an agent passes with its identity; everything else is refused before the handler.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use axum::http::StatusCode;
use common::{AUDIENCE, NOW, PATH, call, rig, text};
use tower::ServiceExt;

#[tokio::test]
async fn a_signed_call_of_an_agent_reaches_the_handler_with_its_name_and_the_same_body() {
    let (rig, signer) = rig("agent", "another-agents/chat").await;
    let body = r#"{"jsonrpc":"2.0","method":"tools/list"}"#;
    let sig = signer.request_signature(AUDIENCE, "POST", PATH, None, body.as_bytes(), NOW);
    let response = rig.app.oneshot(call(Some(&sig), body)).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(text(response).await, format!("another-agents/chat|{body}"));
}

#[tokio::test]
async fn a_call_with_no_signature_is_refused() {
    let (rig, _) = rig("agent", "another-agents/chat").await;
    let response = rig.app.oneshot(call(None, "{}")).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_body_that_is_not_the_one_signed_is_refused() {
    let (rig, signer) = rig("agent", "another-agents/chat").await;
    let sig = signer.request_signature(AUDIENCE, "POST", PATH, None, b"{}", NOW);
    let response = rig
        .app
        .oneshot(call(Some(&sig), r#"{"changed":true}"#))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_signature_made_for_another_audience_or_path_is_refused() {
    let (rig, signer) = rig("agent", "another-agents/chat").await;
    let other_audience = signer.request_signature("gateway", "POST", PATH, None, b"{}", NOW);
    let response = rig
        .app
        .clone()
        .oneshot(call(Some(&other_audience), "{}"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let other_path = signer.request_signature(AUDIENCE, "POST", "/elsewhere", None, b"{}", NOW);
    let response = rig
        .app
        .oneshot(call(Some(&other_path), "{}"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_signer_that_is_not_an_agent_is_refused() {
    for kind in ["orchestrator", "phone", "web"] {
        let (rig, signer) = rig(kind, "ns/sa").await;
        let sig = signer.request_signature(AUDIENCE, "POST", PATH, None, b"{}", NOW);
        let response = rig.app.oneshot(call(Some(&sig), "{}")).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "kind {kind}");
    }
}

#[tokio::test]
async fn the_same_signature_twice_is_a_replay() {
    let (rig, signer) = rig("agent", "another-agents/chat").await;
    let sig = signer.request_signature(AUDIENCE, "POST", PATH, None, b"{}", NOW);
    let first = rig
        .app
        .clone()
        .oneshot(call(Some(&sig), "{}"))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let second = rig.app.oneshot(call(Some(&sig), "{}")).await.unwrap();
    assert_eq!(second.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_store_that_does_not_answer_is_a_503_and_a_denied_key_a_401() {
    let (rig, signer) = rig("agent", "another-agents/chat").await;
    let sig = signer.request_signature(AUDIENCE, "POST", PATH, None, b"{}", NOW);
    rig.store.set_down(true);
    let response = rig
        .app
        .clone()
        .oneshot(call(Some(&sig), "{}"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    rig.store.set_down(false);
    rig.store
        .deny_kid("agent:another-agents/chat", &signer.kid)
        .await;
    let fresh = signer.request_signature(AUDIENCE, "POST", PATH, None, b"{}", NOW + 1);
    let response = rig.app.oneshot(call(Some(&fresh), "{}")).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_body_over_the_bound_is_refused() {
    let (rig, signer) = rig("agent", "another-agents/chat").await;
    let big = "x".repeat(2 * 1024 * 1024);
    let sig = signer.request_signature(AUDIENCE, "POST", PATH, None, big.as_bytes(), NOW);
    let response = rig.app.oneshot(call(Some(&sig), &big)).await.unwrap();
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
}
