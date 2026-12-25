//! `GET /agui/agents/{agentId}/capabilities`: the `AgentCapabilities` document of an agent.
//!
//! The shape is the spec's; retrieval is ours (the spec leaves it open). The card is read live
//! on every request and never cached (ADR 0008), so the response says `Cache-Control: no-store`.
//! A card that cannot be read gives a smaller document, not an error: the identity, the
//! transport and the interrupt support are ours to state, and nothing the card would have added
//! (description, version, release channels, A2UI) is assumed.

use axum::extract::{Path, State};
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use orch_agui_projection::{CardFacts, agent_capabilities};
use orch_api::{ApiError, Problem};
use orch_core::AgentId;
use orch_ports::{Ports, Principal};

use crate::State as SurfaceState;

pub(crate) async fn capabilities<P: Ports>(
    State(state): State<SurfaceState<P>>,
    Extension(principal): Extension<Principal>,
    Path(agent_id): Path<String>,
) -> Result<Response, ApiError> {
    let Some(agent) = state
        .app
        .describe_agent(&principal, &AgentId::new(agent_id))
        .await?
    else {
        return Err(Problem::not_found("no such agent").into());
    };
    let parts = state.intake.parts;
    let facts = agent.card.map(|card| CardFacts {
        // the types a person may attach, only to an agent that takes a file by id (ADR 0128)
        input_modes: card
            .offers(orch_core::KnownExtension::FileRefs)
            .then(|| card.input_modes.clone()),
        parts,
        description: card.description,
        version: card.version,
        releases: card.releases,
        ui: card.ui.map(|ui| ui.versions).unwrap_or_default(),
        extensions: card.extensions,
        access_tier: card.access_tier.offer().cloned(),
        commands: card.commands.offer().cloned(),
        child_sessions: card.child_sessions,
        // the cap of this person on this agent (ADR 0061), over the roles that let them invoke it
        max_tier: state.app.access(&principal).max_tier_for(&agent.id),
        network_tier: card.network_tier.offer().cloned(),
        max_network_tier: state.app.access(&principal).max_network_tier_for(&agent.id),
    });
    let document = agent_capabilities(&agent.id, &agent.name, facts.as_ref());
    Ok((
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(document),
    )
        .into_response())
}
