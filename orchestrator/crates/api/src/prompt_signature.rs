//! The check of a signing client's prompt (ADR 0087; the owner's decision of 2026-12-03), one for
//! every route that writes a person's words: the AG-UI run (`orch-surface-agui`),
//! `startChildSession` and `forkThread`.

use orch_core::{PromptBinding, SignedPrompt};
use orch_ports::Principal;
use orch_prompt_envelope::{Binding, MAX_ENVELOPE_LEN, Received};

use crate::Problem;

/// What a signing client's prompt is checked against: the clock, and the request as it arrived
/// when the route has a defined `p` for it.
#[derive(Debug, Clone, Copy)]
pub struct Intake<'a> {
    /// Whole seconds since the Unix epoch, from the deployment's clock.
    pub now: u64,
    /// The request the envelope signs. `None` for a route that has no defined `p` (a fork): only
    /// the shape and the `iat` window are checked then.
    pub received: Option<&'a Received<'a>>,
}

/// ADR 0087, decisions 1 and 7: a prompt from a **signing client** (`auth.signingClients`) that
/// carries no envelope, one that is not a `COSE_Sign1` of the envelope's profile, one whose `p` is
/// not the hash of the request, or one whose `iat` is more than 300 s old or 60 s ahead, is refused
/// with `403 prompt_signature_invalid` (`prompt_signature_expired` for an old one) before anything
/// is written or any agent is called. No cryptography happens here (the verifier behind the model
/// gateway checks the signature); the finer reason (`missing`, `malformed`, `mismatch`, `ahead`) is
/// logged and never sent. A client that is not listed, and a deployment that lists none, is never
/// checked.
///
/// Returns the prompt **to carry**: the envelope as received and, for a signing client, its binding.
/// **A caller must carry the value this returns, not the one it received**, because the bound and
/// the drop happen inside it. An empty string is no envelope for everyone (so it never makes a
/// message count as signed). A value over [`MAX_ENVELOPE_LEN`] is a signing client's `403`; from a
/// client that is not asked for one it is dropped, since a Stop & send keeps what is carried in the
/// job ledger. Nothing else about such a client's value is looked at.
///
/// Call it only for a request that writes the person's words, before anything is written and before
/// the rate limit and the allowance: a message that is both unsigned and over the limit is the 403,
/// and nothing is counted.
///
/// # Errors
/// The `403` problem above.
pub fn check_prompt_signature(
    principal: &Principal,
    signing_clients: &[String],
    envelope: Option<&str>,
    intake: Intake<'_>,
) -> Result<Option<SignedPrompt>, Problem> {
    if !orch_prompt_envelope::requires_signature(signing_clients, principal.client_id.as_deref()) {
        return Ok(envelope
            .filter(|value| !value.is_empty() && value.len() <= MAX_ENVELOPE_LEN)
            .map(|value| SignedPrompt::envelope_only(value.to_owned())));
    }
    match orch_prompt_envelope::check_presence(envelope, intake.received, intake.now) {
        Ok(checked) => Ok(Some(SignedPrompt {
            envelope: checked.envelope.to_owned().into(),
            binding: checked.binding.as_ref().map(binding_of),
        })),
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
