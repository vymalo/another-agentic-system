//! `POST /github/apps/{hook}/webhook`: the webhooks of each person's GitHub App (ADR 0136).
//!
//! One URL for each App: `{hook}` is the orchestrator's own random id, minted before the App's manifest is sent.
//! The guard runs in this order, and answers before anything is written:
//!
//! | Step | Fails with |
//! |---|---|
//! | 1. `{hook}` is known | 404, the body is not read |
//! | 2. the body is within the limit and arrives within the read timeout | 413, 408 |
//! | 3. `X-Hub-Signature-256` matches under one of the App's secrets | 401 |
//! | 4. `X-GitHub-Hook-Installation-Target-ID` is the hook's App id | 401 |
//!
//! The handler then reads `X-GitHub-Event` (not signed: it only selects the reading). `ping` is 204. A CI result
//! (`check_run`, `workflow_run`, `completed`) is read by the same code as `POST /webhooks/github` and stored
//! under the same key, so the gate sees one report whichever route brought it; `check_suite` is acknowledged and
//! not stored, as there. Every other event is [classified](classify) to a thread key and a decision, and the
//! [ledger](orch_ports::GithubDeliveryLedger) does the rest in one step: a duplicate (same delivery id, or same
//! body digest) is 202 and changes nothing, the limits lower work to a notification, and the inbox row is
//! committed **before** 202.
//!
//! An event dated more than [`GithubAppsConfig::max_age`] ago is 202 and dropped: GitHub redelivers within
//! three days only, so a replay after the dedupe rows are gone is bounded. The App's own events are never stored,
//! so the agent cannot loop on itself.
//!
//! Everything a person can set is in [`GithubAppsConfig`], with the conservative defaults of the ADR.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{Extension, Request, State};
use axum::http::StatusCode;
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use jiff::Timestamp;
use orch_api::{ApiError, Problem, SurfaceRoutes};
use orch_app::App;
use orch_ports::{
    Clock, Decision, GITHUB_APP_SOURCE, GithubAppEntry, GithubAppRegistry, GithubDeliveryLedger,
    GithubEvent, GithubLimits, IdGen, InboxId, InboxPayload, Ingested, NewDelivery, NewInbox,
    Ports,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::github::{self, Read};
use crate::signature::verify_github;
use crate::wire::{RefusalLog, read_limited, text};
use crate::{Secrets, wire};

pub mod classify;

use classify::{Class, Ctx, classify};

/// The route, with `{hook}` as it is written in the manifest.
pub const PATH: &str = "/github/apps/{hook}/webhook";
/// What precedes the hook in the address.
const PREFIX: &str = "/github/apps/";
/// What follows it.
const SUFFIX: &str = "/webhook";
/// The header that names the App.
pub const APP_ID_HEADER: &str = "x-github-hook-installation-target-id";

/// Everything a deployment may decide. [`Default`] is the ADR's most conservative choice.
#[derive(Debug, Clone)]
pub struct GithubAppsConfig {
    /// The most bytes of a body (`webhooks.githubApps.bodyLimit`). Default 5 MiB.
    pub body_limit: usize,
    /// How long a delivery may take to arrive and be answered. Default 10 s, as GitHub's own limit.
    pub read_timeout: Duration,
    /// How old an event's own date may be. Default 3 days, GitHub's redelivery window.
    pub max_age: Duration,
    /// How long dedupe rows are kept. Default 4 days: longer than `max_age`, so an event old enough to be
    /// accepted again is old enough to be refused.
    pub retain: Duration,
    /// Who may start work: the `author_association` values. Default `OWNER`, `MEMBER`, `COLLABORATOR`.
    pub triggers: Vec<String>,
    /// The label that starts a run, and the prefix of `label:<name>`. Default `kombi`.
    pub label: String,
    /// Whether a mention of the bot starts a run. Default on.
    pub mention: bool,
    /// The hourly limits. Default 10 starts an App, 3 a sender, 600 deliveries.
    pub limits: GithubLimits,
}

impl Default for GithubAppsConfig {
    fn default() -> Self {
        Self {
            body_limit: 5 * 1024 * 1024,
            read_timeout: wire::DEFAULT_REQUEST_TIMEOUT,
            max_age: Duration::from_secs(3 * 86_400),
            retain: Duration::from_secs(4 * 86_400),
            triggers: ["OWNER", "MEMBER", "COLLABORATOR"]
                .map(str::to_owned)
                .to_vec(),
            label: "kombi".to_owned(),
            mention: true,
            limits: GithubLimits::default(),
        }
    }
}

struct Shared<P: Ports> {
    app: Arc<App<P>>,
    registry: Arc<dyn GithubAppRegistry>,
    ledger: Arc<dyn GithubDeliveryLedger>,
    cfg: GithubAppsConfig,
    refusals: RefusalLog,
}

/// What the guard hands the handler: the App, and the bytes that were signed.
#[derive(Clone)]
struct Accepted {
    app: GithubAppEntry,
    body: axum::body::Bytes,
    event: String,
    delivery: String,
}

/// The route, as a machine route: no identity layer, its own guard.
pub fn routes<P: Ports>(
    app: Arc<App<P>>,
    registry: Arc<dyn GithubAppRegistry>,
    ledger: Arc<dyn GithubDeliveryLedger>,
    cfg: GithubAppsConfig,
) -> SurfaceRoutes {
    let state = Arc::new(Shared {
        app,
        registry,
        ledger,
        cfg,
        refusals: RefusalLog::new(PATH),
    });
    let router = Router::new()
        .route(PATH, post(accept::<P>))
        .with_state(Arc::clone(&state));
    SurfaceRoutes::new().machine(router, from_fn_with_state(state, guard::<P>))
}

/// The hook of an address `/github/apps/{hook}/webhook`.
fn hook_of(path: &str) -> Option<&str> {
    let hook = path.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
    (!hook.is_empty()
        && hook.len() <= 64
        && hook
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then_some(hook)
}

async fn guard<P: Ports>(
    State(state): State<Arc<Shared<P>>>,
    req: Request,
    next: Next,
) -> Response {
    // 1. The hook, before the body is read: an unknown one costs a lookup and nothing else.
    let Some(hook) = hook_of(req.uri().path()).map(str::to_owned) else {
        return Problem::new(StatusCode::NOT_FOUND, "not found").into_response();
    };
    let app = match state.registry.find(&hook).await {
        Ok(Some(app)) => app,
        Ok(None) => {
            tracing::debug!(route = PATH, "webhook for an unknown hook");
            return Problem::new(StatusCode::NOT_FOUND, "not found").into_response();
        }
        Err(e) => {
            tracing::error!(route = PATH, error = %e, "the App registry failed");
            return Problem::new(StatusCode::SERVICE_UNAVAILABLE, "try again").into_response();
        }
    };
    let served = async {
        match verify(&state, app, req).await {
            Ok(req) => next.run(req).await,
            Err(refusal) => refusal.into_response(),
        }
    };
    match tokio::time::timeout(state.cfg.read_timeout, served).await {
        Ok(response) => response,
        Err(_) => state
            .refusals
            .refuse(
                StatusCode::REQUEST_TIMEOUT,
                "the request did not arrive in time",
            )
            .into_response(),
    }
}

async fn verify<P: Ports>(
    state: &Shared<P>,
    app: GithubAppEntry,
    req: Request,
) -> Result<Request, Problem> {
    let (mut parts, body) = req.into_parts();
    // 2. Size and time.
    let bytes = read_limited(&parts.headers, body, state.cfg.body_limit)
        .await
        .map_err(|p| state.refusals.refused(p))?;
    // 3. The signature, on the raw bytes, under the current secret or the previous one.
    let unauthorized = |why| state.refusals.refuse(StatusCode::UNAUTHORIZED, why);
    let signature = text(&parts.headers, github::SIGNATURE_HEADER)
        .ok_or_else(|| unauthorized("missing or unreadable X-Hub-Signature-256"))?;
    let secrets = Secrets::new(app.secrets.clone())
        .map_err(|_| unauthorized("the App's webhook secret is not usable"))?;
    if !verify_github(&secrets, &bytes, signature) {
        return Err(unauthorized("the signature does not match"));
    }
    // 4. The App id (not signed: it can only reject a delivery that came to the wrong hook).
    let claimed = text(&parts.headers, APP_ID_HEADER).and_then(|v| v.trim().parse::<u64>().ok());
    if claimed != Some(app.app_id) {
        return Err(unauthorized("the delivery is not for this hook's App"));
    }
    let delivery = wire::delivery_id(&parts.headers, github::DELIVERY_HEADER);
    parts.extensions.insert(Accepted {
        app,
        body: bytes,
        event: text(&parts.headers, github::EVENT_HEADER)
            .unwrap_or_default()
            .trim()
            .to_owned(),
        delivery,
    });
    Ok(Request::from_parts(parts, axum::body::Body::empty()))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// Whether `dated` is older than `max_age` at `now`. An unreadable or absent date is not old.
fn is_stale(dated: Option<&str>, now: Timestamp, max_age: Duration) -> bool {
    let Some(at) = dated.and_then(|d| d.parse::<Timestamp>().ok()) else {
        return false;
    };
    now.as_second().saturating_sub(at.as_second())
        > i64::try_from(max_age.as_secs()).unwrap_or(i64::MAX)
}

fn unavailable(what: &str, error: &dyn std::fmt::Display) -> ApiError {
    tracing::error!(route = PATH, error = %error, "{what}");
    Problem::new(StatusCode::SERVICE_UNAVAILABLE, "try again").into()
}

async fn accept<P: Ports>(
    State(state): State<Arc<Shared<P>>>,
    accepted: Option<Extension<Accepted>>,
) -> Result<StatusCode, ApiError> {
    let Some(Extension(a)) = accepted else {
        tracing::error!(
            route = PATH,
            "the App webhook handler ran without its guard"
        );
        return Err(Problem::new(StatusCode::UNAUTHORIZED, "not verified").into());
    };
    let event = a.event.as_str();
    if event.is_empty() {
        return Err(Problem::bad_request("X-GitHub-Event is missing").into());
    }
    if event == "ping" {
        return Ok(StatusCode::NO_CONTENT);
    }
    let now = state.app.ports().clock().now();
    let digest = hex(&Sha256::digest(&a.body));
    // The delivery id is the sender's and not signed; without a usable one the digest stands in.
    let delivery = if a.delivery.is_empty() {
        digest.clone()
    } else {
        a.delivery.clone()
    };

    if matches!(event, "check_run" | "workflow_run") {
        return ci(&state, &a, event, now, delivery, digest).await;
    }

    let v: Value = serde_json::from_slice(&a.body)
        .map_err(|e| Problem::bad_request(format!("the body is not JSON: {e}")))?;
    let ctx = Ctx {
        hook: &a.app.hook,
        bot_login: &a.app.bot_login,
        cfg: &state.cfg,
    };
    let c = match classify(event, &v, &ctx) {
        Class::Ignored(why) => {
            tracing::debug!(route = PATH, hook = %a.app.hook, event, why, "App delivery acknowledged, not stored");
            return Ok(StatusCode::ACCEPTED);
        }
        Class::Event(c) => c,
    };
    if is_stale(c.dated.as_deref(), now, state.cfg.max_age) {
        tracing::info!(route = PATH, hook = %a.app.hook, event, "App delivery older than the maximum age, dropped");
        return Ok(StatusCode::ACCEPTED);
    }
    let new = NewDelivery {
        hook: a.app.hook.clone(),
        delivery_id: delivery.clone(),
        digest,
        event: event.to_owned(),
        sender: c.sender.clone(),
        wanted: c.wanted,
        retain: state.cfg.retain,
    };
    let ids = state.app.ports().ids();
    let row_id = InboxId(ids.new_id());
    let row = |decision: Decision| {
        Some(NewInbox {
            id: row_id,
            source: GITHUB_APP_SOURCE.to_owned(),
            idempotency_key: format!("{}:{delivery}", a.app.hook),
            payload: InboxPayload::GithubEvent(GithubEvent {
                hook: a.app.hook.clone(),
                delivery: delivery.clone(),
                event: event.to_owned(),
                action: c.action.clone(),
                decision,
                key: c.key.clone(),
                repository: c.repository.clone(),
                number: c.number,
                sender: c.sender.clone(),
                association: c.association.clone(),
                url: c.url.clone(),
                owner: a.app.owner.clone(),
                untrusted: c.untrusted.clone(),
                head_sha: c.head_sha.clone(),
                label: c.label.clone(),
                kombi: a.app.kombi.clone(),
            }),
            correlation: Some(c.key.clone()),
        })
    };
    // The row is committed before the answer: a failure is 503, and GitHub keeps the delivery as failed.
    let outcome = state
        .ledger
        .ingest(new, state.cfg.limits, now, &row)
        .await
        .map_err(|e| unavailable("the App delivery ledger failed", &e))?;
    match outcome {
        Ingested::Stored { decision } => tracing::info!(
            route = PATH, hook = %a.app.hook, app_id = a.app.app_id, event, action = ?c.action,
            delivery = %delivery, decision = decision.as_str(), wanted = c.wanted.as_str(),
            outcome = "stored", "github.delivery"
        ),
        Ingested::Duplicate => tracing::info!(
            route = PATH, hook = %a.app.hook, event, delivery = %delivery, outcome = "duplicate",
            "github.delivery"
        ),
    }
    Ok(StatusCode::ACCEPTED)
}

/// A CI result: the same reading and the same key as `POST /webhooks/github`, so the gate sees one report.
async fn ci<P: Ports>(
    state: &Shared<P>,
    a: &Accepted,
    event: &str,
    now: Timestamp,
    delivery: String,
    digest: String,
) -> Result<StatusCode, ApiError> {
    let (report, key, at) = match github::read(event, &a.body)? {
        Read::Ignored(why) => {
            tracing::debug!(route = PATH, hook = %a.app.hook, event, why, "App CI delivery acknowledged, not stored");
            return Ok(StatusCode::ACCEPTED);
        }
        Read::Report { report, key, at } => (report, key, at),
    };
    if now.as_second().saturating_sub(at.as_second())
        > i64::try_from(state.cfg.max_age.as_secs()).unwrap_or(i64::MAX)
    {
        return Ok(StatusCode::ACCEPTED);
    }
    // The report first (idempotent on its signed key), then the ledger: a failure between the two leaves a
    // delivery that is redelivered and found a duplicate by the report's key, never one that is lost.
    state
        .app
        .receive(github::SOURCE, &key, InboxPayload::CiReport(report))
        .await?;
    state
        .ledger
        .ingest(
            NewDelivery {
                hook: a.app.hook.clone(),
                delivery_id: delivery.clone(),
                digest,
                event: event.to_owned(),
                sender: None,
                wanted: Decision::Ci,
                retain: state.cfg.retain,
            },
            state.cfg.limits,
            now,
            &|_| None,
        )
        .await
        .map_err(|e| unavailable("the App delivery ledger failed", &e))?;
    tracing::info!(route = PATH, hook = %a.app.hook, event, delivery = %delivery, key, outcome = "stored", "github.delivery");
    Ok(StatusCode::ACCEPTED)
}
