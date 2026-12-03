//! `prompt-statement/v1` (ADR 0087; adam-rs ADR 0077; the owner's decision of 2026-12-03): the
//! orchestrator forwards the person's signed prompt to the agent, which sends it with every model
//! call. The orchestrator signs nothing of its own.
//!
//! The entry is `{"user": <the person's envelope, base64url>, "binding": <base64url of the CBOR
//! preimage of the envelope's p>}`, both byte for byte as intake kept them. **Both members or no
//! entry**: the agent refuses an entry that lacks either, so an envelope without its binding is not
//! sent. It goes in the message's metadata under [`PROMPT_STATEMENT_EXTENSION`] **only when the
//! live card lists the exact URI** (ADR 0008: read for this very call, never remembered, fail
//! closed), and only for a message that carries an envelope. The URI is activated on the request and in the message's own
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

/// The metadata entry of a signed prompt: both members or none. The agent refuses an entry that
/// lacks either, so a prompt with no binding is not forwarded (`None`), never sent half.
pub(crate) fn entry(signed: &SignedPrompt) -> Option<Value> {
    let binding = signed.binding.as_ref()?;
    let mut entry = Map::new();
    entry.insert(
        "user".to_owned(),
        Value::String(signed.envelope.as_str().to_owned()),
    );
    entry.insert(
        "binding".to_owned(),
        Value::String(binding.as_str().to_owned()),
    );
    Some(Value::Object(entry))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_is_the_envelope_and_its_binding_or_nothing() {
        let mut signed = SignedPrompt::new("env".to_owned(), "bind".to_owned());
        assert_eq!(
            entry(&signed),
            Some(serde_json::json!({ "user": "env", "binding": "bind" }))
        );
        signed.binding = None;
        assert_eq!(entry(&signed), None);
    }
}
