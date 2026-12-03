//! `prompt-statement/v1` (ADR 0087; adam-rs ADR 0077; the owner's decision of 2026-12-03): the
//! orchestrator forwards the person's signed prompt to the agent, which sends it with every model
//! call. The orchestrator signs nothing of its own.
//!
//! The entry is `{"user": <the person's envelope, base64url>, "binding": <base64url of the CBOR
//! preimage of the envelope's p>}`, both byte for byte as intake kept them. `binding` is left out
//! when the route that took the message could not say it (a fork or an edit). It goes in the
//! message's metadata under [`PROMPT_STATEMENT_EXTENSION`] **only when the live card lists the
//! exact URI** (ADR 0008: read for this very call, never remembered, fail closed), and only for a
//! message that carries an envelope. The URI is activated on the request and in the message's own
//! `extensions`.
//!
//! Each message brings its own entry, so a resumed run is sent the envelope of its latest message.

use a2a::AgentCard;
use orch_core::{PROMPT_STATEMENT_EXTENSION, SignedPrompt};
use serde_json::{Map, Value};

/// Whether the card, read for this very call, lists `prompt-statement/v1` by its exact URI.
pub(crate) fn offered(card: &AgentCard) -> bool {
    card.capabilities
        .extensions
        .iter()
        .flatten()
        .any(|e| e.uri == PROMPT_STATEMENT_EXTENSION)
}

/// The metadata entry of a signed prompt.
pub(crate) fn entry(signed: &SignedPrompt) -> Value {
    let mut entry = Map::new();
    entry.insert(
        "user".to_owned(),
        Value::String(signed.envelope.as_str().to_owned()),
    );
    if let Some(binding) = &signed.binding {
        entry.insert(
            "binding".to_owned(),
            Value::String(binding.as_str().to_owned()),
        );
    }
    Value::Object(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_is_the_envelope_and_its_binding() {
        let mut signed = SignedPrompt::envelope_only("env".to_owned());
        assert_eq!(entry(&signed), serde_json::json!({ "user": "env" }));
        signed.binding = Some("bind".to_owned().into());
        assert_eq!(
            entry(&signed),
            serde_json::json!({ "user": "env", "binding": "bind" })
        );
    }
}
