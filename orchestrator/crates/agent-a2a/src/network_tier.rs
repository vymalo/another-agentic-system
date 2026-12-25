//! The network tier of a message on the A2A client side (`network-tier/v1`, ADR 0062, ADR 0008): what
//! the card says, and what the message carries.
//!
//! The rules are the access tier's (`crate::access_tier`): the URI is listed exactly, with
//! well-formed `params`, or the card offers nothing; a message that names a tier the card read for
//! this very call does not honour is **not sent**; a message that names none is plain.

use a2a::AgentCard;
use orch_core::{NETWORK_TIER_EXTENSION, NetworkListing, NetworkOffer};
use orch_ports::{AgentError, SendRequest};
use serde_json::{Value, json};

/// What the card says under `network-tier/v1`.
pub fn network_tier_from_card(card: &AgentCard) -> NetworkListing {
    let Some(entry) = card
        .capabilities
        .extensions
        .iter()
        .flatten()
        .find(|e| e.uri == NETWORK_TIER_EXTENSION)
    else {
        return NetworkListing::Absent;
    };
    entry
        .params
        .as_ref()
        .and_then(|params| {
            NetworkOffer::from_params(&Value::Object(params.clone().into_iter().collect()))
        })
        .map_or(NetworkListing::Malformed, NetworkListing::Offered)
}

/// The value of the extension's key in the message metadata, or `None` for a message that names no
/// network tier.
///
/// # Errors
/// Nothing is sent on either: [`AgentError::Unsupported`] when the message names a tier the card
/// does not honour any more; [`AgentError::Protocol`] (retryable) when the message is plain under a
/// cap because the card the sender read listed no tier, and this card lists the extension.
pub(crate) fn network_metadata(
    req: &SendRequest,
    listing: &NetworkListing,
) -> Result<Option<Value>, AgentError> {
    match (req.network.tier, req.network.cap) {
        (Some(tier), _) if listing.honours(tier) => Ok(Some(json!({ "tier": tier }))),
        (Some(tier), _) => Err(AgentError::Unsupported(format!(
            "the agent no longer takes the network tier '{tier}'"
        ))),
        (None, Some(_)) if *listing != NetworkListing::Absent => Err(AgentError::protocol(
            "the agent's network tiers changed while the message was being sent; it is decided again",
        )),
        (None, _) => Ok(None),
    }
}
