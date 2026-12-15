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

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use jiff::{SignedDuration, Timestamp};
use orch_api::Problem;
use orch_app::{App, LeaseCall, LeaseRefusal};
use orch_core::AgentId;
use orch_identity::{IdentityIssuer, RenewalClaims};
use orch_ports::{
    Clock, LinkFlowError, MemoryRateLimiter, Ports, RateDecision, RateLimitError, RateLimiter,
};
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::jwks::require_host_for;

/// The path of the route, with the thread in the middle.
pub const LEASE_ROUTE: &str = "/thread-tools/{threadId}/person/lease";

/// The path of the renewal, with the thread in the middle.
pub const RENEW_ROUTE: &str = "/thread-tools/{threadId}/person/lease/renew";

/// The path of the renewal of a lease of `thread`'s job.
pub fn renew_path(thread: orch_core::ThreadId) -> String {
    format!("/thread-tools/{thread}/person/lease/renew")
}

/// The path of the lease of `thread`'s job.
pub fn lease_path(thread: orch_core::ThreadId) -> String {
    format!("/thread-tools/{thread}/person/lease")
}

/// The most bytes of a request body: an assertion is at most 4096 and the rest is one member name.
pub const MAX_BODY_BYTES: usize = 8 * 1024;

/// The requests a minute of one lease key when none is set.
pub const DEFAULT_RATE_PER_MINUTE: u32 = 30;

/// The seconds after its first lease that a coder may renew when none is set: four hours.
pub const DEFAULT_RENEW_MAX_SECS: u64 = 14_400;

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
    /// A key may make no request.
    #[error("a lease key must be allowed at least one request a minute")]
    ZeroRate,
}

/// What the route needs: the issuer that checks the assertions, the digest of each agent's lease key and how
/// long a lease lasts. The keys themselves are not kept. `Debug` shows the agents and the lifetime.
#[derive(Clone)]
pub struct GithubLease {
    issuer: Arc<IdentityIssuer>,
    agents: Arc<[(AgentId, [u8; 32])]>,
    ttl: Duration,
    /// How long after the first lease of a chain a renewal is still accepted; zero: no renewal.
    renew_max: Duration,
    limiter: Arc<RateLimit>,
}

/// The requests a minute of each lease key (ADR 0064 amendment): the bucket's rate and the [`RateLimiter`] that keeps the
/// count. A bucket per agent, and one for every request that presents no known key: the number of buckets is the number
/// of agents plus one. Nothing here is the truth of a lease. The store is the deployment's choice: the memory of each
/// process ([`MemoryRateLimiter`], the default), or a store the replicas share.
struct RateLimit {
    per_minute: NonZeroU32,
    store: Arc<dyn RateLimiter>,
}

impl RateLimit {
    fn new(per_minute: NonZeroU32, store: Arc<dyn RateLimiter>) -> Self {
        RateLimit { per_minute, store }
    }

