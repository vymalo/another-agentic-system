//! The HTTP edge of the orchestrator over [`orch_app::App`]: authentication through the
//! `Authenticator` port, RFC 9457 problems, the handlers of the resource API (agents, thread list and details, export, cancel,
//! fork, branches) and health.
//!
//! The chat API is served only as CrateStack procedures (ADR 0125): [`router_with_surfaces`] builds the handlers into an
//! internal router that `orch_rpc` forwards each procedure to, and mounts `/rpc` (behind the identity layer) and `/public/rpc`
//! (behind the public routes' rate limit). The routes that stay plain are the probes, the OAuth callback, the client metadata
//! document, the thread export, the upload of a person's file and the three artifact downloads. The schemas are in
//! `orchestrator/schema`.
//!
//! Interaction surfaces (AG-UI, MCP) are separate crates. Each builds [`SurfaceRoutes`], and
//! [`router_with_surfaces`] mounts them behind the same identity layer, so a surface cannot forget
//! authentication. The one exception is a [machine route](SurfaceRoutes::machine): a route for a
//! caller that has no oauth2-proxy cookie (an MCP client with a bearer token), which the surface
//! guards itself.
//!
//! Identity is whatever the application's `Authenticator` ([ADR 0033]) makes of the request's
//! credentials: the `Authorization: Bearer` token, and the `X-Auth-Request-Email` header
//! oauth2-proxy sets. Requests it does not authenticate are refused everywhere except `/healthz`,
//! `/readyz` and `/metrics` (fail closed): 401, with `WWW-Authenticate: Bearer` when a bearer token
//! is a credential it reads, or 503 when it cannot tell (the token issuer's keys cannot be
//! fetched). `/readyz` is 503 while it cannot authenticate. **The identity header is only
//! trustworthy behind a proxy that strips client-supplied copies.**
//!
//! [ADR 0033]: ../../../docs/decisions/0033-the-orchestrator-is-an-oauth2-resource-server.md

mod account;
mod account_sharing;
mod account_stops;
mod answer_ratings;
mod answer_reports;
mod api_keys;
mod approvals;
mod artifacts;
mod attachments;
mod auth;
mod authorize_limit;
mod bearer;
mod blocks;
pub mod catalog;
mod checkpoints;
pub mod client_version;
mod cloud_agent_sharing;
mod cloud_agents;
mod comments;
pub mod cors;
mod devices;
mod export;
mod extract;
mod files;
mod handoffs;
mod host;
mod imports;
mod key_gate;
mod key_pledges;
mod lessons;
pub mod limiter;
mod links;
mod memory;
mod metrics;
mod model_keys;
mod my_files;
mod my_skills;
mod oauth;
mod problem;
mod profiles;
mod projects;
mod prompt_signature;
mod prompts;
mod public_auth;
mod routes;
mod rpc_metrics;
mod safety_stops;
mod schedules;
mod search;
mod shared;
mod signup;
pub mod sse;
mod tasks;
mod team_members;
mod teams;
pub mod trace;
mod usage;
mod user_tools;

use std::sync::Arc;
use std::time::Duration;

use std::convert::Infallible;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Request};
use axum::middleware::from_fn_with_state;
use axum::response::IntoResponse;
use axum::routing::Route;
use axum::routing::{delete, get, patch, post, put};
use orch_app::App;
use orch_ports::Ports;
use tower::{Layer, Service};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::limiter::PublicLimiter;

pub use account::erase_account_for_service;
pub use answer_ratings::{
    count_answer_ratings_for_service, list_rated_answers_for_service, open_rated_answer_for_service,
};
pub use answer_reports::{list_answer_reports_for_service, open_answer_report_for_service};
pub use artifacts::{
    CACHE_CONTROL as ARTIFACT_CACHE_CONTROL,
    CONTENT_SECURITY_POLICY as ARTIFACT_CONTENT_SECURITY_POLICY, MAX_SVG_INLINE_BYTES,
};
pub use auth::IDENTITY_HEADER;
pub use authorize_limit::{AuthorizeLimiter, AuthorizeLimits, MAX_PEOPLE};
pub use bearer::bearer_token;
pub use blocks::switch_block_for_service;
pub use catalog::{ApiSpec, Catalog, CatalogError, CatalogSpec, LinkSpec};
pub use export::{
    FORMAT as EXPORT_FORMAT, ORCHESTRATOR_REVISION, UNKNOWN as UNKNOWN_BUILD,
    VERSION as EXPORT_VERSION,
};
pub use extract::{ApiJson, ApiQuery};
pub use host::{host_allowed, is_host_authority};
pub use limiter::{
    FAILURE_EXTRA, Limited, LinkKey, PublicAccess, PublicLimitStore, PublicLimits, Refusal,
    StreamPermit,
};
pub use oauth::{
    CALLBACK_PATH as OAUTH_CALLBACK_PATH, ClientMetadata, ClientMetadataError,
    RESERVED_PATHS as CLIENT_METADATA_RESERVED_PATHS,
};
pub use orch_prompt_envelope::Received;
pub use problem::{ApiError, Problem};
pub use projects::project_access_for_service;
pub use prompt_signature::{
    Intake as PromptIntake, check_prompt_signature, key_signed_prompt, prompt_user_signature,
};
pub use public_auth::BrowserAuth;
pub use routes::{ThreadsQuery, parse_thread_id, thread_view, threads_page};
pub use search::{SearchPage, SearchQuery, SearchRefusal, search_page};
pub use shared::too_many_streams;
pub use tasks::run_problem;

