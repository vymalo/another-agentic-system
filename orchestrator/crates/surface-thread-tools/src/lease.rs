//! The lease of a person's GitHub token (`identity/v1`, ADR 0064, the last slice,
//! `docs/api/person-v1.md`): `POST /thread-tools/{threadId}/person/lease`, on the thread-tools surface (the path
//! ADR 0064 names for slice 4).
//!
//! A coder that holds the person's assertion for the job it runs, and its own **lease key**, asks for the
//! token of the person's GitHub link and gets it for a short time (`links.github.leaseTtlSecs`). The route
//! is the one place the orchestrator hands a token out.
//!
//! The checks, in order, each before the next reads anything of the person:
//!
//! 1. the `Host` is an allowed one (`421`, as every route of the surface);
//! 2. a bearer lease key, and it is one of the keys of `person.agents.<id>.leaseKey`: `401` with
//!    `WWW-Authenticate: Bearer`. Every key is compared, in constant time, as a digest. The key names the
//!    **agent**; nothing in the request does;
//! 3. the path's thread is a thread id, and the body is a JSON object with one member, `assertion`, of at most [`MAX_BODY_BYTES`]: `400`;
//! 4. the assertion is one this orchestrator signed, for its issuer, within its times, and `thr` is the
//!    thread of the path: `403 lease_refused`;
//! 5. the application ([`orch_app::App::lease_github_token`]): the thread is the agent's, the pseudonym is
//!    the one derived for that agent and the thread's owner, the job is the current one and still running
//!    (`403 lease_refused`, or `409 job_over`), then the link and the token (`404 not_linked`,
//!    `409 needs_relink`, `503`).
//!
//! A refusal at 4 or in the first two checks of 5 is one answer, so that a caller learns nothing of whose
//! thread it asked for. **No answer, log line or error holds a token, a key, an assertion, an owner or a
//! login**; the answer that carries a token is `Cache-Control: no-store`.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use jiff::SignedDuration;
use orch_api::Problem;
use orch_app::{App, LeaseCall, LeaseRefusal};
use orch_core::AgentId;
use orch_identity::IdentityIssuer;
use orch_ports::{Clock, LinkFlowError, Ports};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::jwks::require_host_for;

/// The path of the route, with the thread in the middle.
pub const LEASE_ROUTE: &str = "/thread-tools/{threadId}/person/lease";

/// The path of the lease of `thread`'s job.
pub fn lease_path(thread: orch_core::ThreadId) -> String {
    format!("/thread-tools/{thread}/person/lease")
}

/// The most bytes of a request body: an assertion is at most 4096 and the rest is one member name.
pub const MAX_BODY_BYTES: usize = 8 * 1024;

/// The media type of the request and of every answer that is not a problem.
pub const MEDIA_TYPE: &str = "application/json";

/// Why a lease cannot be configured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum LeaseConfigError {
    /// No agent has a lease key: the route would refuse everybody.
    #[error("no agent has a lease key")]
    NoAgents,
    /// The lease lasts no time.
    #[error("the lease must last at least a second")]
    ZeroTtl,
}

/// What the route needs: the issuer that checks the assertions, the digest of each agent's lease key and how
/// long a lease lasts. The keys themselves are not kept. `Debug` shows the agents and the lifetime.
#[derive(Clone)]
pub struct GithubLease {
    issuer: Arc<IdentityIssuer>,
    agents: Arc<[(AgentId, [u8; 32])]>,
    ttl: Duration,
}

impl std::fmt::Debug for GithubLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GithubLease")
            .field(
                "agents",
                &self
                    .agents
                    .iter()
                    .map(|(a, _)| a.as_str())
                    .collect::<Vec<_>>(),
            )
            .field("ttl", &self.ttl)
            .finish()
    }
}

fn digest_of(key: &str) -> [u8; 32] {
    Sha256::digest(key.as_bytes()).into()
}

impl GithubLease {
    /// A lease route for `agents`, each with its lease key.
    ///
    /// # Errors
    /// [`LeaseConfigError`].
    pub fn new<K: AsRef<str>>(
        issuer: Arc<IdentityIssuer>,
        agents: impl IntoIterator<Item = (AgentId, K)>,
        ttl: Duration,
    ) -> Result<Self, LeaseConfigError> {
        let agents: Vec<(AgentId, [u8; 32])> = agents
            .into_iter()
            .map(|(agent, key)| (agent, digest_of(key.as_ref())))
            .collect();
        if agents.is_empty() {
            return Err(LeaseConfigError::NoAgents);
        }
        if ttl.as_secs() == 0 {
            return Err(LeaseConfigError::ZeroTtl);
        }
        Ok(GithubLease {
            issuer,
            agents: agents.into(),
            ttl,
        })
    }

    /// The agent whose lease key is `presented`. Every key is compared, with no early exit.
    fn agent_of(&self, presented: &str) -> Option<&AgentId> {
        let presented = digest_of(presented);
        let mut found = None;
        for (agent, digest) in self.agents.iter() {
            if bool::from(digest.ct_eq(&presented)) {
                found = Some(agent);
            }
        }
        found
    }
}

struct LeaseState<P: Ports> {
    app: Arc<App<P>>,
    lease: GithubLease,
}

impl<P: Ports> Clone for LeaseState<P> {
    fn clone(&self) -> Self {
        LeaseState {
            app: Arc::clone(&self.app),
            lease: self.lease.clone(),
        }
    }
}

