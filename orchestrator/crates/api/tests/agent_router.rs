//! The router of the agents' listener (`server.agentListener`, ADR 0122): the machine routes of the
//! surfaces and nothing else, with no identity layer, so a stamp an agent writes there is never read.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use axum::Extension;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use orch_api::SurfaceRoutes;
use orch_ports::Principal;

async fn guard(request: Request, next: Next) -> Response {
    match request.headers().get("x-machine-key") {
        Some(v) if v == "secret" => next.run(request).await,
        _ => StatusCode::FORBIDDEN.into_response(),
    }
}

async fn who(request: Request) -> String {
    format!(
        "identity extension: {}",
        request.extensions().get::<Principal>().is_some()
    )
}

async fn whoami(Extension(principal): Extension<Principal>) -> String {
    principal.user.as_str().to_owned()
}

/// A surface like the thread tools (a guarded machine route), and one with a plain route that must
/// not be served here.
fn surfaces() -> Vec<SurfaceRoutes> {
    vec![
        SurfaceRoutes::new().machine(
            Router::new().route("/thread-tools/{thread}/mcp", get(who)),
            from_fn(guard),
        ),
        SurfaceRoutes::new().plain(Router::new().route("/x/whoami", get(whoami))),
    ]
}

async fn serve() -> (String, tokio::task::JoinHandle<()>) {
    let router = orch_api::agent_router(surfaces());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    (format!("http://{addr}"), task)
}

fn stamped(req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    req.header("x-edge-verified", "1")
        .header("x-edge-sub", "someone-else")
        .header("x-account-id", "someone-else")
        .header("x-edge-kind", "phone")
        .header("x-edge-roles", "admin")
        .header("X-Auth-Request-Email", "alice@example.com")
}

#[tokio::test]
async fn only_the_machine_routes_are_served_and_their_guard_alone_decides() {
    let (base, task) = serve().await;
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let route = format!("{base}/thread-tools/0190aaaa-0000-7000-8000-000000000123/mcp");

    // the surface's own guard: with its key the route answers, and no identity layer ran
    let ok = client
        .get(&route)
        .header("x-machine-key", "secret")
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), 200);
    assert!(
        ok.headers().contains_key("x-request-id"),
        "the served layers"
    );
    assert_eq!(ok.text().await.unwrap(), "identity extension: false");

    // a stamp, the identity header or both are worth nothing here: nothing reads them
    let forged = stamped(client.get(&route)).send().await.unwrap();
    assert_eq!(forged.status(), 403);
    let with_key = stamped(client.get(&route).header("x-machine-key", "secret"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        with_key.text().await.unwrap(),
        "identity extension: false",
        "a stamp never becomes a person on this listener"
    );

    // nothing else: no resource API, no AG-UI, no probe, no surface's plain route
    for path in [
        "/api/me",
        "/api/agents",
        "/agui/agents/plain",
        "/healthz",
        "/readyz",
        "/metrics",
        "/x/whoami",
        "/",
    ] {
        let r = stamped(client.get(format!("{base}{path}")))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 404, "{path}");
        assert_eq!(
            r.headers()["content-type"],
            "application/problem+json",
            "{path}"
        );
    }
    // the right path with another method is the 405 problem
    let r = client
        .delete(&route)
        .header("x-machine-key", "secret")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 405);
    task.abort();
}
