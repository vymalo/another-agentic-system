//! The public keys of the person's assertion (`identity/v1`, ADR 0064): served with no credential,
//! to a request whose `Host` the deployment allows, and not at all when no assertion is configured.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_identity::{IdentityKeys, PublicKeys, SigningKey};
use reqwest::StatusCode;
use support::*;

fn jwks() -> String {
    IdentityKeys::new(
        SigningKey::from_seed("k1", &[9; 32]).unwrap(),
        vec![SigningKey::from_seed("k0", &[8; 32]).unwrap()],
    )
    .unwrap()
    .jwks_json()
}

async fn with_keys() -> Harness {
    Harness::start_with(keys(), |config| config.with_identity_jwks(jwks())).await
}

fn url(h: &Harness) -> String {
    format!("{}{}", h.base, orch_surface_thread_tools::JWKS_PATH)
}

#[tokio::test]
async fn the_keys_are_served_with_no_credential() {
    let h = with_keys().await;
    let resp = h.http.get(url(&h)).send().await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let header = |name: &str| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    assert_eq!(
        header("content-type").as_deref(),
        Some("application/jwk-set+json")
    );
    assert_eq!(
        header("cache-control").as_deref(),
        Some("public, max-age=300")
    );
    assert!(header("www-authenticate").is_none());
    let body = resp.text().await.unwrap();
    assert_eq!(body, jwks());
    // an agent reads it as the contract says: Ed25519 keys, current first
    let keys = PublicKeys::from_jwks(&body).unwrap();
    assert_eq!(keys.kids().collect::<Vec<_>>(), ["k1", "k0"]);
}

#[tokio::test]
async fn a_credential_changes_nothing_and_is_never_read() {
    let h = with_keys().await;
    // the route is public: even a wrong token, or the edge's header, gives the same answer
    let resp = h
        .http
        .get(url(&h))
        .header("Authorization", "Bearer not-a-token")
        .header("X-Auth-Request-Email", "mallory@example.test")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.text().await.unwrap(), jwks());
}

#[tokio::test]
async fn a_host_that_is_not_allowed_is_refused() {
    let h = with_keys().await;
    for host in [
        "evil.example.test",
        "127.0.0.1.evil.example.test",
        "orchestrator",
    ] {
        let resp = h
            .http
            .get(url(&h))
            .header("Host", host)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::MISDIRECTED_REQUEST, "{host}");
    }
    // a name of the list, with another port, is the same name
    let resp = h
        .http
        .get(url(&h))
        .header("Host", "localhost:9")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn only_a_get_reads_the_keys() {
    let h = with_keys().await;
    for resp in [
        h.http.post(url(&h)).body("{}").send().await.unwrap(),
        h.http.put(url(&h)).body("{}").send().await.unwrap(),
        h.http.delete(url(&h)).send().await.unwrap(),
    ] {
        assert_eq!(resp.status(), StatusCode::METHOD_NOT_ALLOWED);
    }
}

#[tokio::test]
async fn without_an_assertion_configured_no_keys_are_served() {
    let h = Harness::start().await;
    let resp = h.http.get(url(&h)).send().await.unwrap();
    // the path is no route of this surface: the token guard answers it, as it answers any path
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert!(!resp.text().await.unwrap().contains("\"keys\""));
    // and the thread tools are what they were
    let thread = h.thread("plain").await;
    let resp = h
        .post(
            &h.url(thread),
            &[],
            &serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
        )
        .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}