    /// Takes one request of `who`'s bucket at `now`. A refusal says after how many whole seconds the next request would
    /// be let through; a store that cannot answer is an error, and the caller refuses the request.
    async fn take(
        &self,
        who: Option<&AgentId>,
        now: Timestamp,
    ) -> Result<RateDecision, RateLimitError> {
        // The names are the limiter's own, in no way a key or a person: an agent id, or the one bucket of the unknown.
        let key = match who {
            Some(agent) => format!("lease:agent:{}", agent.as_str()),
            None => "lease:unknown".to_owned(),
        };
        self.store.take(&key, self.per_minute, now).await
    }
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
            .field("renew_max", &self.renew_max)
            .field("rate_per_minute", &self.limiter.per_minute.get())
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
            renew_max: Duration::from_secs(DEFAULT_RENEW_MAX_SECS),
            limiter: Arc::new(RateLimit::new(
                NonZeroU32::new(DEFAULT_RATE_PER_MINUTE).unwrap_or(NonZeroU32::MIN),
                Arc::new(MemoryRateLimiter::new()),
            )),
        })
    }

    /// How long after its first lease a coder may renew it without a fresh assertion. Zero turns renewal off:
    /// no answer carries a handle and the renewal route answers `403`.
    #[must_use]
    pub fn with_renewal(mut self, max: Duration) -> Self {
        self.renew_max = max;
        self
    }

    /// The most requests a minute (lease and renewal together) of one lease key.
    ///
    /// # Errors
    /// [`LeaseConfigError::ZeroRate`].
    pub fn with_rate_per_minute(mut self, per_minute: u32) -> Result<Self, LeaseConfigError> {
        let per_minute = NonZeroU32::new(per_minute).ok_or(LeaseConfigError::ZeroRate)?;
        self.limiter = Arc::new(RateLimit::new(per_minute, Arc::clone(&self.limiter.store)));
        Ok(self)
    }

    /// Keeps the count of the rate limit in `store` (the `RateLimiter` port) instead of the memory of this process, so
    /// that replicas that share a store share the count. Call it after
    /// [`with_rate_per_minute`](Self::with_rate_per_minute) or before: the rate is kept.
    #[must_use]
    pub fn with_rate_limiter(mut self, store: Arc<dyn RateLimiter>) -> Self {
        self.limiter = Arc::new(RateLimit::new(self.limiter.per_minute, store));
        self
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
        .route(RENEW_ROUTE, post(renew::<P>))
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenewRequest {
    renewal: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LeaseAnswer<'a> {
    token: &'a str,
    token_type: &'static str,
    expires_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    renewal: Option<&'a str>,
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

fn rate_limited(retry_after: u64) -> Response {
    let mut response = Problem::new(
        StatusCode::TOO_MANY_REQUESTS,
        "too many lease requests: wait and ask again",
    )
    .with_code("rate_limited")
    .into_response();
    if let Ok(value) = HeaderValue::from_str(&retry_after.to_string()) {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}

/// The first two checks, shared by the lease and the renewal: the bearer is a lease key (`401`), and its bucket
/// has a request left (`429`). A request with no known key takes from one shared bucket, so that guessing keys is
/// slowed as much as a key that asks too often, and cannot empty the bucket of an agent.
async fn admit<'a, P: Ports>(
    state: &'a LeaseState<P>,
    headers: &HeaderMap,
    what: &'static str,
) -> Result<&'a AgentId, Box<Response>> {
    let agent = bearer(headers).and_then(|key| state.lease.agent_of(key));
    let now = state.app.ports().clock().now();
    match state.lease.limiter.take(agent, now).await {
        Ok(RateDecision::Allowed) => {}
        Ok(RateDecision::Limited { retry_after_secs }) => {
            tracing::warn!(
                agent = agent.map(AgentId::as_str),
                what,
                retry_after_secs,
                "a lease request was refused: too many requests"
            );
            return Err(Box::new(rate_limited(retry_after_secs)));
        }
        Err(error) => {
            // fail closed: a request that cannot be counted is not let through. Nothing of the request is logged.
            tracing::error!(what, %error, "a lease request was refused: the rate limit cannot be checked");
            return Err(Box::new(problem(
                StatusCode::SERVICE_UNAVAILABLE,
                "temporarily unavailable",
                "temporarily_unavailable",
                true,
            )));
        }
    }
    agent.ok_or_else(|| {
        tracing::warn!(what, "a lease was asked for with no known lease key");
        Box::new(unauthorized())
    })
}

fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|m| m.trim().eq_ignore_ascii_case(MEDIA_TYPE))
}

fn bad_media_type() -> Response {
    problem(
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "the body is application/json",
        "invalid_request",
        false,
    )
}

