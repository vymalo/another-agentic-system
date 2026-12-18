//! The adapter's read of the platform's App registry (`GET /v1/github-apps/by-hook/{hook}`) against an
//! in-process stand-in of that route: the record it decodes, a hook that is not one, and what it refuses to send.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use axum::Router;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use orch_ports::GithubAppDirectory;
use orch_provisioner_platform::{PlatformConfig, PlatformProvisioner};
use secrecy::SecretString;
use serde_json::json;

const TOKEN: &str = "orchestrator-token";

async fn by_hook(Path(hook): Path<String>, headers: HeaderMap) -> Response {
    let authorised = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v == format!("Bearer {TOKEN}"));
    if !authorised {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match hook.as_str() {
        "person-hook" => axum::Json(json!({
            "person": "alice", "scope": {"kind": "person"}, "hook": "person-hook",
            "appId": 4242, "slug": "another-alice", "ownerLogin": "alice",
            "secretPath": "github-apps/4242/webhook"
        }))
        .into_response(),
        "kombi-hook" => axum::Json(json!({
            "person": "alice", "scope": {"kind": "kombi", "kombi": "coder-1"}, "hook": "kombi-hook",
            "appId": 7, "slug": "another-alice-coder", "ownerLogin": "alice-org",
            "secretPath": "github-apps/7/webhook"
        }))
        .into_response(),
        "broken" => axum::Json(json!({"hook": "broken"})).into_response(),
        "down" => StatusCode::BAD_GATEWAY.into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

fn serve() -> String {
    let app = Router::new().route("/v1/github-apps/by-hook/{hook}", get(by_hook));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap()
            .block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                axum::serve(listener, app).await.unwrap();
            });
    });
    url
}

fn provisioner(url: &str, token: &str) -> PlatformProvisioner {
    PlatformProvisioner::new(
        PlatformConfig::new(url, SecretString::from(token.to_owned())).without_system_proxy(),
    )
    .unwrap()
}

#[tokio::test]
async fn a_persons_app_and_a_kombis_app_are_read() {
    let p = provisioner(&serve(), TOKEN);
    let person = p.find_by_hook("person-hook").await.unwrap().unwrap();
    assert_eq!(
        (
            person.app_id,
            person.person.as_str(),
            person.kombi.as_deref()
        ),
        (4242, "alice", None)
    );
    assert_eq!(person.slug, "another-alice");
    assert_eq!(person.secret_path, "github-apps/4242/webhook");
    let kombi = p.find_by_hook("kombi-hook").await.unwrap().unwrap();
    assert_eq!(kombi.kombi.as_deref(), Some("coder-1"));
}

#[tokio::test]
async fn an_unknown_hook_is_none_and_a_failure_is_an_error() {
    let p = provisioner(&serve(), TOKEN);
    assert!(p.find_by_hook("nope").await.unwrap().is_none());
    assert!(p.find_by_hook("broken").await.is_err());
    assert!(p.find_by_hook("down").await.is_err());
}

#[tokio::test]
async fn a_hook_that_is_not_a_hook_is_never_sent() {
    let p = provisioner("http://127.0.0.1:9", TOKEN);
    for hook in ["", "a/b", "..", "a b", "a?b", &"x".repeat(65)] {
        assert!(p.find_by_hook(hook).await.unwrap().is_none(), "{hook:?}");
    }
}

#[tokio::test]
async fn a_refused_orchestrator_is_an_error_that_holds_no_token() {
    let p = provisioner(&serve(), "wrong-token-SENTINEL");
    let e = p.find_by_hook("person-hook").await.unwrap_err();
    let shown = format!("{e} {e:?}");
    assert!(
        !shown.contains("SENTINEL") && !shown.contains(TOKEN),
        "{shown}"
    );
}
