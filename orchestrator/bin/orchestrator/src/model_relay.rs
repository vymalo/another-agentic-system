//! The model relay (`model-relay/v1`, ADR 0063) in the composition root: what `modelRelay` of the configuration
//! means to the application, to the A2A adapter and to the surface. **Off unless the section is written**: no route,
//! no token and nothing in a message.
//!
//! Its tokens are signed with the key of `threadTools`, live as long as a thread-tools token and are accepted under
//! the same hosts; its calls go out through [`OpenAiForwarder`](orch_model_openai::OpenAiForwarder), signed with the
//! orchestrator's own leaf (ADR 0126).

use std::sync::Arc;

use orch_api::SurfaceRoutes;
use orch_app::{App, ModelRelaySettings};
use orch_leaf::Signing;

use crate::config::{Config, ConfigError};

/// Every path of the relay, for a listener that serves it beside something else.
pub const PATHS: &str = "/model-relay/{*rest}";

#[cfg(feature = "surface-model-relay")]
fn invalid(e: &dyn std::fmt::Display) -> ConfigError {
    ConfigError::Invalid {
        var: "modelRelay",
        reason: e.to_string(),
    }
}

/// The surface's configuration, when the file has the section.
#[cfg(feature = "surface-model-relay")]
fn surface(
    cfg: &Config,
) -> Result<Option<orch_surface_model_relay::ModelRelayConfig>, ConfigError> {
    use std::time::Duration;

    use orch_core::{ModelId, RelayModel};
    use orch_surface_model_relay::{ModelRelayConfig, Timeouts, Upstream};

    let Some(relay) = &cfg.model_relay else {
        return Ok(None);
    };
    // The file's rules have refused the section without `threadTools`, and every id and endpoint that is none.
    let tools = cfg
        .thread_tools
        .as_ref()
        .ok_or_else(|| invalid(&"needs threadTools"))?;
    let id = |raw: &str| ModelId::try_from(raw.to_owned()).map_err(|e| invalid(&e));
    let models = relay
        .models
        .iter()
        .map(|m| {
            let model = RelayModel {
                id: id(&m.id)?,
                label: m.label.clone().unwrap_or_else(|| m.id.clone()),
                context_window: m.context_window,
            };
            let upstream = Upstream {
                endpoint: m.endpoint.clone(),
                model: m.upstream.clone(),
            };
            Ok((model, upstream))
        })
        .collect::<Result<Vec<_>, ConfigError>>()?;
    let default = relay.default.as_deref().map(id).transpose()?;
    let config = ModelRelayConfig::new(
        tools.issuer.keys().clone(),
        models,
        default,
        tools.allowed_hosts.iter().cloned(),
    )
    .map_err(|e| invalid(&e))?
    .with_timeouts(Timeouts {
        first_byte: Duration::from_secs(relay.first_byte_timeout_secs),
        idle: Duration::from_secs(relay.idle_secs),
        call: Duration::from_secs(relay.max_call_secs),
        ..Timeouts::default()
    })
    .with_limits(relay.max_request_bytes, relay.max_concurrent_per_thread);
    Ok(Some(config))
}

/// What the application is told: the offer, the agents and the budget.
#[cfg(feature = "surface-model-relay")]
pub fn settings(cfg: &Config) -> Result<Option<ModelRelaySettings>, ConfigError> {
    let (Some(relay), Some(surface)) = (&cfg.model_relay, surface(cfg)?) else {
        return Ok(None);
    };
    Ok(Some(ModelRelaySettings {
        offer: surface.offer().clone(),
        agents: orch_app::AgentScope::from_patterns(&relay.agents),
        thread_tokens: relay.thread_token_budget,
    }))
}

/// A section this build cannot serve is refused, never quietly ignored.
#[cfg(not(feature = "surface-model-relay"))]
pub fn settings(cfg: &Config) -> Result<Option<ModelRelaySettings>, ConfigError> {
    match cfg.model_relay {
        None => Ok(None),
        Some(_) => Err(ConfigError::Document(vec![
            "modelRelay: the relay is not in this build (enable the Cargo feature \"surface-model-relay\")"
                .to_owned(),
        ])),
    }
}

/// The issuer of its tokens: the keys, the address and the lifetime of the thread tools', for another audience.
#[cfg(feature = "surface-model-relay")]
pub fn issuer(cfg: &Config) -> Option<Arc<orch_thread_token::ModelRelayIssuer>> {
    cfg.model_relay.as_ref()?;
    let tools = cfg.thread_tools.as_ref()?;
    Some(Arc::new(orch_thread_token::ModelRelayIssuer::from(
        tools.issuer.as_ref().clone(),
    )))
}

/// The routes, when the section is there and this role serves any.
#[cfg(feature = "surface-model-relay")]
pub fn routes<P: orch_ports::Ports>(
    cfg: &Config,
    app: &Arc<App<P>>,
    signing: Option<Signing>,
) -> Result<Option<SurfaceRoutes>, ConfigError> {
    let (Some(relay), true) = (&cfg.model_relay, cfg.role.runs_control_plane()) else {
        return Ok(None);
    };
    let Some(surface) = surface(cfg)? else {
        return Ok(None);
    };
    let endpoints = cfg
        .models
        .endpoints
        .iter()
        .map(|(name, endpoint)| (name.clone(), endpoint.base_url.clone()));
    let connect = std::time::Duration::from_secs(relay.connect_timeout_secs);
    let forwarder = orch_model_openai::OpenAiForwarder::new(endpoints, connect, signing)
        .map_err(|e| invalid(&e))?;
    tracing::info!(
        models = %relay.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(","),
        agents = %relay.agents.join(","),
        thread_token_budget = relay.thread_token_budget,
        "the model relay is mounted at /model-relay: an agent whose card lists model-relay/v1 is given it"
    );
    Ok(Some(orch_surface_model_relay::routes(
        Arc::clone(app),
        surface,
        forwarder,
    )))
}

#[cfg(not(feature = "surface-model-relay"))]
pub fn routes<P: orch_ports::Ports>(
    _cfg: &Config,
    _app: &Arc<App<P>>,
    _signing: Option<Signing>,
) -> Result<Option<SurfaceRoutes>, ConfigError> {
    Ok(None)
}
