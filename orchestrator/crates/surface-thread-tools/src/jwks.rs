//! The public keys of the person's assertion (`identity/v1`, ADR 0064, `docs/api/person-v1.md`):
//! `GET /identity/v1/jwks.json`, on the thread-tools surface.
//!
//! **Unauthenticated, on purpose**: the keys are public, and an agent reads them to check an
//! assertion before it trusts one. The route is not behind the identity layer and the edge does not
//! route it (it is on the listener the agents reach, as the thread tools are). What it keeps of the
//! thread-tools route is the **`Host` check**: a request whose `Host` is not one of the allowed hosts
//! is refused `421`, as the MCP route refuses it, so that a name the deployment did not publish
//! never answers. It reads no credential, writes nothing and answers the same bytes to everyone.

use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use orch_api::host_allowed;

pub use orch_identity::JWKS_PATH;

/// How long an agent may keep the answer: a few minutes, so a rotation reaches it soon and an
/// outage of the orchestrator does not stop the agents at once.
pub const CACHE_CONTROL: &str = "public, max-age=300";

/// The media type of a JWK Set (RFC 7517 section 8.5.1).
pub const MEDIA_TYPE: &str = "application/jwk-set+json";

#[derive(Clone)]
struct Keys {
    jwks: Arc<str>,
    allowed_hosts: Arc<[String]>,
}

/// Adds the route, behind its `Host` guard, to `routes`.
pub(crate) fn mount(
    routes: orch_api::SurfaceRoutes,
    jwks: Arc<str>,
    allowed_hosts: Vec<String>,
) -> orch_api::SurfaceRoutes {
    let state = Keys {
        jwks,
        allowed_hosts: allowed_hosts.into(),
    };
    let router = Router::new()
        .route(JWKS_PATH, get(serve))
        .with_state(state.clone());
    routes.machine(router, from_fn_with_state(state, require_host))
}

async fn serve(State(keys): State<Keys>) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(MEDIA_TYPE)),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static(CACHE_CONTROL),
            ),
        ],
        keys.jwks.to_string(),
    )
        .into_response()
}

/// Refuses a request whose `Host` is not an allowed one: `421 Misdirected Request`.
async fn require_host(State(keys): State<Keys>, request: Request, next: Next) -> Response {
    require_host_for(State(keys.allowed_hosts), request, next).await
}

/// [`require_host`] over a list of hosts, for the other routes of the surface that are not behind the thread
/// token (`lease.rs`).
pub(crate) async fn require_host_for(
    State(allowed): State<Arc<[String]>>,
    request: Request,
    next: Next,
) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    match host {
        Some(host) if host_allowed(host, &allowed) => next.run(request).await,
        _ => StatusCode::MISDIRECTED_REQUEST.into_response(),
    }
}
