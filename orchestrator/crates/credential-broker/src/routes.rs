//! The broker's internal run routes (ADR 0084 decisions 1, 2, 5 and 6).
//!
//! Four routes, served on the broker's **internal listener only** (the chart and the NetworkPolicy
//! are ANR-147b; they are not in `docs/api/chat-api.yaml`, and a test here holds that):
//!
//! | Route | Caller | Answer |
//! |---|---|---|
//! | `POST /internal/runs` | the orchestrator | `204`; `409 run_already_bound` for a different binding of the same run |
//! | `DELETE /internal/runs/{run}` | the orchestrator | `204`, idempotent |
//! | `GET /internal/runs/{run}/lease` | the orchestrator; the injector with the run's thread token; the gateway with the run's thread token | `200 {token, accountId, expiresAt}` (the gateway: `{accountId, expiresAt}`, no credential), `Cache-Control: no-store` |
//! | `GET /internal/runs/{run}/account` | the operator's meter identity alone | `200 {accountId}`, `Cache-Control: no-store`; `run_not_bound` for an unknown run, an ended one past the tombstone bound and every other caller; `422 account_not_opaque` when the run's person is not an `AccountId` |
//!
//! A refusal is one of the ruled slugs: `run_not_bound` (`404`), `lease_expired` (`410`),
//! `account_not_opaque` (`422`, ADR 0108) and `unavailable` (`503`), plus `unauthenticated` (`401`) and `not_allowed` (`403`) for the door.
//!
//! **The thread token (ADR 0084, amended 2026-12-03).** The injector and the gateway read on an
//! agent's behalf, and the run id they forward is one the agent chose: a bare selector. So each
//! presents the agent's thread token too, in [`THREAD_TOKEN_HEADER`], as the orchestrator minted it
//! (`thread-tools/v1`). It is verified with the orchestrator's thread-tools keys, and the lookup is
//! answered only when the token's thread and agent are the binding's. No header is
//! `401 thread_token_required`; a token that does not verify (signature, key, issuer, audience,
//! lifetime), or a deployment with no thread-tools keys, is `401 thread_token_invalid`; a verified
//! token of another thread or agent is `403 thread_mismatch`. The token is never logged.
//! The run id alone is never enough: the caller's identity comes from [`RunCallerAuth`], the
//! broker's own authentication of the request, and a caller that is not the run's agent is
//! `run_not_bound` — the answer never says whether a run exists.
//!
//! `accountId` is the person's identity-provider `sub`, an `AccountId` of the closed alphabet
//! `[A-Za-z0-9._:/-]{1,128}` and never an e-mail address (ADR 0108): a person that is not one is
//! refused, and the text of the person is in no answer.
//!
//! The lease value and the account it names are written to the response body and nothing else:
//! neither is ever logged, and no error holds either. `POST` and `DELETE` are the orchestrator's: an
//! agent that tries to bind is `not_allowed`, and a lookup is refused for the orchestrator itself.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use jiff::Timestamp;
use orch_core::{AgentId, ThreadId};
use orch_ports::{RunBinding, RunCaller, RunId, RunLeaseError, RunLeases, ThreadPass};
use orch_thread_token::ThreadToolsKeys;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq as _;

/// The header the injector and the gateway forward the agent's thread token in (ADR 0084, amended
/// 2026-12-03).
pub const THREAD_TOKEN_HEADER: &str = "x-thread-token";

/// The longest field the bind route accepts: the ids the orchestrator sends are far shorter, and
/// the cap keeps a stranger's body from becoming a row.
pub const MAX_FIELD_CHARS: usize = 256;

/// Who the request is from, as the broker authenticates it (ADR 0084 decision 5). S9 replaces the
/// implementation with a TokenReview of a service-account token, or mTLS; the routes never read the
/// presented credential themselves.
pub trait RunCallerAuth: Send + Sync + 'static {
    /// The caller this request presents, or `None` when the request is not authenticated.
    fn caller(&self, headers: &HeaderMap) -> Option<RunCaller>;
}