/// Everything configurable about the router.
#[derive(Debug, Clone)]
pub struct ApiConfig {
    /// Interval of the SSE `: keepalive` comment (15 s per the contract; shorter in tests).
    /// Not used by the resource API itself: surfaces read it and pass it to their streams.
    pub sse_keepalive: Duration,
    /// How long an SSE stream stays open before it ends and the client reopens it with
    /// `Last-Event-ID` (60 s, the contract's lifetime per ADR 0082; shorter in tests). The budget
    /// of a stream is the shortest of this, the credential's expiry plus its leeway, and
    /// [`MAX_STREAM`](sse::MAX_STREAM). Not used by the resource API itself: surfaces read it and
    /// pass it to their streams, like [`sse_keepalive`](Self::sse_keepalive).
    pub sse_lifetime: Duration,
    /// Request timeout for everything except the SSE stream.
    pub request_timeout: Duration,
    /// The rate limit of the public routes (ADR 0040, section 10): `Some` builds the limiter, and
    /// the default is the ADR's starting numbers. `None` builds none, and the public routes then
    /// answer the uniform 404 to everything: **public sharing fails closed without a limiter**,
    /// and [`ApiConfig::check`] refuses a `sharing.mode: public` that has none, so the order the
    /// owner asked for (the limit before `public`) is enforced by the code.
    pub public_limits: Option<PublicLimits>,
    /// Where the buckets of [`public_limits`](Self::public_limits) are kept (sys#1084): `None` (the default) is the
    /// memory of this process, each replica counting for itself; `Some` is a store the replicas share (the
    /// `RateLimiter` port). A store that cannot answer makes the public routes `503`, never open.
    pub public_limit_store: Option<PublicLimitStore>,
    /// What a browser signs in with, served at `GET /api/public/auth` (ADR 0054, decision 7):
    /// `Some` when `auth.browser` is configured, and the route is a 404 otherwise.
    pub browser_auth: Option<BrowserAuth>,
    /// The origins whose pages may call every route from their own origin (CORS, ADR 0047): the
    /// desktop and mobile apps. Empty (the default): no CORS header is sent and a browser refuses
    /// every cross-origin call. See [`cors`] for what is allowed; credentials never are.
    pub cors_allowed_origins: Vec<String>,
    /// How often one person may start an OAuth authorization of a server of their own (ADR 0046,
    /// slice 4c): ten a minute by default, per person and per process. See [`AuthorizeLimits`].
    pub authorize_limits: AuthorizeLimits,
    /// How often one person may search their threads (ADR 0068): a burst of 20 and then two a second
    /// by default, per person and per process. See [`AuthorizeLimits`] (the same bucket).
    pub search_limits: AuthorizeLimits,
    /// The Client ID Metadata Document of this orchestrator, served at the path of its client
    /// identifier outside sign-in (ADR 0046, slice 4c): `Some` when `userToolServers.oauth
    /// .clientMetadataUrl` is set and credentials are kept, and no such route is mounted otherwise.
    pub client_metadata: Option<ClientMetadata>,
    /// The public API catalogue (ADR 0117, RFC 9727), served at `/.well-known/api-catalog` outside sign-in: `Some`
    /// in the binary, always; `None` (the default) mounts no such route.
    pub catalog: Option<Catalog>,
    /// `server.minClientVersion`: the lowest application version served. `Some`: a request of the
    /// resource API whose client states a lower version (header `X-Client-Version`), an unreadable
    /// one or none gets the problem of [`client_version`]. `None` (the default): no client is refused.
    pub min_client_version: Option<client_version::ClientVersion>,
    /// `auth.signingClients` (ADR 0087, decision 1): the clients whose prompts must carry
    /// a person's envelope in `Prompt-User-Signature` on the resource API's routes that write a
    /// person's words, `startChildSession` and `forkThread`. Empty (the default) asks nobody. A composer that mounts the AG-UI
    /// surface gives it the same list.
    pub signing_clients: Vec<String>,
    /// The `Host` values a request on this listener may carry; `None` (the default) checks none.
    ///
    /// It is what an **unauthenticated** listener has instead of a credential (ADR 0099 decision 6):
    /// a page of a foreign origin reaches `127.0.0.1` from a browser on the same machine through
    /// DNS rebinding, so the loopback socket alone does not say the caller is the person. A request
    /// whose `Host` is not one of these — matched exactly but for case — is a `421`
    /// `host_not_allowed`, before CORS, identity or any route. The binary fills it with the address
    /// the listener was bound to and the loopback names of its port, and only under
    /// `auth.mode: internal`; every mode that authenticates leaves it `None`, so nothing changes
    /// there. Each value must be a `Host` value ([`is_host_authority`]).
    pub host_authorities: Option<Vec<String>>,
    /// `server.basePath`: the path every route is served under but `/healthz`, `/readyz` and
    /// `/metrics`, so that several services can share one host behind an edge. `None` or `/` (the
    /// default): the routes are at the root, as they always were. `/chat` serves
    /// `/chat/rpc/...`, `/chat/public/rpc/...`, the routes that stay plain (the export, the file upload, the downloads), the
    /// OAuth callback, the client metadata document and the API catalogue under `/chat`, and nothing at
    /// the old paths (a `404`): a hard cutover. The links the API hands out (`Location`, a kept
    /// file's address) carry it. [`ApiConfig::check`] refuses a path the router cannot nest.
    pub base_path: Option<String>,
    /// `server.compressChatLists`: the lists of chats are gzipped for a client that accepts it
    /// ([`orch_rpc::compress_chat_lists`]). Off by default.
    pub compress_chat_lists: bool,
}

/// How often one person may search their threads by default (ADR 0068): a burst of 20, then two a second, per
/// surface and per process.
pub const SEARCH_LIMITS: AuthorizeLimits = AuthorizeLimits {
    burst: 20,
    refill: Duration::from_millis(500),
};

impl Default for ApiConfig {
    fn default() -> Self {
        ApiConfig {
            sse_keepalive: Duration::from_secs(15),
            sse_lifetime: Duration::from_secs(60),
            request_timeout: Duration::from_secs(30),
            public_limits: Some(PublicLimits::default()),
            public_limit_store: None,
            browser_auth: None,
            cors_allowed_origins: Vec::new(),
            authorize_limits: AuthorizeLimits::default(),
            search_limits: SEARCH_LIMITS,
            client_metadata: None,
            catalog: None,
            min_client_version: None,
            signing_clients: Vec::new(),
            host_authorities: None,
            base_path: None,
            compress_chat_lists: false,
        }
    }
}

/// Why an [`ApiConfig`] cannot serve the application it is given.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ApiConfigError {
    /// `sharing.mode: public` and no limiter for the public routes.
    #[error("sharing.mode is public but the public routes have no rate limiter")]
    PublicWithoutLimiter,
    /// A `Host` value no request can carry, in [`ApiConfig::host_authorities`]: an allow-list
    /// holding it would only look like a rule.
    #[error(
        "`{0}` is not a Host value: a name or an address, with or without a port, and nothing else"
    )]
    HostAuthorityNotAHost(String),
    /// [`ApiConfig::base_path`] is not `/` or a path the router can nest every route under: it
    /// starts with `/`, has no trailing slash, and each segment is one or more of RFC 3986's
    /// unreserved characters but not `.` or `..`.
    #[error("the base path is not / or a path like /chat with no trailing slash")]
    BasePath,
}

