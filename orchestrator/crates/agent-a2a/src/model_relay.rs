//! The model relay on the A2A client side (`model-relay/v1`, ADR 0063, ADR 0008): what the message
//! carries when the live card lists the extension.
//!
//! As for the thread tools (`crate::thread_tools`), the adapter mints the token **when it sends**,
//! from the non-secret [`RelayGrant`](orch_core::RelayGrant) on the request, only when the card read
//! for this very call lists the exact URI. The agent then finds under it
//! `{url, token, expiresAt, models, model?}`: our ids and labels, never the name, the address or the
//! credential of what serves them. The token goes into the message and nowhere else.
//!
//! **A message that should carry the relay never goes out without it**: an agent that found none
//! would call a model of its own, which no budget bounds and no person picked. So a token that
//! cannot be minted is [`AgentError::NotSent`].

use std::collections::BTreeSet;

use orch_core::{KnownExtension, RelayGrant};
use orch_ports::{AgentError, SendRequest};
use orch_thread_token::{ModelRelayIssuer, RelayToken};
use secrecy::ExposeSecret;
use serde_json::{Value, json};

/// The extension's member of the message metadata, or `None` when the message carries none: the card
/// does not list the extension, or the request has no grant.
///
/// # Errors
/// [`AgentError::NotSent`] when the token cannot be minted.
pub(crate) fn relay_metadata(
    issuer: Option<&ModelRelayIssuer>,
    req: &SendRequest,
    card_extensions: &BTreeSet<KnownExtension>,
    now: jiff::Timestamp,
) -> Result<Option<Value>, AgentError> {
    let Some(grant) = req
        .model_relay
        .as_ref()
        .filter(|_| card_extensions.contains(&KnownExtension::ModelRelay))
    else {
        return Ok(None);
    };
    let not_sent = |reason: String| {
        AgentError::not_sent(format!(
            "the message was not sent: no model relay token could be minted ({reason})"
        ))
    };
    let issuer = issuer.ok_or_else(|| not_sent("no issuer is configured".to_owned()))?;
    let token = issuer
        .grant(grant, &req.message_id, now)
        .map_err(|error| not_sent(error.to_string()))?;
    Ok(Some(model_relay_metadata(&token, grant)))
}

/// The value of the extension's key in the message metadata
/// ([`docs/api/model-relay-v1/message.md`](../../../../docs/api/model-relay-v1/message.md)).
pub fn model_relay_metadata(token: &RelayToken, grant: &RelayGrant) -> Value {
    let models: Vec<Value> = grant
        .offer
        .models()
        .iter()
        .map(|model| {
            let mut entry = json!({"id": model.id.as_str(), "label": model.label});
            if let Some(window) = model.context_window {
                entry["contextWindow"] = json!(window);
            }
            entry
        })
        .collect();
    let mut metadata = json!({
        "url": token.url,
        "token": token.token.expose_secret(),
        "expiresAt": token.expires_at.to_string(),
        "models": models,
    });
    if let Some(pick) = &grant.pick {
        metadata["model"] = json!(pick.as_str());
    }
    metadata
}
