//! The person's prompt signature (ADR 0087) as the core carries it: [`SignedPrompt`], the one type
//! of the whole path from intake to the agent's request, made of the envelope
//! ([`PromptSignature`]) and the binding only the request it came in could give ([`PromptBinding`]).

use std::fmt;

use serde::{Deserialize, Serialize};

/// The person's prompt signature (ADR 0087, decision 2): the `COSE_Sign1` their app sent, kept
/// **byte for byte** and never decoded here. It is a credential-shaped string, so `Debug` shows its
/// **length** and never its value: every type that carries it ([`Input`](crate::Input),
/// [`Command`](crate::Command), [`Job`](crate::Job), an outbox row) derives `Debug`, and none of
/// them may put it in a log line. There is no `Display`.
///
/// It serialises as the plain string. Serialising is not redaction: whoever hands a job to a person
/// takes the [`SignedPrompt`] out first.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PromptSignature(String);

impl PromptSignature {
    /// The bytes as they were received.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The bytes as they were received, owned.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl From<String> for PromptSignature {
    fn from(received: String) -> Self {
        Self(received)
    }
}

impl fmt::Debug for PromptSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&Length(&self.0), f)
    }
}

/// A string as `Debug` shows it here: how long it is, never what it says.
struct Length<'a>(&'a str);

impl fmt::Debug for Length<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{} bytes>", self.0.len())
    }
}

/// The binding of a person's envelope (the owner's decision of 2026-12-03): the CBOR preimage of
/// the envelope's `p`, as base64url, computed at intake where the request as it arrived is in hand.
/// None of it can be rebuilt later from the text that is kept. It is forwarded with the envelope so
/// that the model gateway can check `SHA-256(binding) == p`. Like the envelope it holds hashes of a
/// person's words, so `Debug` shows its length and never its value.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PromptBinding(String);

impl PromptBinding {
    /// The base64url bytes.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for PromptBinding {
    fn from(encoded: String) -> Self {
        Self(encoded)
    }
}

impl fmt::Debug for PromptBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&Length(&self.0), f)
    }
}

/// A person's signed prompt (ADR 0087): the envelope their app sent and, when the route could say
/// it, its binding. **One value** goes from intake through the input, the command, the outbox row,
/// the job ledger of a Stop & send and the agent's request, so that a member added later is one
/// change. A resumed run is sent the one of its latest message: each message brings its own.
///
/// It is not conversation content: no event, frame, step or export holds it. `Debug` shows lengths
/// and never a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedPrompt {
    /// The `COSE_Sign1` as base64url, byte for byte.
    pub envelope: PromptSignature,
    /// What the gateway needs beside the envelope to check what it covers. **Optional.** A run (a
    /// message or a resumed answer) and a helper-session start fill it. A REST fork or edit has
    /// none, because the contract does not say what `p` of it covers, so it is signed and the
    /// agent is sent the envelope alone. A row written before the member existed has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<PromptBinding>,
}

impl SignedPrompt {
    /// An envelope with no binding: all that a route which cannot say what was signed may hold.
    pub fn envelope_only(received: impl Into<PromptSignature>) -> Self {
        Self {
            envelope: received.into(),
            binding: None,
        }
    }
}
