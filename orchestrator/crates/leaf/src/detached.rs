use std::time::Duration;

use adam_cose_stream::cbor::{bytes, encode, int};
use adam_cose_stream::{sha256, to_be_signed};
use adam_leaf::CallSigner;
use adam_request_verify::cose::{USE_REQUEST, aad, request_context};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ciborium::Value;

use crate::{SignError, Signing};

/// The value of the `Request-Signature` header of a call with no signed body (`adam-request-verify`, use 4): a
/// detached `COSE_Sign1` made with the orchestrator's leaf over `audience`, `method`, the `url`'s path and query, and
/// the SHA-256 of `body` (empty for a call with none). It is valid for the verifier's window around the time it is made.
///
/// # Errors
/// [`SignError`] when the process holds no valid leaf, the URL is not a URL, or the codec refuses.
pub fn request_signature(
    signing: &Signing,
    audience: &str,
    method: &str,
    url: &str,
    body: &[u8],
) -> Result<String, SignError> {
    let signer = signing.signer().map_err(SignError::NoLeaf)?;
    let url = url::Url::parse(url).map_err(|_| SignError::BadUrl)?;
    let nonce = &CallSigner::nonce().map_err(SignError::Codec)?[..8];
    let iat = signer.exp(Duration::ZERO);
    let protected = encode(&Value::Map(vec![
        (int(4), bytes(&signer.kid())),
        (
            int(15),
            Value::Map(vec![(int(6), int(iat)), (int(7), bytes(nonce))]),
        ),
    ]))
    .ok_or(SignError::BadUrl)?;
    let context = aad(
        USE_REQUEST,
        signer.alg().cose(),
        request_context(audience, method, url.path(), url.query(), &sha256(body)),
    );
    let signature = signer
        .sign(&to_be_signed(&protected, &context, &[]))
        .map_err(SignError::Codec)?;
    let message = encode(&Value::Array(vec![
        bytes(&protected),
        Value::Map(Vec::new()),
        Value::Null,
        bytes(&signature),
    ]))
    .ok_or(SignError::BadUrl)?;
    Ok(URL_SAFE_NO_PAD.encode(message))
}
