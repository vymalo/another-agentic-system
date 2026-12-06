//! The layer on a router: a signed call of an agent passes with its identity; everything else is refused before the handler.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use adam_request_verify::cose::Key;
use adam_request_verify::sign::{Signer, seal};
use adam_request_verify::testkit::{FixedClock, MemoryStore};
use adam_request_verify::verify::{Limits, Verifier};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::Extension;
use axum::http::{Request, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::routing::post;
use orch_agent_verify::{AgentVerify, VerifiedAgent, require_agent_signature};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use tower::ServiceExt;

const NOW: i64 = 1_800_000_000;
const AUDIENCE: &str = "https://orchestrator.example/agents";
const PATH: &str = "/mcp";

struct Rig {
    app: Router,
    store: std::sync::Arc<MemoryStore>,
}

/// A router whose handler answers with the signer's name and the body it received, behind the layer.
async fn rig(kind: &str, ns_sa: &str) -> (Rig, Signer) {
    let idp = Ed25519KeyPair::from_pkcs8(
        Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .unwrap()
            .as_ref(),
    )
    .unwrap();
    let signer = Signer::generate(true);
    let store = MemoryStore::new();
    let record = signer.record(
        &format!("{kind}:{ns_sa}"),
        ns_sa,
        kind,
        NOW - 100,
        NOW + 10_000,
    );
    store
        .put(&signer.kid, &seal(&idp, &signer.kid, &record))
        .await;
    let verifier = Verifier::new(
        store.clone(),
        store.clone(),
        store.clone(),
        FixedClock::at(NOW),
        Key {
            ed25519: true,
            public: idp.public_key().as_ref().to_vec(),
        },
        Limits::default(),
    );
    let state = AgentVerify::new(verifier, AUDIENCE);
    let app = Router::new()
        .route(
            PATH,
            post(
                |Extension(agent): Extension<VerifiedAgent>, body: String| async move {
                    format!("{}|{body}", agent.name)
                },
            ),
        )
        .layer(from_fn_with_state(state, require_agent_signature));
    (Rig { app, store }, signer)
}

fn call(signature: Option<&str>, body: &str) -> Request<Body> {
    let mut b = Request::post(PATH);
    if let Some(s) = signature {
        b = b.header("request-signature", s);
    }
    b.body(Body::from(body.to_owned())).unwrap()
}

async fn text(response: axum::response::Response) -> String {
    String::from_utf8(
        to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap()
}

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