/// Today's scheme: one bearer token for the orchestrator, one for the injector and one per agent,
/// from the deployment's configuration. Tokens are compared by SHA-256 digest so a wrong one costs
/// the same as a right one, and nothing here ever prints them.
#[derive(Debug)]
pub struct SharedTokens {
    orchestrator: [u8; 32],
    /// The injector's token, when the deployment runs one: the only caller besides the orchestrator
    /// that may read a run's lease (ADR 0084 decision 2, amended 2026-11-24).
    injector: Option<[u8; 32]>,
    /// The operator's pod-minute meter token, when the deployment runs one: the only caller of the
    /// account route, and refused everything else.
    meter: Option<[u8; 32]>,
    /// The model gateway's token, when it verifies agents' signed calls itself: it reads which
    /// account pays for a run, with the run's thread token, and nothing else.
    gateway: Option<[u8; 32]>,
    agents: BTreeMap<[u8; 32], AgentId>,
}

impl SharedTokens {
    /// The orchestrator's token and each agent's.
    pub fn new<I>(orchestrator: &str, agents: I) -> Self
    where
        I: IntoIterator<Item = (String, AgentId)>,
    {
        SharedTokens {
            orchestrator: digest(orchestrator),
            injector: None,
            meter: None,
            gateway: None,
            agents: agents
                .into_iter()
                .map(|(token, agent)| (digest(&token), agent))
                .collect(),
        }
    }
}

impl SharedTokens {
    /// The same scheme with the injector's token: the caller that may read a run's lease and may do
    /// nothing else.
    #[must_use]
    pub fn with_injector(mut self, injector: &str) -> Self {
        self.injector = Some(digest(injector));
        self
    }
}

impl SharedTokens {
    /// The same scheme with the meter's token: the caller that may ask which account a run is
    /// charged to and may do nothing else.
    #[must_use]
    pub fn with_meter(mut self, meter: &str) -> Self {
        self.meter = Some(digest(meter));
        self
    }
}

impl SharedTokens {
    /// The same scheme with the gateway's token: the caller that may read which account pays for a
    /// run, with the run's thread token, and may do nothing else.
    #[must_use]
    pub fn with_gateway(mut self, gateway: &str) -> Self {
        self.gateway = Some(digest(gateway));
        self
    }
}

fn digest(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

impl RunCallerAuth for SharedTokens {
    fn caller(&self, headers: &HeaderMap) -> Option<RunCaller> {
        let presented = headers
            .get(header::AUTHORIZATION)?
            .to_str()
            .ok()?
            .strip_prefix("Bearer ")?;
        let presented = digest(presented);
        // Constant time for the fixed callers, so a wrong token costs what a right one does (the
        // digests are fixed size). The agents' lookup below is a `BTreeMap` keyed by the SHA-256
        // digest of the presented value: harmless, since the keys compared are hashes of it.
        let is = |token: &[u8; 32]| bool::from(presented[..].ct_eq(&token[..]));
        if is(&self.orchestrator) {
            return Some(RunCaller::Orchestrator);
        }
        if self.injector.as_ref().is_some_and(is) {
            return Some(RunCaller::Injector);
        }
        if self.meter.as_ref().is_some_and(is) {
            return Some(RunCaller::Meter);
        }
        if self.gateway.as_ref().is_some_and(is) {
            return Some(RunCaller::Gateway);
        }
        self.agents.get(&presented).cloned().map(RunCaller::Agent)
    }
}

/// The bind body: what the orchestrator sends at run creation (ADR 0084 decision 1). It names
/// people and agents and holds no value.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BindBody {
    /// The root run's id.
    pub run: String,
    /// The agent the run is bound to.
    pub agent: String,
    /// The thread the run belongs to: a UUID.
    pub thread: String,
    /// The person the run spends for.
    pub person: String,
    /// The model endpoint the lease is for, when the binding names one.
    pub model: Option<String>,
    /// The run's deadline, RFC 3339. The broker caps it at 24 hours.
    pub expires_at: String,
}

/// The lease body: the one answer that holds a secret, beside the account whose call it is.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LeaseBody {
    token: String,
    /// The run's person as an `AccountId`: the identity provider's `sub` (ADR 0108). Never logged.
    account_id: String,
    expires_at: Timestamp,
}

/// The payer body: the gateway's answer, the account and until when it holds. No credential.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PayerBody {
    /// The run's person as an `AccountId` (ADR 0108). Never logged.
    account_id: String,
    expires_at: Timestamp,
}

/// The account body: the run's person and nothing else.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountBody {
    /// The run's person as an `AccountId`: the identity provider's `sub` (ADR 0108). Never logged.
    account_id: String,
}

/// The refusal body: the ruled slug and nothing else.
#[derive(Serialize)]
struct Refusal {
    code: &'static str,
}

