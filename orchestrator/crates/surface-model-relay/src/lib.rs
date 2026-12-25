//! The model relay (`model-relay/v1`, ADR 0063, [`docs/api/model-relay-v1.md`](../../../docs/api/model-relay-v1.md)):
//! one OpenAI-compatible chat endpoint per thread, for an agent that takes its model from the
//! orchestrator.
//!
//! * [`ROUTES`]: `POST …/v1/chat/completions` and `GET …/v1/models` under `/model-relay/{threadId}`,
//!   [machine routes](orch_api::SurfaceRoutes::machine) opened by the token the A2A adapter put in the
//!   message. Every other path of a thread is `404 unsupported_endpoint`.
//! * What a call may do is [`App::relay_seat`](orch_app::App::relay_seat)'s, read on every call. This
//!   crate reads the token, the model and the size, sends the call on through a
//!   [`ModelForwarder`], passes the answer back as it comes, and records what it cost.
//! * The relay never tells the agent the name, the address or the credential of what serves a model,
//!   and the endpoint never gets the agent's token or a header of its request. The answer is the
//!   endpoint's own, and its `model` may say the name.
//! * No prompt, answer, tool argument or token is in a log line, an error or an event.
//!
//! # Processes and memory
//!
//! Nothing here outlives a request but the number of calls each thread has open **on this replica**
//! (`max_concurrent_per_thread`) and how many bytes of calls it holds: bounds of the process and not of
//! the person. Budgets are read from the store.

mod call;
mod error;
mod guard;
mod meter;
mod passing;
mod record;
mod relay;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::middleware::from_fn_with_state;
use axum::routing::{any, get, post};
use orch_api::{SurfaceRoutes, is_host_authority};
use orch_app::App;
use orch_cell::Cell;
use orch_core::{ModelId, RelayModel, RelayOffer, RelayOfferError};
use orch_ports::{ModelForwarder, Ports};
use orch_thread_token::ThreadToolsKeys;

/// The path every route of a thread begins with.
pub(crate) const PREFIX: &str = "/model-relay/";

/// The two routes, with the thread in the middle.
pub const ROUTES: [&str; 2] = [
    "/model-relay/{threadId}/v1/chat/completions",
    "/model-relay/{threadId}/v1/models",
];

/// Where a model of the relay is served: names of the configuration the agent never sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upstream {
    /// The endpoint (`models.endpoints.<name>`).
    pub endpoint: String,
    /// The model's name there.
    pub model: String,
}

/// How long the parts of a call may take. The time to connect is the forwarder's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// Until the first byte of the answer, and the whole of one that is not a stream.
    pub first_byte: Duration,
    /// Between two chunks of a stream.
    pub idle: Duration,
    /// The whole call.
    pub call: Duration,
    /// How often, while an answer passes, the job is asked whether it still runs.
    pub check: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Timeouts {
            first_byte: Duration::from_secs(120),
            idle: Duration::from_secs(60),
            call: Duration::from_secs(900),
            check: Duration::from_secs(10),
        }
    }
}

/// The largest call by default: 8 MiB.
pub const DEFAULT_MAX_REQUEST_BYTES: usize = 8 << 20;
/// How many calls one thread may have open at once on one replica, by default.
pub const DEFAULT_MAX_CONCURRENT_PER_THREAD: usize = 8;

/// Why a [`ModelRelayConfig`] cannot be built.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// The models are not an offer.
    #[error(transparent)]
    Offer(#[from] RelayOfferError),
    /// No host is allowed: every request would be refused.
    #[error("no allowed host is configured")]
    NoAllowedHosts,
    /// An entry that is not a host name or address, with or without a port.
    #[error("the allowed host {0:?} is not a host name or address, with or without a port")]
    BadHost(String),
}

/// What the surface needs to run.
#[derive(Debug, Clone)]
pub struct ModelRelayConfig {
    keys: ThreadToolsKeys,
    pub(crate) offer: RelayOffer,
    pub(crate) upstreams: BTreeMap<ModelId, Upstream>,
    allowed_hosts: Vec<String>,
    pub(crate) timeouts: Timeouts,
    pub(crate) max_request_bytes: usize,
    pub(crate) max_concurrent_per_thread: usize,
}

impl ModelRelayConfig {
    /// A relay of `models`, each with where it is served, that verifies tokens with `keys` and
    /// accepts the `Host` values `allowed_hosts`. `default` is the model of a call that names none
    /// (the first when `None`).
    ///
    /// # Errors
    /// [`ConfigError`] for a list that is no offer, an empty list of hosts, or an entry that is none.
    pub fn new(
        keys: ThreadToolsKeys,
        models: Vec<(RelayModel, Upstream)>,
        default: Option<ModelId>,
        allowed_hosts: impl IntoIterator<Item = impl Into<String>>,
    ) -> Result<Self, ConfigError> {
        let allowed_hosts: Vec<String> = allowed_hosts
            .into_iter()
            .map(|h| h.into().trim().to_owned())
            .collect();
        if allowed_hosts.is_empty() {
            return Err(ConfigError::NoAllowedHosts);
        }
        if let Some(bad) = allowed_hosts.iter().find(|h| !is_host_authority(h)) {
            return Err(ConfigError::BadHost(bad.clone()));
        }
        let upstreams = models
            .iter()
            .map(|(model, upstream)| (model.id.clone(), upstream.clone()))
            .collect();
        let offer = RelayOffer::new(models.into_iter().map(|(m, _)| m).collect(), default)?;
        Ok(ModelRelayConfig {
            keys,
            offer,
            upstreams,
            allowed_hosts,
            timeouts: Timeouts::default(),
            max_request_bytes: DEFAULT_MAX_REQUEST_BYTES,
            max_concurrent_per_thread: DEFAULT_MAX_CONCURRENT_PER_THREAD,
        })
    }

    /// Sets the times a call may take.
    #[must_use]
    pub fn with_timeouts(mut self, timeouts: Timeouts) -> Self {
        self.timeouts = timeouts;
        self
    }

    /// Sets the largest call, in bytes, and how many calls a thread may have open at once.
    #[must_use]
    pub fn with_limits(mut self, max_request_bytes: usize, max_concurrent: usize) -> Self {
        self.max_request_bytes = max_request_bytes;
        self.max_concurrent_per_thread = max_concurrent;
        self
    }

    /// The models and the default: what the application offers and the adapter tells.
    pub fn offer(&self) -> &RelayOffer {
        &self.offer
    }
}

/// The routes of the surface over `app`, which sends its calls through `forwarder`.
pub fn routes<P: Ports, F: ModelForwarder>(
    app: Arc<App<P>>,
    config: ModelRelayConfig,
    forwarder: F,
) -> SurfaceRoutes {
    let guard = guard::GuardState {
        app: Arc::clone(&app),
        keys: config.keys.clone(),
        allowed_hosts: config.allowed_hosts.clone().into(),
    };
    let relay = Arc::new(relay::Relay {
        app,
        forwarder,
        config,
        open: Arc::new(Cell::default()),
        held: Arc::new(tokio::sync::Semaphore::new(
            relay::MAX_HELD_BYTES / relay::HELD_UNIT,
        )),
    });
    let router = Router::new()
        .route(
            ROUTES[0],
            post(relay::complete::<P, F>).fallback(relay::unsupported),
        )
        .route(ROUTES[1], get(relay::list).fallback(relay::unsupported))
        .route("/model-relay/{threadId}/{*rest}", any(relay::unsupported))
        .with_state(relay);
    SurfaceRoutes::new().machine(
        router,
        from_fn_with_state(guard, guard::require_relay_token::<P>),
    )
}
