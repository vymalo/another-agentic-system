//! The intake check of a signing client's prompt (ADR 0087, decisions 1 and 7; the owner's decision
//! of 2026-12-03).
//!
//! The orchestrator does no cryptography on a person's envelope. It reads the `COSE_Sign1` of the
//! envelope's profile ([`crate::envelope`]), recomputes `p` from the request as it arrived
//! ([`crate::Binding`]), refuses a difference, and refuses an `iat` that is more than
//! [`MAX_AGE_SECS`] old or more than [`MAX_AHEAD_SECS`] ahead of the clock. The envelope is passed
//! on as received.

use crate::binding::{Binding, Received};
use crate::envelope::parse;

/// What the check refused. Every variant is a `403`; the code and reason the client sees are fixed,
/// and the finer reason is for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PresenceError {
    /// A signing client sent no envelope.
    #[error("a signing client's prompt carries no signature")]
    Missing,
    /// The value is not a `COSE_Sign1` of the envelope's profile.
    #[error("the signature is not a COSE_Sign1 of the envelope's profile")]
    Malformed,
    /// The envelope's `p` is not the hash of the request it came with.
    #[error("the signature does not cover the request it came with")]
    Mismatch,
    /// The request has no part the envelope can cover, or its preimage is longer than
    /// [`MAX_BINDING_LEN`]: nothing can be forwarded with the envelope, and an envelope is never
    /// forwarded alone.
    #[error("the request has no part the signature can be bound to")]
    Unbound,
    /// The envelope's `iat` is more than [`MAX_AGE_SECS`] in the past.
    #[error("the signature is too old")]
    Expired,
    /// The envelope's `iat` is more than [`MAX_AHEAD_SECS`] in the future.
    #[error("the signature is dated in the future")]
    Ahead,
}

impl PresenceError {
    /// The problem's `code` for the client.
    pub const fn code(&self) -> &'static str {
        match self {
            PresenceError::Expired => "prompt_signature_expired",
            _ => "prompt_signature_invalid",
        }
    }

    /// The `reason` the client sees.
    pub const fn client_reason(&self) -> &'static str {
        match self {
            PresenceError::Expired => "expired",
            _ => "invalid",
        }
    }

    /// The finer reason, for the orchestrator's log and never the response.
    pub const fn log_reason(&self) -> &'static str {
        match self {
            PresenceError::Missing => "missing",
            PresenceError::Malformed => "malformed",
            PresenceError::Mismatch => "mismatch",
            PresenceError::Unbound => "unbound",
            PresenceError::Expired => "expired",
            PresenceError::Ahead => "ahead",
        }
    }
}

/// The longest envelope accepted: a header, a payload and a signature leave no room for more.
pub const MAX_ENVELOPE_LEN: usize = 16 * 1024;

/// How old an envelope's `iat` may be at intake, in seconds.
pub const MAX_AGE_SECS: u64 = 300;

/// How far ahead of the clock an envelope's `iat` may be at intake, in seconds.
pub const MAX_AHEAD_SECS: u64 = 60;

/// The longest binding that is forwarded, in bytes of the CBOR preimage: the model gateway refuses
/// a longer one. A request whose ids make a longer preimage is refused at intake, never half sent.
pub const MAX_BINDING_LEN: usize = 1024;

/// An envelope that passed the check, and the binding to forward with it.
#[derive(Clone, PartialEq, Eq)]
pub struct Checked<'a> {
    /// The received string itself, never a decoded and re-encoded copy.
    pub envelope: &'a str,
    /// The preimage of `p`, recomputed from the request. The envelope is never forwarded without
    /// it.
    pub binding: Binding,
}

impl std::fmt::Debug for Checked<'_> {
    /// The envelope is a credential-shaped string, so only its length shows (the binding's own
    /// `Debug` does the same).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Checked")
            .field("envelope", &format_args!("<{} bytes>", self.envelope.len()))
            .field("binding", &self.binding)
            .finish()
    }
}

/// Checks that a signing client's envelope is present, is a `COSE_Sign1` of the profile, is dated
/// within the window around `now` (whole seconds since the Unix epoch), and that its `p` is the
/// hash of `received`, the request it came with.
///
/// # Errors
/// [`PresenceError`], in the order of its variants: `Missing` for `None` or an empty string,
/// `Malformed` for a value over [`MAX_ENVELOPE_LEN`] or not of the profile (a compact JWS is one),
/// `Mismatch`, `Expired`, `Ahead`.
pub fn check_presence<'a>(
    envelope: Option<&'a str>,
    received: &Received<'_>,
    now: u64,
) -> Result<Checked<'a>, PresenceError> {
    let envelope = match envelope {
        None | Some("") => return Err(PresenceError::Missing),
        Some(value) => value,
    };
    if envelope.len() > MAX_ENVELOPE_LEN {
        return Err(PresenceError::Malformed);
    }
    let parsed = parse(envelope).ok_or(PresenceError::Malformed)?;
    let binding = Binding::of(received);
    if binding.p() != parsed.p {
        return Err(PresenceError::Mismatch);
    }
    if parsed.iat.saturating_add(MAX_AGE_SECS) < now {
        return Err(PresenceError::Expired);
    }
    if parsed.iat > now.saturating_add(MAX_AHEAD_SECS) {
        return Err(PresenceError::Ahead);
    }
    Ok(Checked { envelope, binding })
}

/// Whether a request from `client_id` must carry a prompt signature (ADR 0087, decision 1): its token was issued to
/// one of the deployment's `signing_clients`.
///
/// - No list (the default) asks nobody: nothing changes for a deployment that lists no client.
/// - `None` is a credential that names no client at all (the proxy header, an MCP static token, a test principal):
///   it is not a signing client's, so its prompts are never checked.
/// - `Some("")` is the **token-with-no-client sentinel** (the `client_id` of a [`Principal`] in `orch-ports`):
///   a token this deployment's issuer signed that names neither `azp` nor `client_id`. Decision 1 fails closed, so
///   such a token is a signing client's.
/// - `Some(id)` is a signing client's when the list names it, compared exactly.
pub fn requires_signature(signing_clients: &[String], client_id: Option<&str>) -> bool {
    if signing_clients.is_empty() {
        return false;
    }
    match client_id {
        None => false,
        Some("") => true,
        Some(id) => signing_clients.iter().any(|client| client == id),
    }
}
