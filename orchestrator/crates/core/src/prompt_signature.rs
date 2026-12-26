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

/// A person's signed prompt (ADR 0087): the envelope their app sent and its binding. **One value**
/// goes from intake through the input, the command, the outbox row, the job ledger of a Stop & send
/// and the agent's request, so that a member added later is one change. A resumed run, an ask or a
/// verification is sent the one of the thread's latest message: each message brings its own.
///
/// It is not conversation content: no event, frame, step or export holds it. `Debug` shows lengths
/// and never a value.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedPrompt {
    /// The `COSE_Sign1` as base64url, byte for byte.
    pub envelope: PromptSignature,
    /// What the gateway needs beside the envelope to check what it covers. Intake always fills it
    /// and never keeps an envelope without it, because the agent refuses a half entry. It is
    /// optional only so that a row written by a build that kept none still reads: such a prompt is
    /// not forwarded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<PromptBinding>,
    /// The `content` of the AG-UI message the envelope covers, exactly as the person's request carried it
    /// (a string or an array of parts). The agent recomputes `p` from it, so it goes with the envelope on
    /// the compact wire (ADR 0126). `None` for a row written before the orchestrator kept it: such a
    /// prompt is not forwarded on that wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<serde_json::Value>,
    /// The run's `forwardedProps` as the request carried them, `None` when it had none.
    #[serde(
        default,
        rename = "forwardedProps",
        skip_serializing_if = "Option::is_none"
    )]
    pub forwarded_props: Option<serde_json::Value>,
    /// In a chat of a shared project (ADR 0139), the statement the project's owner signed: it says whom
    /// the call counts for. Read from the project for each call and never kept with the message, so that a call
    /// carries the statement of today and not the one of the day it was asked.
    #[serde(skip)]
    pub pledge: Option<String>,
}

impl fmt::Debug for SignedPrompt {
    /// Lengths and presence, never a value: the envelope and the person's own words stay out of a log line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignedPrompt")
            .field("envelope", &self.envelope)
            .field("binding", &self.binding)
            .field("content", &self.content.as_ref().map(|_| "<present>"))
            .field(
                "forwarded_props",
                &self.forwarded_props.as_ref().map(|_| "<present>"),
            )
            .field("pledge", &self.pledge.as_ref().map(|_| "<present>"))
            .finish()
    }
}

impl SignedPrompt {
    /// An envelope with the binding of the request it was checked against.
    pub fn new(envelope: impl Into<PromptSignature>, binding: impl Into<PromptBinding>) -> Self {
        Self {
            envelope: envelope.into(),
            binding: Some(binding.into()),
            content: None,
            forwarded_props: None,
            pledge: None,
        }
    }

    /// The same, for a chat of a shared project: with the statement of the project's owner.
    #[must_use]
    pub fn with_pledge(mut self, statement: impl Into<String>) -> Self {
        self.pledge = Some(statement.into());
        self
    }

    /// The same, with the message the envelope covers: its `content` and the run's `forwardedProps`, as the
    /// request carried them (ADR 0126).
    #[must_use]
    pub fn with_message(
        mut self,
        content: serde_json::Value,
        forwarded_props: Option<serde_json::Value>,
    ) -> Self {
        self.content = Some(content);
        self.forwarded_props = forwarded_props.filter(|props| !props.is_null());
        self
    }
}
