//! The presence check of a signing client's prompt (ADR 0087, decision 1; the owner's decision of 2026-11-25).
//!
//! The orchestrator does not verify the person's signature on the cloud path. It checks that the envelope is there and
//! has the shape of one of the two forms, a compact JWS or a `COSE_Sign1` ([`crate::cose`], ADR 0120), and passes the
//! received string on unchanged. Presence and shape only: no decoding of the payload, no cryptography.

/// What the presence check refused: ADR 0087's `403 prompt_signature_invalid`, reason `invalid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PresenceError {
    /// A signing client sent no `vymalo.promptSignature`.
    #[error("a signing client's prompt carries no signature")]
    Missing,
    /// The value is neither three non-empty, base64url, dot-separated parts nor a `COSE_Sign1` of the envelope's profile.
    #[error(
        "the signature is neither a compact JWS of three parts nor a COSE_Sign1 of the envelope's profile"
    )]
    Malformed,
}

impl PresenceError {
    /// The problem's `code` for the client.
    pub const fn code(&self) -> &'static str {
        "prompt_signature_invalid"
    }

    /// The `reason` the client sees: `invalid`.
    pub const fn client_reason(&self) -> &'static str {
        "invalid"
    }

    /// The finer reason, for the orchestrator's log and never the response.
    pub const fn log_reason(&self) -> &'static str {
        match self {
            PresenceError::Missing => "missing",
            PresenceError::Malformed => "malformed",
        }
    }
}

/// The longest envelope accepted: a header, a signature and a detached payload leave no room for more.
pub const MAX_ENVELOPE_LEN: usize = 16 * 1024;

/// Checks that a signing client's envelope is present and shaped like one of the two forms. A compact JWS (RFC 7515):
/// three non-empty parts of base64url characters separated by two dots, except that the middle part (the detached
/// payload, appendix F) may be empty. A `COSE_Sign1` (RFC 9052) of the envelope's profile as base64url, which has no
/// dot: the dot says which form is meant. Returns the received string itself, never a decoded and re-encoded copy.
///
/// # Errors
/// [`PresenceError::Missing`] for `None` or an empty string, [`PresenceError::Malformed`] for any other shape.
pub fn check_presence(envelope: Option<&str>) -> Result<&str, PresenceError> {
    let envelope = match envelope {
        None | Some("") => return Err(PresenceError::Missing),
        Some(value) => value,
    };
    if envelope.len() > MAX_ENVELOPE_LEN {
        return Err(PresenceError::Malformed);
    }
    if !envelope.contains('.') {
        // A COSE_Sign1 is base64url of CBOR: it has no dot, which no compact JWS can lack.
        return if crate::cose::is_cose_envelope(envelope) {
            Ok(envelope)
        } else {
            Err(PresenceError::Malformed)
        };
    }
    let mut parts = envelope.split('.');
    let (Some(header), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(PresenceError::Malformed);
    };
    let base64url = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    if header.is_empty()
        || signature.is_empty()
        || !base64url(header)
        || !base64url(payload)
        || !base64url(signature)
    {
        return Err(PresenceError::Malformed);
    }
    Ok(envelope)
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_detached_compact_jws_passes_and_is_returned_as_received() {
        let envelope = "eyJhbGciOiJFUzI1NiJ9..c2ln-_x";
        assert_eq!(check_presence(Some(envelope)), Ok(envelope));
        assert!(std::ptr::eq(
            check_presence(Some(envelope)).unwrap(),
            envelope
        ));
    }

    #[test]
    fn an_attached_payload_is_still_three_parts() {
        assert!(check_presence(Some("aa.bb.cc")).is_ok());
    }

    #[test]
    fn a_cose_envelope_passes_and_is_returned_as_received() {
        use base64::Engine as _;
        let bytes = crate::cose::tests::envelope(1_800_000_000);
        let envelope = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
        assert_eq!(check_presence(Some(&envelope)), Ok(envelope.as_str()));
        assert!(std::ptr::eq(
            check_presence(Some(&envelope)).unwrap(),
            envelope.as_str()
        ));
        assert!(
            !envelope.contains('.'),
            "the dot is what tells the forms apart"
        );
    }

    #[test]
    fn a_value_with_no_dot_that_is_not_a_cose_envelope_is_malformed() {
        for bad in ["abc", "eyJhbGciOiJFUzI1NiJ9", "AAAA", "gA"] {
            assert_eq!(
                check_presence(Some(bad)),
                Err(PresenceError::Malformed),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn nothing_is_missing() {
        assert_eq!(check_presence(None), Err(PresenceError::Missing));
        assert_eq!(check_presence(Some("")), Err(PresenceError::Missing));
    }

    #[test]
    fn any_other_shape_is_malformed() {
        for bad in [
            "a.b", "a.b.c.d", ".b.c", "a.b.", "a..", "a b.c.d", "a.b.c=", "a.b.c\n", "ä.b.c", "...",
        ] {
            assert_eq!(
                check_presence(Some(bad)),
                Err(PresenceError::Malformed),
                "{bad:?}"
            );
        }
        let long = format!("a..{}", "c".repeat(MAX_ENVELOPE_LEN));
        assert_eq!(check_presence(Some(&long)), Err(PresenceError::Malformed));
    }

    #[test]
    fn the_refusal_is_the_contracts() {
        for e in [PresenceError::Missing, PresenceError::Malformed] {
            assert_eq!(e.code(), "prompt_signature_invalid");
            assert_eq!(e.client_reason(), "invalid");
        }
        assert_eq!(PresenceError::Missing.log_reason(), "missing");
        assert_eq!(PresenceError::Malformed.log_reason(), "malformed");
    }

    #[test]
    fn a_signing_client_is_the_tokens_client_and_an_empty_list_asks_nobody() {
        let list = vec!["desktop".to_owned(), "ios".to_owned()];
        // no list: nobody signs, whatever the token names
        assert!(!requires_signature(&[], Some("desktop")));
        assert!(!requires_signature(&[], Some("")));
        // a listed client, and only a listed one
        assert!(requires_signature(&list, Some("desktop")));
        assert!(requires_signature(&list, Some("ios")));
        assert!(!requires_signature(&list, Some("web-client")));
        // a credential that names no client at all is never asked (the proxy header, an MCP token)
        assert!(!requires_signature(&list, None));
        // the token-with-no-client sentinel is a signing client's, which is what failing closed means
        assert!(requires_signature(&list, Some("")));
        // compared exactly: no prefix, no case folding, no trimming
        for other in ["Desktop", "deskto", " desktop", "desktop ", "desktop,ios"] {
            assert!(!requires_signature(&list, Some(other)), "{other:?}");
        }
    }
}
