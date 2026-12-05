//! The check of a signing client's prompt (ADR 0087; the owner's decision of 2026-12-03), one for
//! every route that writes a person's words: the AG-UI run (`orch-surface-agui`),
//! `startChildSession` and `forkThread`.

use orch_core::{PromptBinding, SignedPrompt};
use orch_ports::Principal;
use orch_prompt_envelope::{Binding, MAX_BINDING_LEN, PresenceError, Received};

use crate::Problem;

/// What a prompt is checked against: the clock, and the request as it arrived.
#[derive(Debug, Clone, Copy)]
pub struct Intake<'a> {
    /// Whole seconds since the Unix epoch, from the deployment's clock.
    pub now: u64,
    /// The part of the request the envelope signs, as `p` is computed from it. `None` when the
    /// request has no such part: nothing can be bound then, so a signing client's prompt is
    /// refused and any other client's envelope is dropped.
    pub received: Option<&'a Received<'a>>,
}

/// ADR 0087, decisions 1 and 7: a prompt from a **signing client** (`auth.signingClients`) that
/// carries no envelope, one that is not a `COSE_Sign1` of the envelope's profile, one whose `p` is
/// not the hash of the request, or one whose `iat` is more than 300 s old or 60 s ahead, is refused
/// with `403 prompt_signature_invalid` (`prompt_signature_expired` for an old one) before anything
/// is written or any agent is called. No cryptography happens here (the verifier behind the model
/// gateway checks the signature); the finer reason (`missing`, `malformed`, `mismatch`, `unbound`,
/// `ahead`) is logged and never sent.
///
/// Returns the prompt **to carry**: the envelope as received **and its binding**, always both. The
/// agent refuses an entry that lacks either, so an envelope is never carried alone: the binding is
/// computed from the request for every client that sends an envelope, listed or not, and an
/// envelope whose binding cannot be computed, or whose `p` is not the request's, is dropped from
/// a client that is not listed (nothing is refused for it). **A caller must carry the value this
/// returns, not the one it received.** An empty string is no envelope for everyone (so it never
/// makes a message count as signed). A value over 16 KiB is a signing client's `403`
/// and is dropped from any other, since a Stop & send keeps what is carried in the job ledger.
///
/// A binding over [`MAX_BINDING_LEN`] bytes (an interrupt id of an unknown `resume` entry can make
/// one) is a `400` for an envelope that otherwise passed, because the gateway would refuse the
/// model call; it is refused before anything is written.
///
/// Call it only for a request that writes a person's words, before anything is written and before
/// the rate limit and the allowance: a message that is both unsigned and over the limit is the 403,
/// and nothing is counted.
///
/// # Errors
/// The `403` and the `400` problems above.
pub fn check_prompt_signature(
    principal: &Principal,
    signing_clients: &[String],
    envelope: Option<&str>,
    intake: Intake<'_>,
) -> Result<Option<SignedPrompt>, Problem> {
    let signing =
        orch_prompt_envelope::requires_signature(signing_clients, principal.client_id.as_deref());
    let outcome = match intake.received {
        Some(received) => orch_prompt_envelope::check_presence(envelope, received, intake.now),
        None => match envelope {
            None | Some("") => Err(PresenceError::Missing),
            Some(_) => Err(PresenceError::Unbound),
        },
    };
    match outcome {
        Ok(checked) => {
            if checked.binding.as_bytes().len() > MAX_BINDING_LEN {
                return Err(Problem::bad_request(format!(
                    "the message's ids are too long to sign: the signature's binding is at most \
                     {MAX_BINDING_LEN} bytes"
                )));
            }
            let signed =
                SignedPrompt::new(checked.envelope.to_owned(), binding_of(&checked.binding));
            // what the envelope covers goes with it, verbatim: the agent recomputes `p` from it (ADR 0126)
            Ok(Some(match intake.received {
                Some(received) => {
                    signed.with_message(received.content.clone(), received.forwarded_props.cloned())
                }
                None => signed,
            }))
        }
        // a client that is not listed is never refused: its envelope is dropped, and an absent one
        // is no envelope
        Err(refusal) if !signing => {
            if refusal != PresenceError::Missing {
                tracing::debug!(
                    reason = refusal.log_reason(),
                    "an envelope of a client that is not a signing one was dropped"
                );
            }
            Ok(None)
        }
        Err(refusal) => {
            tracing::warn!(
                reason = refusal.log_reason(),
                "a signing client's prompt was refused"
            );
            Err(Problem::forbidden(
                "this message couldn't be verified as coming from your device; please try again",
            )
            .with_code(refusal.code())
            .with_reason(refusal.client_reason()))
        }
    }
}

fn binding_of(binding: &Binding) -> PromptBinding {
    binding.to_b64u().into()
}

/// The header that carries the person's envelope, a `COSE_Sign1` as base64url (ADR 0120). It is the
/// only carrier.
const PROMPT_USER_SIGNATURE: &str = "prompt-user-signature";

/// The value of the `Prompt-User-Signature` header, trimmed: `None` when absent, `Some("")` when it
/// is sent twice, is not text or is blank, so that it is refused and never taken for absent.
pub fn prompt_user_signature(headers: &axum::http::HeaderMap) -> Option<String> {
    let mut all = headers.get_all(PROMPT_USER_SIGNATURE).iter();
    let first = all.next()?;
    if all.next().is_some() {
        return Some(String::new());
    }
    Some(
        first
            .to_str()
            .map(|v| v.trim().to_owned())
            .unwrap_or_default(),
    )
}