struct RouteState<L, A> {
    leases: Arc<L>,
    auth: Arc<A>,
    /// The orchestrator's thread-tools keys, which verify the thread token the injector and the
    /// gateway forward. `None`: no such token verifies, and their every lookup is refused.
    threads: Option<Arc<ThreadToolsKeys>>,
}

// Hand-written: `derive` would require `L` and `A` to be `Clone`, and the two `Arc`s are the only
// state the handlers clone.
impl<L, A> Clone for RouteState<L, A> {
    fn clone(&self) -> Self {
        RouteState {
            leases: Arc::clone(&self.leases),
            auth: Arc::clone(&self.auth),
            threads: self.threads.clone(),
        }
    }
}

/// The four routes over `leases`, authenticated by `auth`, with the thread-tools keys that verify
/// the thread token of the injector's and the gateway's lookups (`None`: every such lookup is
/// refused, `401 thread_token_invalid`).
pub fn router<L, A>(leases: Arc<L>, auth: Arc<A>, threads: Option<ThreadToolsKeys>) -> Router
where
    L: RunLeases,
    A: RunCallerAuth,
{
    let state = RouteState {
        leases,
        auth,
        threads: threads.map(Arc::new),
    };
    Router::new()
        .route("/internal/runs", post(bind::<L, A>))
        .route("/internal/runs/{run}", delete(unbind::<L, A>))
        .route("/internal/runs/{run}/lease", get(lease::<L, A>))
        .route("/internal/runs/{run}/account", get(account::<L, A>))
        .with_state(state)
}

fn refuse(status: StatusCode, code: &'static str) -> Response {
    (status, Json(Refusal { code })).into_response()
}

fn unauthenticated() -> Response {
    let mut response = refuse(StatusCode::UNAUTHORIZED, "unauthenticated");
    response.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        header::HeaderValue::from_static("Bearer"),
    );
    response
}

/// `true` when every id the body names fits the cap.
fn fits(body: &BindBody) -> bool {
    let fits = |value: &str| !value.is_empty() && value.chars().count() <= MAX_FIELD_CHARS;
    fits(&body.run)
        && fits(&body.agent)
        && fits(&body.thread)
        && fits(&body.person)
        && body.model.as_deref().is_none_or(fits)
}

async fn bind<L, A>(
    State(state): State<RouteState<L, A>>,
    headers: HeaderMap,
    body: Result<Json<BindBody>, axum::extract::rejection::JsonRejection>,
) -> Response
where
    L: RunLeases,
    A: RunCallerAuth,
{
    match state.auth.caller(&headers) {
        Some(RunCaller::Orchestrator) => {}
        Some(RunCaller::Agent(_) | RunCaller::Injector | RunCaller::Meter | RunCaller::Gateway) => {
            return refuse(StatusCode::FORBIDDEN, "not_allowed");
        }
        None => return unauthenticated(),
    }
    let Json(body) = match body {
        Ok(body) => body,
        Err(_) => return refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_binding"),
    };
    if !fits(&body) {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_binding");
    }
    let Ok(expires_at) = body.expires_at.parse::<Timestamp>() else {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_binding");
    };
    let Ok(thread) = body.thread.parse::<ThreadId>() else {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_binding");
    };
    let binding = RunBinding {
        run: RunId::new(&body.run),
        agent: AgentId(body.agent),
        thread,
        person: orch_core::UserId::new(&body.person),
        model: body.model,
        expires_at,
    };
    match state.leases.bind(binding).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => refusal(error),
    }
}

async fn unbind<L, A>(
    State(state): State<RouteState<L, A>>,
    headers: HeaderMap,
    Path(run): Path<String>,
) -> Response
where
    L: RunLeases,
    A: RunCallerAuth,
{
    match state.auth.caller(&headers) {
        Some(RunCaller::Orchestrator) => {}
        Some(RunCaller::Agent(_) | RunCaller::Injector | RunCaller::Meter | RunCaller::Gateway) => {
            return refuse(StatusCode::FORBIDDEN, "not_allowed");
        }
        None => return unauthenticated(),
    }
    if run.is_empty() || run.chars().count() > MAX_FIELD_CHARS {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_binding");
    }
    match state.leases.unbind(&RunId::new(&run)).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => refusal(error),
    }
}