impl ApiConfig {
    /// Checks that this configuration can serve `app`: a deployment that allows public sharing has
    /// the limiter of the public routes (ADR 0040, section 10), and every `Host` of
    /// [`host_authorities`](Self::host_authorities) is one a request can carry. A binary calls it
    /// at startup and refuses to start (exit 78) when it fails.
    ///
    /// # Errors
    /// [`ApiConfigError::PublicWithoutLimiter`], [`ApiConfigError::HostAuthorityNotAHost`].
    pub fn check<P: Ports>(&self, app: &App<P>) -> Result<(), ApiConfigError> {
        if app.sharing().mode() == orch_app::SharingMode::Public && self.public_limits.is_none() {
            return Err(ApiConfigError::PublicWithoutLimiter);
        }
        if let Some(authorities) = &self.host_authorities
            && let Some(bad) = authorities
                .iter()
                .find(|authority| !is_host_authority(authority))
        {
            return Err(ApiConfigError::HostAuthorityNotAHost(bad.clone()));
        }
        if let Some(path) = &self.base_path
            && !is_base_path(path)
        {
            return Err(ApiConfigError::BasePath);
        }
        Ok(())
    }

    /// [`base_path`](Self::base_path) as the routes use it: empty for the root, else the path
    /// (`/chat`), so that a route's address is this and its own path.
    pub fn route_prefix(&self) -> &str {
        match self.base_path.as_deref() {
            None | Some("/") => "",
            Some(path) => path,
        }
    }
}

/// `/`, or `/` and segments of RFC 3986's unreserved characters joined by `/`, none empty, `.` or
/// `..`, at most 256 bytes: the rule of `server.basePath` in the configuration's own words.
fn is_base_path(raw: &str) -> bool {
    if raw == "/" {
        return true;
    }
    let Some(rest) = raw.strip_prefix('/') else {
        return false;
    };
    raw.len() <= 256
        && rest.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
        })
}

pub(crate) struct ApiState<P: Ports> {
    pub(crate) app: Arc<App<P>>,
    /// The durations of the procedures (ADR 0127), for `/metrics`.
    pub(crate) rpc: Arc<rpc_metrics::RpcMetrics>,
    /// The brake on starting an OAuth authorization (per person, in this process).
    pub(crate) authorize: Arc<AuthorizeLimiter>,
    /// The brake on starting the link of an external account (per person, in this process).
    pub(crate) links: Arc<AuthorizeLimiter>,
    /// The brake on searching (per person, in this process).
    pub(crate) search: Arc<AuthorizeLimiter>,
    /// The brake on test pushes (per person, in this process).
    pub(crate) test_push: Arc<AuthorizeLimiter>,
    /// [`ApiConfig::signing_clients`].
    pub(crate) signing_clients: Arc<[String]>,
    /// [`ApiConfig::route_prefix`]: what a link the API hands out (a `Location`, a kept file's
    /// address) starts with. Empty for the root.
    pub(crate) route_prefix: Arc<str>,
}

impl<P: Ports> Clone for ApiState<P> {
    fn clone(&self) -> Self {
        ApiState {
            app: Arc::clone(&self.app),
            rpc: Arc::clone(&self.rpc),
            authorize: Arc::clone(&self.authorize),
            links: Arc::clone(&self.links),
            search: Arc::clone(&self.search),
            test_push: Arc::clone(&self.test_push),
            signing_clients: Arc::clone(&self.signing_clients),
            route_prefix: Arc::clone(&self.route_prefix),
        }
    }
}

/// The routes an interaction surface contributes, already bound to their own state.
///
/// `plain` routes get the request timeout; `streaming` routes (SSE) do not. Both sit behind
/// the identity layer once mounted by [`router_with_surfaces`], and a handler can take
/// `Extension<orch_ports::Principal>` (who is calling and their roles; pass it to the application,
/// which enforces ADR 0033). `machine` routes sit behind neither. `public` routes (ADR 0040) sit
/// outside the identity layer too, but behind the rate limit and the headers of the public routes.
#[derive(Debug, Default)]
pub struct SurfaceRoutes {
    plain: Router,
    streaming: Router,
    machine: Router,
    public: Router,
}

impl SurfaceRoutes {
    /// No routes.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds request/response routes (subject to the request timeout).
    #[must_use]
    pub fn plain(mut self, routes: Router) -> Self {
        self.plain = self.plain.merge(routes);
        self
    }

    /// Adds streaming routes (no timeout).
    #[must_use]
    pub fn streaming(mut self, routes: Router) -> Self {
        self.streaming = self.streaming.merge(routes);
        self
    }

    /// Adds machine routes (ADR 0016, ADR 0019): routes for a caller that is not a person behind
    /// oauth2-proxy, so they sit **outside** the identity layer, and outside the request timeout
    /// (a machine route may be a long call).
    ///
    /// `guard` is the surface's own authentication, a tower layer (an HMAC check, a bearer check)
    /// that wraps `routes` here, so a machine route cannot be added without one. It must fail
    /// closed and never read `X-Auth-Request-Email` (the edge does not set it on these paths, and
    /// a client can send anything): the caller's identity is whatever the surface's own credential
    /// says it is.
    #[must_use]
    pub fn machine<L>(mut self, routes: Router, guard: L) -> Self
    where
        L: Layer<Route> + Clone + Send + Sync + 'static,
        L::Service: Service<Request> + Clone + Send + Sync + 'static,
        <L::Service as Service<Request>>::Response: IntoResponse + 'static,
        <L::Service as Service<Request>>::Error: Into<Infallible> + 'static,
        <L::Service as Service<Request>>::Future: Send + 'static,
    {
        self.machine = self.machine.merge(routes.layer(guard));
        self
    }

