//! The guard of a listener that authenticates nobody ([ADR 0099] decision 6): `auth.mode: internal`
//! has no credential to refuse a caller with, and its loopback socket is not one — a page of a
//! foreign origin reaches `127.0.0.1` from a browser on the same machine through DNS rebinding. The
//! `Host` is what such a page cannot forge, so [`ApiConfig::host_authorities`] refuses every other
//! one, before CORS, before identity and before a route reads anything; a listener whose requests
//! carry a credential is asked for nothing.
//!
//! [ADR 0099]: ../../../docs/decisions/0099-a-tui-and-a-headless-server-are-thin-clients-of-the-one-api.md
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;

use orch_api::{ApiConfig, ApiConfigError};
use orch_app::{AgentDirectory, App, AppConfig};
use orch_auth_jwt::testkit::TestIdp;
use orch_auth_jwt::{JwtAuth, JwtConfig};
use orch_ports::memory::{MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{Authenticator, PortSet, SystemClock};
use reqwest::{StatusCode, header};
use tokio::task::JoinHandle;

const AUDIENCE: &str = "another-agentic";
const ALICE: &str = "alice@example.com";

struct Server {
    /// The address it was bound to, spelled as a `Host` value is.
    authority: String,
    base: String,
    client: reqwest::Client,
    task: JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    /// `GET path` with exactly `host` as the `Host`, and `user` as the identity header when given.
    async fn get(&self, path: &str, host: &str, user: Option<&str>) -> reqwest::Response {
        let mut request = self
            .client
            .get(format!("{}{path}", self.base))
            .header(header::HOST, host);
        if let Some(user) = user {
            request = request.header("X-Auth-Request-Email", user);
        }
        request.send().await.unwrap()
    }
}

/// Serves `auth` over `cfg`, which is given the authority the listener was bound to (a `Host`
/// value: the port is the operating system's).
async fn serve<U, F>(auth: U, cfg: F) -> Server
where
    U: Authenticator,
    F: FnOnce(&str) -> ApiConfig,
{
    let directory = AgentDirectory::new(Vec::new());
    let app = Arc::new(
        App::new(
            PortSet {
                prompt_signer: orch_ports::NoPromptSigner,
                artifacts: orch_ports::NoArtifacts,
                store: MemoryStore::new(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth,
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
            },
            directory,
            AppConfig::default(),
        )
        .expect("a valid gate"),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router =
        orch_api::router_with_surfaces(Arc::clone(&app), cfg(&addr.to_string()), Vec::new());
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Server {
        authority: addr.to_string(),
        base: format!("http://{addr}"),
        client: reqwest::Client::builder().no_proxy().build().unwrap(),
        task,
    }
}

/// The list the binary builds for an unauthenticated listener: the bound address, and the loopback
/// names of its port.
fn loopback_authorities(authority: &str) -> Vec<String> {
    let port = authority.rsplit_once(':').unwrap().1;
    vec![
        authority.to_owned(),
        format!("127.0.0.1:{port}"),
        format!("[::1]:{port}"),
        format!("localhost:{port}"),
    ]
}

#[tokio::test]
async fn a_foreign_host_is_refused_before_identity_and_the_bound_one_passes() {
    let server = serve(orch_auth_header::HeaderAuth::new(), |authority| ApiConfig {
        host_authorities: Some(loopback_authorities(authority)),
        ..ApiConfig::default()
    })
    .await;

    // What the person's own client sends is answered, on every name the guard allows.
    let port = server.authority.rsplit_once(':').unwrap().1;
    for host in [
        server.authority.clone(),
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        format!("LOCALHOST:{port}"),
    ] {
        assert_eq!(
            server.get("/healthz", &host, None).await.status(),
            200,
            "{host}"
        );
    }

    // A name that resolves to the loopback (a rebinding host) is another server's: 421, the problem
    // of a request directed at a server that is not this one.
    let refused = server.get("/healthz", "rebind.example", None).await;
    assert_eq!(refused.status(), StatusCode::MISDIRECTED_REQUEST);
    assert_eq!(
        refused.headers()["content-type"],
        "application/problem+json"
    );
    let problem: serde_json::Value = refused.json().await.unwrap();
    assert_eq!(problem["code"], "host_not_allowed", "{problem}");
    assert_eq!(problem["status"], 421, "{problem}");

    // Before identity: the same request with a valid identity header is refused too, and the
    // resource API is not reached (it would answer 200).
    assert_eq!(
        server
            .get("/api/agents", "rebind.example", Some(ALICE))
            .await
            .status(),
        StatusCode::MISDIRECTED_REQUEST
    );
    // ... and the bound one is the API's own answer.
    assert_eq!(
        server
            .get("/api/agents", &server.authority, Some(ALICE))
            .await
            .status(),
        200
    );
}

/// A listener whose requests carry a credential is asked for nothing: the binary fills
/// `host_authorities` only under `auth.mode: internal`, so a deployment's edge, which forwards the
/// public name, is refused by nothing.
#[tokio::test]
async fn a_listener_that_authenticates_is_asked_for_no_host() {
    let idp = TestIdp::start().await;
    let jwt = JwtConfig::new(idp.issuer(), [AUDIENCE]).without_system_proxy();
    let server = serve(JwtAuth::new(jwt).unwrap(), |_| ApiConfig::default()).await;
    let token = idp.token(AUDIENCE, ALICE);
    let foreign = server
        .client
        .get(format!("{}/api/agents", server.base))
        .header(header::HOST, "rebind.example")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        foreign.status(),
        200,
        "a deployment's own name is not the guard's business"
    );
    // Without a credential it is the identity layer's refusal, never the guard's.
    assert_eq!(
        server
            .get("/api/agents", "rebind.example", None)
            .await
            .status(),
        401
    );
}

/// A `Host` value no request can carry is refused when the configuration is checked, so a guard
/// with a hole in it stops the process rather than looking like a rule.
#[tokio::test]
async fn an_authority_that_is_not_a_host_stops_the_configuration() {
    let directory = AgentDirectory::new(Vec::new());
    let app = Arc::new(
        App::new(
            PortSet {
                prompt_signer: orch_ports::NoPromptSigner,
                artifacts: orch_ports::NoArtifacts,
                store: MemoryStore::new(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: orch_auth_header::HeaderAuth::new(),
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
            },
            directory,
            AppConfig::default(),
        )
        .expect("a valid gate"),
    );
    let cfg = ApiConfig {
        host_authorities: Some(vec!["https://127.0.0.1:8080".to_owned()]),
        ..ApiConfig::default()
    };
    assert_eq!(
        cfg.check(&app),
        Err(ApiConfigError::HostAuthorityNotAHost(
            "https://127.0.0.1:8080".to_owned()
        ))
    );
    let ok = ApiConfig {
        host_authorities: Some(loopback_authorities("127.0.0.1:8080")),
        ..ApiConfig::default()
    };
    assert_eq!(ok.check(&app), Ok(()));
}
