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
use orch_ports::{AgentError, Wire};
use serde_json::{Map, Value};

/// Whether the card, read for this very call, lists `prompt-statement/v1` by its exact URI.
pub(crate) fn offered(card: &AgentCard) -> bool {
    card.capabilities
        .extensions
        .iter()
        .flatten()
        .any(|e| e.uri == PROMPT_STATEMENT_EXTENSION)
}

/// The member of the entry, and of the card's `params`, that is about the statement of a project's owner.
const PLEDGE: &str = "pledge";

/// Why a message of a shared project was not sent.
const NO_PLEDGE: &str = "this agent cannot work in a shared project";

/// Whether the card says that the agent hands the statement of a project's owner on with its model calls:
/// `prompt-statement/v1` with `params: {"pledge": true}`.
pub fn takes_pledge(card: &AgentCard) -> bool {
    card.capabilities
        .extensions
        .iter()
        .flatten()
        .find(|e| e.uri == PROMPT_STATEMENT_EXTENSION)
        .and_then(|e| e.params.as_ref()?.get(PLEDGE))
        .is_some_and(|value| *value == Value::Bool(true))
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
    if let Some(pledge) = &signed.pledge {
        entry.insert(PLEDGE.to_owned(), Value::String(pledge.clone()));
    }
    Some(Value::Object(entry))
}

/// What the message carries under the extension: nothing for an agent that does not list it.
///
/// A message of a shared project's chat goes only to an agent that says it hands the owner's statement on. Any
/// other would have its model calls counted for the person who wrote, so it gets nothing.
///
/// # Errors
/// [`AgentError::Unsupported`]: nothing is sent.
pub(crate) fn metadata(
    signed: Option<&SignedPrompt>,
    card: &AgentCard,
    wire: Wire,
) -> Result<Option<Value>, AgentError> {
    let Some(signed) = signed else {
        return Ok(None);
    };
    if signed.pledge.is_some() {
        return if takes_pledge(card) {
            Ok(entry(signed))
        } else {
            Err(AgentError::Unsupported(NO_PLEDGE.to_owned()))
        };
    }
    // on the compact wire the pair is the input's `envelope` (ADR 0126)
    Ok((wire == Wire::A2a && offered(card))
        .then(|| entry(signed))
        .flatten())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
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

    fn card(params: Option<Value>) -> AgentCard {
        let mut extension = serde_json::json!({ "uri": PROMPT_STATEMENT_EXTENSION });
        if let Some(params) = params {
            extension["params"] = params;
        }
        serde_json::from_value(serde_json::json!({
            "name": "an agent", "description": "", "version": "1",
            "supportedInterfaces": [], "defaultInputModes": [], "defaultOutputModes": [], "skills": [],
            "capabilities": { "extensions": [extension] },
        }))
        .unwrap()
    }

    /// The three members as an agent reads them, on both wires.
    #[test]
    fn the_statement_of_a_projects_owner_goes_beside_the_pair_on_both_wires() {
        let signed = SignedPrompt::new("env".to_owned(), "bind".to_owned()).with_pledge("owner");
        let card = card(Some(serde_json::json!({ "pledge": true })));
        for wire in [Wire::A2a, Wire::Compact] {
            assert_eq!(
                metadata(Some(&signed), &card, wire).unwrap(),
                Some(serde_json::json!({ "user": "env", "binding": "bind", "pledge": "owner" }))
            );
        }
    }

    #[test]
    fn an_agent_that_does_not_take_the_statement_gets_no_message_of_a_project() {
        let signed = SignedPrompt::new("env".to_owned(), "bind".to_owned());
        let of_project = signed.clone().with_pledge("owner");
        for params in [
            None,
            Some(serde_json::json!({ "pledge": false })),
            Some(serde_json::json!({ "pledge": "true" })),
        ] {
            let card = card(params);
            assert!(matches!(
                metadata(Some(&of_project), &card, Wire::A2a),
                Err(AgentError::Unsupported(_))
            ));
            // and a message of the person's own goes as before
            assert!(metadata(Some(&signed), &card, Wire::A2a).unwrap().is_some());
        }
    }
}