/// Adds the route, behind its `Host` guard, to `routes`.
pub(crate) fn mount<P: Ports>(
    routes: orch_api::SurfaceRoutes,
    app: Arc<App<P>>,
    lease: GithubLease,
    allowed_hosts: Vec<String>,
) -> orch_api::SurfaceRoutes {
    let state = LeaseState { app, lease };
    let router = Router::new()
        .route(LEASE_ROUTE, post(serve::<P>))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(state);
    let hosts: Arc<[String]> = allowed_hosts.into();
    routes.machine(router, from_fn_with_state(hosts, require_host_for))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeaseRequest {
    assertion: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LeaseAnswer<'a> {
    token: &'a str,
    token_type: &'static str,
    expires_at: String,
}

/// The token of an `Authorization: Bearer <token>` header; two headers, another scheme or none is `None`.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let mut all = headers.get_all(header::AUTHORIZATION).iter();
    let value = all.next()?;
    if all.next().is_some() {
        return None;
    }
    let (scheme, token) = value.to_str().ok()?.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    (!token.is_empty()).then_some(token)
}

fn unauthorized() -> Response {
    let mut response = Problem::unauthorized("a valid lease key is required").into_response();
    response.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        HeaderValue::from_static(r#"Bearer error="invalid_token""#),
    );
    response
}

fn refused() -> Response {
    Problem::forbidden("the lease is not for this caller")
        .with_code("lease_refused")
        .into_response()
}

fn problem(status: StatusCode, detail: &'static str, code: &'static str, retry: bool) -> Response {
    let mut response = Problem::new(status, detail).with_code(code).into_response();
    if retry {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static("2"));
    }
    response
}

async fn serve<P: Ports>(
    State(state): State<LeaseState<P>>,
    Path(path_thread): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(agent) = bearer(&headers).and_then(|key| state.lease.agent_of(key)) else {
        tracing::warn!("a lease was asked for with no known lease key");
        return unauthorized();
    };
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|m| m.trim().eq_ignore_ascii_case(MEDIA_TYPE));
    if !is_json {
        return problem(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "the body is application/json",
            "invalid_request",
            false,
        );
    }
    let Ok(request) = serde_json::from_slice::<LeaseRequest>(&body) else {
        return problem(
            StatusCode::BAD_REQUEST,
            "the body is {\"assertion\": \"<the person's assertion>\"}",
            "invalid_request",
            false,
        );
    };
    let now = state.app.ports().clock().now();
    let claims = match state.lease.issuer.verify_own(&request.assertion, now) {
        Ok(claims) => claims,
        Err(why) => {
            tracing::warn!(%agent, reason = %why, "a lease was refused: the assertion is not accepted");
            return refused();
        }
    };
    let Ok(thread) = claims.thr.parse::<orch_core::ThreadId>() else {
        tracing::warn!(%agent, "a lease was refused: the assertion names no thread");
        return refused();
    };
    if path_thread.parse::<orch_core::ThreadId>().ok() != Some(thread) {
        tracing::warn!(%agent, "a lease was refused: the assertion is for another thread than the path's");
        return refused();
    }
    let call = LeaseCall {
        agent,
        thread,
        job: claims.job,
        caller: claims.caller,
        depth: claims.depth,
    };
    let issuer = &state.lease.issuer;
    let ttl = SignedDuration::from_secs(i64::try_from(state.lease.ttl.as_secs()).unwrap_or(0));
    // a Box::pin: the call is deep, and the debug build's stack is not
    let leased = Box::pin(state.app.lease_github_token(
        call,
        |owner| {
            let expected = issuer.subject(agent, owner);
            bool::from(expected.as_bytes().ct_eq(claims.sub.as_bytes()))
        },
        ttl,
    ))
    .await;
    match leased {
        Ok(lease) => {
            tracing::info!(%agent, thread = %thread, job = claims.job, "a lease of a person's GitHub token was handed out");
            let answer = LeaseAnswer {
                token: lease.token().expose(),
                token_type: "bearer",
                expires_at: lease.expires_at().to_string(),
            };
            let Ok(text) = serde_json::to_string(&answer) else {
                return problem(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "the lease could not be written",
                    "lease_failed",
                    false,
                );
            };
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, HeaderValue::from_static(MEDIA_TYPE)),
                    (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
                    (header::PRAGMA, HeaderValue::from_static("no-cache")),
                ],
                text,
            )
                .into_response()
        }
        Err(refusal) => {
            tracing::warn!(%agent, thread = %thread, job = claims.job, reason = %refusal, "a lease was refused");
            answer(&refusal)
        }
    }
}

/// The answer of a refusal. Every sentence is fixed.
fn answer(refusal: &LeaseRefusal) -> Response {
    match refusal {
        LeaseRefusal::NotForThisCaller => refused(),
        LeaseRefusal::JobOver => {
            problem(StatusCode::CONFLICT, "the job is over", "job_over", false)
        }
        LeaseRefusal::Unavailable => problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "temporarily unavailable",
            "temporarily_unavailable",
            true,
        ),
        LeaseRefusal::Flow(LinkFlowError::NotLinked) => problem(
            StatusCode::NOT_FOUND,
            "the person has not linked a GitHub account",
            "not_linked",
            false,
        ),
        LeaseRefusal::Flow(LinkFlowError::NeedsRelink) => problem(
            StatusCode::CONFLICT,
            "the person's link needs them to authorize again",
            "needs_relink",
            false,
        ),
        LeaseRefusal::Flow(LinkFlowError::ProviderUnavailable) => problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "GitHub could not be reached",
            "provider_unavailable",
            true,
        ),
        LeaseRefusal::Flow(LinkFlowError::NotConfigured) => problem(
            StatusCode::NOT_FOUND,
            "this deployment does not link GitHub accounts",
            "links_not_configured",
            false,
        ),
        LeaseRefusal::Flow(_) => problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "temporarily unavailable",
            "links_unavailable",
            true,
        ),
        // a refusal added later: a bug until it is mapped
        _ => problem(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the lease could not be made",
            "lease_failed",
            false,
        ),
    }
}