    /// Adds public routes (ADR 0040): routes anybody may call, with no identity, for a thread its
    /// owner shared with the world. They sit **outside** the identity layer, like a machine route,
    /// and have no request timeout (they may stream), but every one passes the **rate limit** and
    /// the headers of the public routes (`Cache-Control: no-store`, `X-Robots-Tag: noindex,
    /// nofollow`); the limiter is in the request's extensions as a [`PublicAccess`], from which a
    /// stream takes its [`StreamPermit`]. A handler must **never** read a credential: the routes
    /// are unauthenticated by construction, and an `Authorization` header is ignored.
    #[must_use]
    pub fn public(mut self, routes: Router) -> Self {
        self.public = self.public.merge(routes);
        self
    }
}

/// `Cache-Control: private, no-store` on every answer at `/rpc/...`, however it was made: a person's
/// prompts, teams, threads and settings are never kept by a cache (ADR 0070, ADR 0125). The path is the
/// route's own, inside the base path. `/public/rpc/...` says `no-store` through the public routes' headers.
async fn no_store_for_rpc(
    request: Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let rpc = request.uri().path().starts_with("/rpc/");
    let mut response = next.run(request).await;
    if rpc {
        // the answers of the procedures say so themselves (a stream adds `no-transform`); the ones
        // that never reached one (the identity layer's 401, the minimum version's 426) say it here
        let headers = response.headers_mut();
        if !headers.contains_key(axum::http::header::CACHE_CONTROL) {
            headers.insert(
                axum::http::header::CACHE_CONTROL,
                axum::http::HeaderValue::from_static("private, no-store"),
            );
        }
        headers
            .entry(axum::http::HeaderName::from_static("x-robots-tag"))
            .or_insert(axum::http::HeaderValue::from_static("noindex, nofollow"));
    }
    response
}

/// `GET /healthz`, `GET /readyz` and `GET /metrics`, bound to `state` and without any layer (no
/// identity, no timeout): the one definition shared by [`router_with_surfaces`] and
/// [`health_router`].
fn health_routes<P: Ports>(state: ApiState<P>) -> Router {
    Router::new()
        .route("/healthz", get(routes::healthz::<P>))
        .route("/readyz", get(routes::readyz::<P>))
        .route("/metrics", get(metrics::serve::<P>))
        .with_state(state)
}

/// The layers every served router carries: body limit, request tracing and request ids. `prefix`
/// is the base path the routes are under (empty for the root), which the span's redaction reads.
fn edge_layers(router: Router, prefix: &str) -> Router {
    router
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(TraceLayer::new_for_http().make_span_with(trace::RedactedSpan::under(prefix)))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
}

/// Builds a router that serves `/healthz`, `/readyz` and `/metrics` and nothing else, for a
/// process that runs no HTTP interface (a worker-only orchestrator) but must answer probes and
/// be scraped.
///
/// It is the same handlers, and the same tracing and request-id layers, as the health routes of
/// [`router_with_surfaces`]; like there, health and metrics need no identity. Every other path
/// is 404.
pub fn health_router<P: Ports>(app: Arc<App<P>>) -> Router {
    edge_layers(
        health_routes(ApiState {
            app,
            rpc: Arc::default(),
            authorize: Arc::new(AuthorizeLimiter::new(AuthorizeLimits::default())),
            links: Arc::new(AuthorizeLimiter::new(AuthorizeLimits::default())),
            search: Arc::new(AuthorizeLimiter::new(AuthorizeLimits::default())),
            test_push: Arc::new(AuthorizeLimiter::new(devices::TEST_PUSH_LIMITS)),
            // no resource route is served here
            signing_clients: Arc::from([]),
            route_prefix: Arc::from(""),
        }),
        "",
    )
}

/// Builds the router of the **agents' listener** (`server.agentListener`, ADR 0122): the
/// [machine routes](SurfaceRoutes::machine) of `surfaces` and nothing else, at the root (a base path
/// is for the routes an edge shares a host for, and no edge routes this listener), with the body
/// limit, tracing and request ids of every served router. A surface's other routes are not served
/// here, and the binary passes the thread tools alone.
///
/// There is **no identity layer**: nothing on this router reads a person's credential, the identity
/// header or the edge's stamp, so a caller that reaches it can write a stamp and gains nothing by it.
/// Each surface's own guard (the thread token of the thread tools) is the only check. Every other
/// path is the plain 404 problem, and there are no probes: they stay on the API listener.
///
/// # Panics
///
/// Like axum's `Router::merge`, when two surfaces route the same method and path.
pub fn agent_router(surfaces: Vec<SurfaceRoutes>) -> Router {
    let machine = surfaces
        .into_iter()
        .fold(Router::new(), |router, surface| {
            router.merge(surface.machine)
        })
        .fallback(routes::not_found)
        .method_not_allowed_fallback(routes::method_not_allowed);
    edge_layers(machine, "")
}

/// Builds the router for the resource API and health, with no interaction surface mounted.
pub fn router<P: Ports>(app: Arc<App<P>>, cfg: ApiConfig) -> Router {
    router_with_surfaces(app, cfg, Vec::new())
}