async fn lease<L, A>(
    State(state): State<RouteState<L, A>>,
    headers: HeaderMap,
    Path(run): Path<String>,
) -> Response
where
    L: RunLeases,
    A: RunCallerAuth,
{
    let caller = match state.auth.caller(&headers) {
        Some(caller) => caller,
        None => return unauthenticated(),
    };
    let pass = if caller.needs_thread_pass() {
        match thread_pass(&headers, state.threads.as_deref()) {
            Ok(pass) => Some(pass),
            Err(code) => return refuse(StatusCode::UNAUTHORIZED, code),
        }
    } else {
        None
    };
    let run = RunId::new(&run);
    if caller == RunCaller::Gateway {
        return match state.leases.payer(&run, &caller, pass.as_ref()).await {
            Ok(payer) => no_store(
                (
                    StatusCode::OK,
                    Json(PayerBody {
                        account_id: payer.account.to_string(),
                        expires_at: payer.expires_at,
                    }),
                )
                    .into_response(),
            ),
            Err(error) => refusal(error),
        };
    }
    match state.leases.lease(&run, &caller, pass.as_ref()).await {
        Ok(lease) => {
            let body = LeaseBody {
                token: lease.token().expose().to_owned(),
                account_id: lease.account().to_string(),
                expires_at: lease.expires_at(),
            };
            let mut response = (StatusCode::OK, Json(body)).into_response();
            response.headers_mut().insert(
                header::CACHE_CONTROL,
                header::HeaderValue::from_static("no-store"),
            );
            response
        }
        Err(error) => refusal(error),
    }
}

async fn account<L, A>(
    State(state): State<RouteState<L, A>>,
    headers: HeaderMap,
    Path(run): Path<String>,
) -> Response
where
    L: RunLeases,
    A: RunCallerAuth,
{
    let caller = match state.auth.caller(&headers) {
        Some(caller) => caller,
        None => return unauthenticated(),
    };
    match state.leases.account(&RunId::new(&run), &caller).await {
        Ok(account) => {
            let body = AccountBody {
                account_id: account.to_string(),
            };
            let mut response = (StatusCode::OK, Json(body)).into_response();
            response.headers_mut().insert(
                header::CACHE_CONTROL,
                header::HeaderValue::from_static("no-store"),
            );
            response
        }
        Err(error) => refusal(error),
    }
}

/// `response` with `Cache-Control: no-store`.
fn no_store(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

/// The pass of the thread token the request forwards ([`THREAD_TOKEN_HEADER`]), verified with
/// `keys` now, or the slug of the `401` that refuses it: `thread_token_required` without exactly
/// one such header, `thread_token_invalid` for a token that does not verify or a deployment with no
/// keys. Nothing of the token is logged or answered.
fn thread_pass(
    headers: &HeaderMap,
    keys: Option<&ThreadToolsKeys>,
) -> Result<ThreadPass, &'static str> {
    let mut values = headers.get_all(THREAD_TOKEN_HEADER).iter();
    let token = match (values.next(), values.next()) {
        (Some(value), None) => value.to_str().ok().map(str::trim).filter(|t| !t.is_empty()),
        _ => None,
    };
    let Some(token) = token else {
        return Err("thread_token_required");
    };
    let Some(keys) = keys else {
        return Err("thread_token_invalid");
    };
    // Which check failed is not answered and not logged (the routes never log): one slug for all.
    match orch_thread_token::verify(keys, token, Timestamp::now()) {
        Ok(claims) => Ok(ThreadPass {
            thread: claims.thread,
            agent: claims.agent,
        }),
        Err(_) => Err("thread_token_invalid"),
    }
}

/// The ruled refusal: the slug is the contract's, the status the one a client acts on.
fn refusal(error: RunLeaseError) -> Response {
    match error {
        RunLeaseError::NotBound => refuse(StatusCode::NOT_FOUND, "run_not_bound"),
        RunLeaseError::Expired => refuse(StatusCode::GONE, "lease_expired"),
        RunLeaseError::Conflict => refuse(StatusCode::CONFLICT, "run_already_bound"),
        RunLeaseError::Unavailable(_) => refuse(StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
        RunLeaseError::AccountNotOpaque => {
            refuse(StatusCode::UNPROCESSABLE_ENTITY, "account_not_opaque")
        }
        RunLeaseError::ThreadMismatch => refuse(StatusCode::FORBIDDEN, "thread_mismatch"),
    }
}
