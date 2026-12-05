use std::time::Duration;

use adam_cose_stream::{Params, StreamConfig, encode_stream_with};
use adam_leaf::{CallSigner, LeafError};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::Signing;

/// The longest body signed as a single message, bytes: above it the call is a stream.
pub const MESSAGE_MAX: usize = 4096;

/// The size of a chunk of a signed stream, bytes.
pub const STREAM_CHUNK: usize = 16 * 1024;

/// How long a signed call stays valid, from the moment it is signed (never past the leaf's end). A call is sent at
/// once, so a minute is plenty.
pub const CALL_TTL: Duration = Duration::from_secs(60);

/// The header that carries the head of a signed stream.
pub const STREAM_HEADER: &str = "Stream-Header";

/// Why a call was not signed. Nothing is sent after one.
#[derive(Debug, thiserror::Error)]
pub enum SignError {
    /// The process holds no valid leaf: the call is not sent unsigned.
    #[error("the process holds no valid leaf: the call is not sent unsigned")]
    NoLeaf(#[source] LeafError),
    /// The URL is not an absolute URL, so there is no path to sign.
    #[error("the call cannot be signed: the URL is not a URL")]
    BadUrl,
    /// The codec refused the call.
    #[error("the call cannot be signed")]
    Codec(#[source] LeafError),
}

/// A call as it goes out: the `Content-Type` and the body, and the head of a stream when the body is one.
#[derive(Debug, Clone)]
pub struct SignedCall {
    /// The `Content-Type` of the request: the compact signed wire's media type.
    pub media_type: String,
    /// The body: one signed message, or a signed stream.
    pub body: Vec<u8>,
    /// The value of the `Stream-Header` header (base64url, no padding), for a stream only.
    pub stream_header: Option<String>,
}

/// Signs `body`, the content of one `method` call to `url` (its path, never its query), with the leaf of `signing`.
///
/// `content_type` is the type of the inner body (`application/json`). The call is valid for `ttl`, never past the end of
/// the leaf, and each call has a fresh nonce.
///
/// # Errors
/// [`SignError`] when there is no valid leaf, the URL has no path, or the codec refuses.
pub async fn sign_call(
    signing: &Signing,
    ttl: Duration,
    method: &str,
    url: &str,
    content_type: &str,
    body: &[u8],
) -> Result<SignedCall, SignError> {
    let signer = signing.signer().map_err(SignError::NoLeaf)?;
    let url = url::Url::parse(url).map_err(|_| SignError::BadUrl)?;
    let single = body.len() <= MESSAGE_MAX;
    let params = Params {
        alg: signer.alg(),
        method,
        path: url.path(),
        content_type,
        exp: signer.exp(ttl),
        config: StreamConfig::new(if single { MESSAGE_MAX } else { STREAM_CHUNK }),
    };
    if single {
        let message = signer
            .sign_message(&params, body)
            .await
            .map_err(SignError::Codec)?;
        return Ok(SignedCall {
            media_type: message.media_type,
            body: message.body,
            stream_header: None,
        });
    }
    let encoded = encode_stream_with(
        |to_be_signed: Vec<u8>| std::future::ready(signer.sign(&to_be_signed)),
        signer.kid(),
        CallSigner::nonce().map_err(SignError::Codec)?,
        CallSigner::nonce().map_err(SignError::Codec)?,
        &params,
        body,
    )
    .await
    .map_err(SignError::Codec)?;
    Ok(SignedCall {
        media_type: encoded.media_type,
        body: encoded.body,
        stream_header: Some(URL_SAFE_NO_PAD.encode(&encoded.header)),
    })
}