/// Builds the router for the resource API and health, plus the routes of `surfaces`.
///
/// # Panics
///
/// Like axum's `Router::merge`, when two surfaces (or a surface and the resource API) route
/// the same method and path.
pub fn router_with_surfaces<P: Ports>(
    app: Arc<App<P>>,
    cfg: ApiConfig,
    surfaces: Vec<SurfaceRoutes>,
) -> Router {
    let state = ApiState {
        app,
        rpc: Arc::default(),
        authorize: Arc::new(AuthorizeLimiter::new(cfg.authorize_limits)),
        links: Arc::new(AuthorizeLimiter::new(cfg.authorize_limits)),
        search: Arc::new(AuthorizeLimiter::new(cfg.search_limits)),
        test_push: Arc::new(AuthorizeLimiter::new(devices::TEST_PUSH_LIMITS)),
        signing_clients: Arc::from(cfg.signing_clients.clone()),
        route_prefix: Arc::from(cfg.route_prefix()),
    };
    let prefix = cfg.route_prefix().to_owned();
    let state_for_me = state.clone();
    let state_for_public = state.clone();
    let identity_app = Arc::clone(&state.app);
    let health = health_routes(state.clone());
    let resource = Router::new()
        .route("/api/agents", get(routes::list_agents::<P>))
        .route("/api/registry", get(routes::registry_status::<P>))
        .route("/api/config", get(routes::public_config::<P>))
        .route("/api/tool-servers", get(routes::list_tool_servers::<P>))
        .route(
            "/api/agents/{agent_id}/main-thread",
            post(routes::open_main_thread::<P>),
        )
        .route("/api/account/go-on", post(account_stops::go_on::<P>))
        .route(
            "/api/account/sharing",
            get(account_sharing::get::<P>).put(account_sharing::set::<P>),
        )
        .route("/api/threads", get(routes::list_threads::<P>))
        .route("/api/hook-threads", get(routes::list_hook_threads::<P>))
        .route("/api/thread-changes", get(routes::list_thread_changes::<P>))
        .route(
            "/api/thread-changes/removed",
            post(routes::check_removed_threads::<P>),
        )
        .route("/api/search/threads", post(search::search_threads::<P>))
        .route(
            "/api/threads/{thread_id}",
            get(routes::get_thread::<P>)
                .patch(routes::patch_thread::<P>)
                .delete(routes::delete_thread::<P>),
        )
        .route(
            "/api/threads/{thread_id}/rail",
            patch(routes::arrange_thread::<P>),
        )
        .route(
            "/api/threads/{thread_id}/tools",
            put(routes::put_thread_tools::<P>),
        )
        .route(
            "/api/threads/{thread_id}/memory",
            put(memory::put_thread::<P>),
        )
        .route(
            "/api/threads/{thread_id}/cancel",
            post(routes::cancel_thread::<P>),
        )
        .route(
            "/api/threads/{thread_id}/sessions",
            post(routes::start_child_session::<P>),
        )
        .route(
            "/api/threads/{thread_id}/session/close",
            post(routes::close_child_session::<P>),
        )
        .route(
            "/api/threads/{thread_id}/handoffs/{proposal}",
            post(handoffs::decide::<P>),
        )
        .route(
            "/api/threads/{thread_id}/comments",
            post(comments::create::<P>).get(comments::list::<P>),
        )
        .route(
            "/api/threads/{thread_id}/comments/{comment_id}/resolve",
            post(comments::resolve::<P>),
        )
        .route(
            "/api/threads/{thread_id}/comments/{comment_id}",
            delete(comments::delete::<P>),
        )
        .route(
            "/api/threads/{thread_id}/pins/{target}",
            post(comments::pin::<P>),
        )
        .route("/api/threads/{thread_id}/pins", get(comments::pins::<P>))
        .route(
            "/api/threads/{thread_id}/ratings/{message_id}",
            put(answer_ratings::rate::<P>),
        )
        .route(
            "/api/threads/{thread_id}/ratings",
            get(answer_ratings::list::<P>),
        )
        .route(
            "/api/threads/{thread_id}/members",
            post(team_members::add::<P>),
        )
        .route(
            "/api/threads/{thread_id}/members/{name}",
            delete(team_members::remove::<P>),
        )
        .route(
            "/api/threads/{thread_id}/approvals/{call_id}",
            post(approvals::answer::<P>),
        )
        .route(
            "/api/threads/{thread_id}/approvals",
            get(approvals::pending::<P>),
        )
        .route(
            "/api/threads/{thread_id}/checkpoints/{checkpoint}",
            post(checkpoints::decide::<P>),
        )
        .route(
            "/api/threads/{thread_id}/fork",
            post(routes::fork_thread::<P>),
        )
        .route(
            "/api/threads/{thread_id}/branches",
            get(routes::list_branches::<P>),
        )
        // Sharing by a revocable link (ADR 0040): the owner's routes, then what a signed-in reader
        // of a shared thread asks.
        .route(
            "/api/threads/{thread_id}/share",
            put(routes::put_share::<P>).delete(routes::delete_share::<P>),
        )
        .route(
            "/api/threads/{thread_id}/share/rotate",
            post(routes::rotate_share::<P>),
        )
        .with_state(state.clone())
        .merge(
            // A person's prompt library (ADR 0070): always on, and every answer, the problems
            // included, is never kept by a cache (`prompts::no_store_for_prompts`, below). The body of
            // none of them is ever logged.
            Router::new()
                .route(
                    "/api/prompts",
                    get(prompts::list::<P>).post(prompts::create::<P>),
                )
                .route(
                    "/api/prompts/{id}",
                    get(prompts::get::<P>)
                        .patch(prompts::edit::<P>)
                        .delete(prompts::delete::<P>),
                )
                .route("/api/prompts/{id}/render", post(prompts::render::<P>))
                .with_state(state.clone()),
        )
        .merge(
            // A person's schedules (issue #414): always on, never kept by a cache, and the body of
            // none of them is ever logged.
            Router::new()
                .route(
                    "/api/schedules",
                    get(schedules::list::<P>).post(schedules::create::<P>),
                )
                .route(
                    "/api/schedules/{id}",
                    get(schedules::get::<P>).delete(schedules::delete::<P>),
                )
                .with_state(state.clone()),
        )
        .merge(
            // A person's tasks (ADR 0151): 404 `tasks_off` for every route unless `keyPledges.tasks` is on.
            tasks::routes(state.clone()),
        )
        .merge(
            // A person's own cloud agents (ADR 0131): 404 `cloud_agents_off` for every route while the
            // deployment has no `cloudAgents` section, never kept by a cache, and no form is ever logged.
            Router::new()
                .route(
                    "/api/cloud-agents",
                    get(cloud_agents::list::<P>).post(cloud_agents::create::<P>),
                )
                .route("/api/cloud-agents/offer", get(cloud_agents::offer::<P>))
                .route(
                    // A person's own skills (ADR 0140): 404 `skill_library_off` unless the deployment keeps them.
                    "/api/my-skills",
                    get(my_skills::list::<P>).post(my_skills::create::<P>),
                )
                .route(
                    "/api/my-skills/{id}",
                    get(my_skills::get::<P>)
                        .put(my_skills::update::<P>)
                        .delete(my_skills::delete::<P>),
                )
                .route(
                    "/api/skill-marketplace",
                    get(cloud_agents::marketplace_list::<P>),
                )
                .route(
                    "/api/skill-marketplace/{id}",
                    get(cloud_agents::marketplace_item::<P>),
                )
                .route(
                    "/api/cloud-agents/{id}",
                    put(cloud_agents::update::<P>).delete(cloud_agents::delete::<P>),
                )
                .route("/api/cloud-agents/{id}/wake", post(cloud_agents::wake::<P>))
                .route(
                    "/api/cloud-agents/{id}/access",
                    get(cloud_agent_sharing::access::<P>),
                )
                .route(
                    "/api/cloud-agents/{id}/sharing",
                    get(cloud_agent_sharing::open_to::<P>).put(cloud_agent_sharing::share::<P>),
                )
                .route(
                    "/api/cloud-agents/{id}/invitations",
                    get(cloud_agent_sharing::invitations::<P>)
                        .post(cloud_agent_sharing::invite::<P>),
                )
                .route(
                    "/api/cloud-agents/{id}/invitations/{invitation_id}",
                    delete(cloud_agent_sharing::revoke::<P>),
                )
                .route(
                    "/api/shared-cloud-agents",
                    get(cloud_agent_sharing::shared::<P>).post(cloud_agent_sharing::accept::<P>),
                )
                .with_state(state.clone()),
        )
        // Shared projects (ADR 0139): 404 `projects_off` for every route while the deployment has none.
        .merge(projects::routes(state.clone()))
        .merge(
            // A person's own model key: 404 `model_keys_off` for every route while the deployment has no
            // `cloudAgents.ownKeys` section, never kept by a cache, and no key is ever logged or answered.
            Router::new()
                .route("/api/me/model-keys", get(model_keys::list::<P>))
                .route(
                    "/api/me/model-keys/{provider}",
                    put(model_keys::set::<P>).delete(model_keys::delete::<P>),
                )
                .route(
                    "/api/me/model-keys/{provider}/cap",
                    put(model_keys::set_cap::<P>),
                )
                .with_state(state.clone()),
        )
        // What a person signed for their API keys (ADR 0141): 404 `key_pledges_off` while the deployment has no
        // `keyPledges` section.
        .merge(key_pledges::routes(state.clone()))
        .merge(
            // A person's team presets (ADR 0074): always on, never kept by a cache, and the body of
            // none of them is ever logged.
            Router::new()
                .route("/api/teams", get(teams::list::<P>).post(teams::create::<P>))
                .route(
                    "/api/teams/{id}",
                    get(teams::get::<P>)
                        .put(teams::replace::<P>)
                        .delete(teams::delete::<P>),
                )
                .with_state(state.clone()),
        )
        .merge(
            // People's own MCP servers (ADR 0046): 404 for every route while the feature is off,
            // and the body of none of them is ever logged.
            Router::new()
                .route(
                    "/api/user-tool-servers",
                    get(user_tools::list::<P>).post(user_tools::create::<P>),
                )
                .route(
                    "/api/user-tool-servers/{id}",
                    patch(user_tools::edit::<P>).delete(user_tools::delete::<P>),
                )
                .route(
                    "/api/user-tool-servers/{id}/authorize",
                    post(user_tools::authorize::<P>),
                )
                .with_state(state.clone())
                .layer(from_fn_with_state(
                    state.clone(),
                    user_tools::require_enabled::<P>,
                )),
        )
        .merge(
            // A person's own links to external accounts (ADR 0064): the routes answer for the caller only,
            // are never kept by a cache, and the body of none of them is ever logged. With no `links`
            // section they say so (`available: false`, 404).
            Router::new()
                .route("/api/me/links", get(links::list::<P>))
                .route(
                    "/api/me/links/github",
                    post(links::start::<P>).delete(links::delete::<P>),
                )
                .route("/api/me/links/github/complete", post(links::complete::<P>))
                .route(
                    "/api/cloud-agents/{id}/github",
                    get(links::agent_get::<P>)
                        .post(links::agent_start::<P>)
                        .delete(links::agent_delete::<P>),
                )
                .route(
                    "/api/cloud-agents/{id}/github/complete",
                    post(links::agent_complete::<P>),
                )
                .with_state(state.clone()),
        )
        .merge(
            // A person's own push devices (ADR 0077): the routes answer for the caller only, are never kept by a
            // cache, and the body of a registration (an endpoint and two keys) is never logged. With no `push`
            // section they are a 404 `notifications_disabled`.
            Router::new()
                .route(
                    "/api/me/devices",
                    get(devices::list::<P>).post(devices::register::<P>),
                )
                .route("/api/me/devices/{deviceId}", delete(devices::delete::<P>))
                .route("/api/me/devices/{deviceId}/test", post(devices::test::<P>))
                .route(
                    "/api/me/notification-settings",
                    get(devices::get_settings::<P>).put(devices::put_settings::<P>),
                )
                .route(
                    "/api/me/notifications/{notificationId}",
                    get(devices::get_notification::<P>),
                )
                .route(
                    "/api/threads/{threadId}/notifications",
                    get(devices::get_thread::<P>).put(devices::put_thread::<P>),
                )
                .with_state(state.clone()),
        )
        .merge(
            // A person's own API keys (ADR 0083): the routes answer for the caller only and are never kept by a
            // cache. The one answer that holds a key is the 201 of the creation, and no body or answer is logged.
            // With no store they are a 404 `api_keys_disabled`.
            Router::new()
                .route(
                    "/api/me/api-keys",
                    get(api_keys::list::<P>).post(api_keys::create::<P>),
                )
                .route("/api/me/api-keys/{keyId}", delete(api_keys::revoke::<P>))
                .with_state(state.clone()),
        )
        .merge(
            // The sign-up gate (issue #295): an operator's invitations and a person's redemption. Never kept by a
            // cache; the one answer that holds a token is the 201 of the issue, and no body or answer is logged.
            // With no `signup` section they are a 404 `signup_disabled`.
            Router::new()
                .route(
                    "/api/admin/invitations",
                    get(signup::list::<P>).post(signup::create::<P>),
                )
                .route(
                    "/api/admin/invitations/{invitationId}",
                    delete(signup::revoke::<P>),
                )
                .route("/api/me/invitation", post(signup::redeem::<P>))
                .with_state(state.clone()),
        )
        .merge(
            // Reports on an answer: the caller's own, kept 90 days, with the question and the answer text. Never
            // kept by a cache, and no body is logged.
            Router::new()
                .route("/api/answer-reports", post(answer_reports::report::<P>))
                .with_state(state.clone()),
        )
        .merge(
            // The kill switch (issue #295): an operator stops one person from starting new work. Never kept by a
            // cache; the person's key is in a body, never a path. With no `killSwitch` section they are a 404
            // `kill_switch_disabled`.
            Router::new()
                .route(
                    "/api/admin/blocks",
                    get(blocks::list::<P>).post(blocks::block::<P>),
                )
                .route("/api/admin/blocks/lift", post(blocks::lift::<P>))
                .with_state(state.clone()),
        )
        .merge(
            // The runs a safety check stopped (issue #295): for the operators. Never kept by a cache.
            Router::new()
                .route("/api/admin/safety-stops", get(safety_stops::list::<P>))
                .with_state(state.clone()),
        )
        .merge(
            // The limit profiles (issue #282): an operator gives a person a named profile of the `limits` section.
            // Never kept by a cache; the person's key is in a body, never a path. With no `limits` section they
            // are a 404 `limits_disabled`.
            Router::new()
                .route("/api/admin/limit-profiles", get(profiles::list::<P>))
                .route(
                    "/api/admin/limit-profiles/assign",
                    post(profiles::assign::<P>),
                )
                .route(
                    "/api/admin/limit-profiles/unassign",
                    post(profiles::unassign::<P>),
                )
                .with_state(state.clone()),
        )
        .merge(
            // A person's memory (ADR 0091, slice M1): the caller's own notes and grants, never kept by a
            // cache, and no note's words in any log line. With no `memory` section they are a 404
            // `memory_disabled`.
            Router::new()
                .route(
                    "/api/me/memories",
                    get(memory::list::<P>).post(memory::create::<P>),
                )
                .route(
                    "/api/me/memories/{memoryId}",
                    patch(memory::edit::<P>).delete(memory::delete::<P>),
                )
                .route(
                    "/api/me/memory-settings",
                    get(memory::settings::<P>).put(memory::put_settings::<P>),
                )
                .route(
                    "/api/me/learning",
                    get(memory::learning::<P>).put(memory::put_learning::<P>),
                )
                .with_state(state.clone()),
        )
        // What agents learned with the person and in their projects, off with the same section.
        .merge(lessons::routes(state.clone()))
        .merge(
            // Erasing the caller's own account (ADR 0098): answers for the caller only, is never kept by a
            // cache, and writes neither the key in its path nor `confirm` in any log. With no
            // `account.erase` section it is a 404.
            Router::new()
                .route("/api/accounts/{account}", delete(account::delete::<P>))
                .with_state(state.clone()),
        )
        .merge(
            // What a signed-in reader asks of a shared thread: never cached, never indexed, the
            // refusals included.
            Router::new()
                .route("/api/shared/{token}", get(shared::get_shared::<P>))
                .with_state(state.clone())
                .layer(axum::middleware::map_response(shared::harden_response)),
        );
    let timeout = TimeoutLayer::with_status_code(
        axum::http::StatusCode::SERVICE_UNAVAILABLE,
        cfg.request_timeout,
    );
    // The handlers behind the procedures that carry a file (ADR 0129): the export, the files of a
    // thread and of a thread shared with a signed-in reader, the upload of a person's file and its
    // deletion. Served as procedures only, like every other handler here (they are merged into
    // `internal`, below). Same layers as ever: the request timeout, then the guard of a person whose
    // roles grant nothing.
    let files = Router::new()
        .route(
            "/api/threads/{thread_id}/export",
            get(routes::export_thread::<P>),
        )
        .route(
            "/api/threads/{thread_id}/artifacts",
            get(artifacts::list_artifacts::<P>),
        )
        .route(
            "/api/threads/{thread_id}/artifacts/{sha256}",
            get(artifacts::get_artifact::<P>),
        )
        .route("/api/thread-imports", post(imports::import_thread::<P>))
        .route(
            "/api/threads/{thread_id}/attachments",
            post(attachments::upload_attachment::<P>),
        )
        // A person's own files, by id and by account (ADR 0128, amended).
        .route(
            "/api/files/{thread_id}",
            post(files::upload_file::<P>).delete(files::delete_thread_files::<P>),
        )
        .route("/api/files/{thread_id}/join", post(files::join_file::<P>))
        .route(
            "/api/files/{thread_id}/{sha256}",
            get(files::read_file::<P>).delete(files::delete_file::<P>),
        )
        // All files the person uploaded, whatever the chat.
        .route("/api/me/files", get(my_files::list::<P>))
        .route("/api/me/files/{sha256}", delete(my_files::remove::<P>))
        .route(
            "/api/me/files/{sha256}/replace",
            post(my_files::replace::<P>),
        )
        .with_state(state.clone())
        .merge(
            Router::new()
                .route(
                    "/api/shared/{token}/artifacts/{sha256}",
                    get(shared::get_shared_artifact::<P>),
                )
                .with_state(state.clone())
                .layer(axum::middleware::map_response(shared::harden_response)),
        )
        .layer(timeout)
        .layer(from_fn_with_state(
            Arc::clone(&identity_app),
            auth::require_access::<P>,
        ));
    let mut plain = resource;
    let mut streaming = Router::new();
    let mut machine = Router::new();
    let mut surface_public = Router::new();
    for surface in surfaces {
        plain = plain.merge(surface.plain);
        streaming = streaming.merge(surface.streaming);
        machine = machine.merge(surface.machine);
        surface_public = surface_public.merge(surface.public);
    }
    let plain = plain.layer(timeout);
    // A person whose roles grant nothing is refused by every route but `/api/me` (ADR 0033), which
    // tells them so. The guard wraps what the resource API and the surfaces route, not `/api/me`.
    let guarded = plain.merge(streaming).layer(from_fn_with_state(
        Arc::clone(&identity_app),
        auth::require_access::<P>,
    ));
    // `/api/me/usage` (ADR 0065) is the caller's own data and asks for an identity only, as `/api/me`
    // does: it has no owner parameter.
    let me = Router::new()
        .route("/api/me", get(routes::me::<P>))
        .route("/api/me/usage", get(usage::my_usage::<P>))
        .route(
            "/api/me/usage/breakdown",
            get(usage::my_usage_breakdown::<P>),
        )
        .with_state(state_for_me)
        .layer(timeout);
    // The public routes of a shared thread (ADR 0040): outside the identity layer, so no identity can
    // ride along, behind the rate limit and the headers. Always mounted, so that a link that does not
    // work (a deployment whose cap is `disabled` or `internal` included) is the one 404 and not a 401.
    let limiter = cfg
        .public_limits
        .map(|limits| PublicLimiter::with_store(limits, cfg.public_limit_store.clone()));
    let oauth_limiter = limiter.clone();
    let catalog_limiter = limiter.clone();
    let browser_auth = cfg.browser_auth.map(Arc::new);
    // What a procedure of the public schema forwards to (ADR 0125): the handlers behind the limiter,
    // which keys a link by the token in the path of the request it is given, and which puts the
    // permit of a stream in that request. The forwarded request has the handler's own path, so it
    // is the one the limiter counts; the call itself is not charged a second time.
    let public_guard = from_fn_with_state(limiter, shared::guard);
    let public_internal = Router::new()
        .route(
            "/api/public/shared/{token}",
            get(shared::get_public_shared::<P>),
        )
        // The file of a public thread (ADR 0129).
        .route(
            "/api/public/shared/{token}/artifacts/{sha256}",
            get(shared::get_public_shared_artifact::<P>),
        )
        .with_state(state_for_public.clone())
        .merge(
            Router::new()
                .route(public_auth::PATH, get(public_auth::get))
                .with_state(browser_auth),
        )
        .layer(timeout)
        .merge(surface_public)
        .layer(public_guard.clone());
    // `/public/rpc/...`: outside the identity layer, so no identity can ride along. Every answer says
    // it is never kept or indexed, the CrateStack ones included.
    let public = Router::new().nest(
        "/public",
        orch_rpc::public_router(public_internal)
            .layer(axum::middleware::map_response(shared::harden_response)),
    );
    // The two public routes of an OAuth authorization (ADR 0046, slice 4c): the callback the person's
    // browser comes back to, which carries no session and finds the person by its `state` alone, and
    // the Client ID Metadata Document the authorization server fetches. Outside the identity layer, the
    // callback a 404 while the feature is off, each behind the rate limit of the public routes under a
    // key of its own. See `oauth.rs`.
    let mut oauth_public = Router::new()
        .route(
            oauth::CALLBACK_PATH,
            get(oauth::callback::<P>).head(oauth::head_is_not_get),
        )
        .with_state(state.clone())
        .layer(from_fn_with_state(
            state.clone(),
            user_tools::require_enabled::<P>,
        ))
        .layer(timeout)
        // outside the timeout, so that its bare 503 is the page of the other answers
        .layer(axum::middleware::map_response(oauth::page_for_a_timeout))
        .layer(from_fn_with_state(
            oauth_limiter.clone(),
            oauth::callback_guard,
        ));
    if let Some(document) = cfg.client_metadata.map(Arc::new) {
        oauth_public = oauth_public.merge(
            Router::new()
                .route(document.path(), get(oauth::client_metadata))
                .with_state(Arc::clone(&document))
                .layer(timeout)
                .layer(from_fn_with_state(oauth_limiter, oauth::document_guard)),
        );
    }
    // The API catalogue (ADR 0117): public, beside the identity layer and never under it, behind the
    // rate limit of the public routes under a key of its own. See `catalog.rs`.
    let catalog_public = cfg
        .catalog
        .map(|catalog| catalog::router(catalog, catalog_limiter));
    // The handlers a procedure forwards to: in front of the identity layer, so that the principal a
    // call carries is the one these handlers read (ADR 0125). Never served on their own.
    let internal = guarded.merge(me).merge(files);
    // The identity layer wraps every non-health path, unknown ones included: the procedures at
    // `/rpc/...` (CrateStack negotiates CBOR, JSON and compact keys itself): the only API.
    let calls = orch_rpc::chat_router(internal);
    let calls = if cfg.compress_chat_lists {
        orch_rpc::compress_chat_lists(calls)
    } else {
        calls
    };
    let api = calls
        .fallback(routes::not_found)
        .method_not_allowed_fallback(routes::method_not_allowed)
        .layer(from_fn_with_state(
            identity_app,
            auth::require_identity::<P>,
        ));
    // A deployment that sets a minimum refuses an older application before anything else of the
    // resource API runs (identity included); the health, public, OAuth and machine routes are not
    // the application's and are not asked.
    let api = match cfg.min_client_version {
        Some(min) => api.layer(from_fn_with_state(min, client_version::require_minimum)),
        None => api,
    };
    // Machine routes are merged beside the identity-guarded routes, not under them: their surface
    // guards them. A path they do not own falls through to the guarded router's 401/404.
    let mut business = Router::new()
        .merge(machine)
        .merge(public)
        .merge(oauth_public);
    if let Some(catalog) = catalog_public {
        business = business.merge(catalog);
    }
    // Nothing a procedure answers is kept by a cache, whatever answers: the identity layer's 401, the
    // minimum version's 426, a 404 or a 405 included (ADR 0070, ADR 0125). Outside every other layer
    // of the routes, and inside the base path, so it reads the route's own path.
    let business = business
        .merge(api)
        .layer(axum::middleware::from_fn(no_store_for_rpc))
        // Outermost of the routes: the time of a procedure is the whole of what the person waits for (ADR 0127).
        .layer(from_fn_with_state(
            Arc::clone(&state.rpc),
            rpc_metrics::time_rpc,
        ));
    // `server.basePath`: every route but the probes and the metrics is under it, and nothing is at
    // the old paths (a hard cutover): a path outside both is the plain 404 problem, before identity.
    // At the root the routes are merged beside the probes, exactly as they always were.
    let served = if prefix.is_empty() {
        health.merge(business)
    } else {
        health
            .nest(&prefix, business)
            .fallback(routes::not_found)
            .method_not_allowed_fallback(routes::method_not_allowed)
    };
    let router = edge_layers(served, &prefix);
    // Outermost: a preflight is answered before identity (it carries no credentials), and every
    // answer, a refusal included, says which origin may read it.
    let router = match cors::layer(&cfg.cors_allowed_origins) {
        Some(layer) => router.layer(layer),
        None => router,
    };
    // The guard of a listener that authenticates nobody (ADR 0099 decision 6) is the outermost
    // layer of all: a request whose `Host` is another server's is refused before CORS, before
    // identity and before a route reads anything. `None` in every mode that authenticates.
    match cfg.host_authorities {
        Some(authorities) => router.layer(from_fn_with_state(
            Arc::from(authorities),
            host::require_allowed_host,
        )),
        None => router,
    }
}