async fn serve<P: Ports>(
    State(state): State<LeaseState<P>>,
    Path(path_thread): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let agent = match admit(&state, &headers, "lease").await {
        Ok(agent) => agent,
        Err(response) => return *response,
    };
    if !is_json(&headers) {
        return bad_media_type();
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
    let who = Who {
        sub: claims.sub,
        job: claims.job,
        caller: claims.caller,
        depth: claims.depth,
        origin: now.as_second(),
    };
    hand_out(&state, agent, thread, &who, now, "lease").await
}

/// The renewal of a lease that has not ended (`POST /thread-tools/{threadId}/person/lease/renew`): the lease key
/// names the agent, and the handle the previous answer carried names the rest. It is **not** a way round any
/// check of a lease: the thread, the agent, the pseudonym, the job and the link are read again from the store.
async fn renew<P: Ports>(
    State(state): State<LeaseState<P>>,
    Path(path_thread): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let agent = match admit(&state, &headers, "renewal").await {
        Ok(agent) => agent,
        Err(response) => return *response,
    };
    if !is_json(&headers) {
        return bad_media_type();
    }
    let Ok(request) = serde_json::from_slice::<RenewRequest>(&body) else {
        return problem(
            StatusCode::BAD_REQUEST,
            "the body is {\"renewal\": \"<the renewal handle of the last lease>\"}",
            "invalid_request",
            false,
        );
    };
    let now = state.app.ports().clock().now();
    let renew_max = i64::try_from(state.lease.renew_max.as_secs()).unwrap_or(0);
    // renewal off: the same answer as a handle that is no good, and nothing is read
    let claims = match state.lease.issuer.verify_renewal(&request.renewal, now) {
        Ok(claims) if renew_max > 0 => claims,
        Ok(_) => {
            tracing::warn!(%agent, "a renewal was refused: renewal is off");
            return refused();
        }
        Err(why) => {
            tracing::warn!(%agent, reason = %why, "a renewal was refused: the handle is not accepted");
            return refused();
        }
    };
    let Ok(thread) = claims.thr.parse::<orch_core::ThreadId>() else {
        tracing::warn!(%agent, "a renewal was refused: the handle names no thread");
        return refused();
    };
    if path_thread.parse::<orch_core::ThreadId>().ok() != Some(thread) {
        tracing::warn!(%agent, "a renewal was refused: the handle is for another thread than the path's");
        return refused();
    }
    if now.as_second() > claims.ori.saturating_add(renew_max) {
        tracing::warn!(%agent, thread = %thread, job = claims.job, "a renewal was refused: the chain of renewals is as long as it may be");
        return refused();
    }
    let who = Who {
        sub: claims.sub,
        job: claims.job,
        caller: claims.caller,
        depth: claims.depth,
        origin: claims.ori,
    };
    hand_out(&state, agent, thread, &who, now, "renewal").await
}

/// What the assertion, or the handle, says of the caller.
struct Who {
    sub: String,
    job: u32,
    caller: orch_core::Caller,
    depth: u8,
    /// When the first lease of the chain was made.
    origin: i64,
}

/// The checks of the application, then the answer. Shared by the lease and the renewal, so that the second can
/// not skip a check of the first.
async fn hand_out<P: Ports>(
    state: &LeaseState<P>,
    agent: &AgentId,
    thread: orch_core::ThreadId,
    who: &Who,
    now: jiff::Timestamp,
    what: &'static str,
) -> Response {
    let call = LeaseCall {
        agent,
        thread,
        job: who.job,
        caller: who.caller,
        depth: who.depth,
    };
    let issuer = &state.lease.issuer;
    let ttl = SignedDuration::from_secs(i64::try_from(state.lease.ttl.as_secs()).unwrap_or(0));
    // a Box::pin: the call is deep, and the debug build's stack is not
    let leased = Box::pin(state.app.lease_github_token(
        call,
        |owner| {
            let expected = issuer.subject(agent, owner);
            bool::from(expected.as_bytes().ct_eq(who.sub.as_bytes()))
        },
        ttl,
    ))
    .await;
    match leased {
        Ok(lease) => {
            tracing::info!(%agent, thread = %thread, job = who.job, what, "a lease of a person's GitHub token was handed out");
            // the next handle ends with this lease, and keeps the origin of the chain
            let renewal = (!state.lease.renew_max.is_zero())
                .then(|| {
                    issuer
                        .renewal(&RenewalClaims {
                            iss: issuer.issuer().to_owned(),
                            sub: who.sub.clone(),
                            thr: thread.to_string(),
                            job: who.job,
                            caller: who.caller,
                            depth: who.depth,
                            ori: who.origin,
                            iat: now.as_second(),
                            exp: lease.expires_at().as_second(),
                        })
                        .ok()
                })
                .flatten();
            let answer = LeaseAnswer {
                token: lease.token().expose(),
                token_type: "bearer",
                expires_at: lease.expires_at().to_string(),
                renewal: renewal.as_ref().map(ExposeSecret::expose_secret),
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
            tracing::warn!(%agent, thread = %thread, job = who.job, what, reason = %refusal, "a lease was refused");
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
