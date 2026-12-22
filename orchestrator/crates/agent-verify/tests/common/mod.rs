//! The rig the layer's test binaries share: a router behind the layer and a signer of a chosen kind.

use adam_request_verify::cose::Key;
use adam_request_verify::sign::{Signer, seal};
use adam_request_verify::testkit::{FixedClock, MemoryStore};
use adam_request_verify::verify::{Limits, Verifier};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::Extension;
use axum::http::Request;
use axum::middleware::from_fn_with_state;
use axum::routing::post;
use orch_agent_verify::{AgentVerify, VerifiedAgent, require_agent_signature};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};

pub const NOW: i64 = 1_800_000_000;
pub const AUDIENCE: &str = "https://orchestrator.example/agents";
pub const PATH: &str = "/mcp";

pub struct Rig {
    pub app: Router,
    // each test binary compiles this module, and not every one reads the store
    #[allow(dead_code)]
    pub store: std::sync::Arc<MemoryStore>,
}

/// A router whose handler answers with the signer's name and the body it received, behind the layer.
pub async fn rig(kind: &str, ns_sa: &str) -> (Rig, Signer) {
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

pub fn call(signature: Option<&str>, body: &str) -> Request<Body> {
    let mut b = Request::post(PATH);
    if let Some(s) = signature {
        b = b.header("request-signature", s);
    }
    b.body(Body::from(body.to_owned())).unwrap()
}

pub async fn text(response: axum::response::Response) -> String {
    String::from_utf8(
        to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap()
}
