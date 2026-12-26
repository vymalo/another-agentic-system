//! The broker's internal run routes (ADR 0084 decisions 1, 2, 5 and 6).
//!
//! Four routes, served on the broker's **internal listener only** (the chart and the NetworkPolicy
//! are ANR-147b; they are in no schema of `orchestrator/schema`, and a test here holds that):
//!
//! | Route | Caller | Answer |
//! |---|---|---|
//! | `POST /internal/runs` | the orchestrator | `204`; `409 run_already_bound` for a different binding of the same run |
//! | `DELETE /internal/runs/{run}` | the orchestrator | `204`, idempotent |
//! | `GET /internal/runs/{run}/lease` | the orchestrator or the injector, never an agent | `200 {token, accountId, expiresAt}`, `Cache-Control: no-store` |
//! | `GET /internal/runs/{run}/account` | the operator's meter identity alone | `200 {accountId}`, `Cache-Control: no-store`; `run_not_bound` for an unknown run, an ended one past the tombstone bound and every other caller; `422 account_not_opaque` when the run's person is not an `AccountId` |
//!
//! A refusal is one of the ruled slugs: `run_not_bound` (`404`), `lease_expired` (`410`),
//! `account_not_opaque` (`422`, ADR 0108) and `unavailable` (`503`), plus `unauthenticated` (`401`) and `not_allowed` (`403`) for the door.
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
use orch_core::AgentId;
use orch_ports::{RunBinding, RunCaller, RunId, RunLeaseError, RunLeases};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq as _;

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
    /// The token of the service that erases accounts, when the deployment runs one: the only caller of
    /// the erase route ([`erase_router`]), and refused everything else.
    eraser: Option<[u8; 32]>,
    /// The token of the service through which staff block a person, when the deployment runs one: the only
    /// caller of the block routes ([`block_router`]), and refused everything else.
    blocker: Option<[u8; 32]>,
    /// The token of the service through which support staff list the reports on an answer, when the deployment
    /// runs one: the only caller of that list ([`crate::report_router`]), and refused everything else.
    report_reader: Option<[u8; 32]>,
    /// The token of the service that counts what a shared project uses, when the deployment runs one: the only
    /// caller that may ask who may use a project's chat ([`crate::project_router`]), and refused everything else.
    project_reader: Option<[u8; 32]>,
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
            eraser: None,
            blocker: None,
            report_reader: None,
            project_reader: None,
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
    /// The same scheme with the eraser's token: the caller that may erase a person's account and may do
    /// nothing else.
    #[must_use]
    pub fn with_eraser(mut self, eraser: &str) -> Self {
        self.eraser = Some(digest(eraser));
        self
    }

    /// The same scheme with the blocker's token: the caller that may block a person and lift the block, and
    /// may do nothing else.
    #[must_use]
    pub fn with_blocker(mut self, blocker: &str) -> Self {
        self.blocker = Some(digest(blocker));
        self
    }

    /// The same scheme with the report reader's token: the caller that may list the reports on an answer
    /// and open one, and may do nothing else.
    #[must_use]
    pub fn with_report_reader(mut self, reader: &str) -> Self {
        self.report_reader = Some(digest(reader));
        self
    }

    /// The same scheme with the project reader's token: the caller that may ask who may use a shared project's
    /// chat and whom the work counts for, and may do nothing else.
    #[must_use]
    pub fn with_project_reader(mut self, reader: &str) -> Self {
        self.project_reader = Some(digest(reader));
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
        if self.eraser.as_ref().is_some_and(is) {
            return Some(RunCaller::Eraser);
        }
        if self.blocker.as_ref().is_some_and(is) {
            return Some(RunCaller::Blocker);
        }
        if self.report_reader.as_ref().is_some_and(is) {
            return Some(RunCaller::ReportReader);
        }
        if self.project_reader.as_ref().is_some_and(is) {
            return Some(RunCaller::ProjectReader);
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
}

// Hand-written: `derive` would require `L` and `A` to be `Clone`, and the two `Arc`s are the only
// state the handlers clone.
impl<L, A> Clone for RouteState<L, A> {
    fn clone(&self) -> Self {
        RouteState {
            leases: Arc::clone(&self.leases),
            auth: Arc::clone(&self.auth),
        }
    }
}

/// The three routes over `leases`, authenticated by `auth`.
pub fn router<L, A>(leases: Arc<L>, auth: Arc<A>) -> Router
where
    L: RunLeases,
    A: RunCallerAuth,
{
    let state = RouteState { leases, auth };
    Router::new()
        .route("/internal/runs", post(bind::<L, A>))
        .route("/internal/runs/{run}", delete(unbind::<L, A>))
        .route("/internal/runs/{run}/lease", get(lease::<L, A>))
        .route("/internal/runs/{run}/account", get(account::<L, A>))
        .with_state(state)
}

pub(crate) fn refuse(status: StatusCode, code: &'static str) -> Response {
    (status, Json(Refusal { code })).into_response()
}

pub(crate) fn unauthenticated() -> Response {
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
        Some(
            RunCaller::Agent(_)
            | RunCaller::Injector
            | RunCaller::Meter
            | RunCaller::Eraser
            | RunCaller::Blocker
            | RunCaller::ReportReader
            | RunCaller::ProjectReader,
        ) => {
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
    let binding = RunBinding {
        run: RunId::new(&body.run),
        agent: AgentId(body.agent),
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
        Some(
            RunCaller::Agent(_)
            | RunCaller::Injector
            | RunCaller::Meter
            | RunCaller::Eraser
            | RunCaller::Blocker
            | RunCaller::ReportReader
            | RunCaller::ProjectReader,
        ) => {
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
    match state.leases.lease(&RunId::new(&run), &caller).await {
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
    }
}
