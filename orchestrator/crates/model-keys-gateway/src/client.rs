//! The signed calls to the model gateway's internal API, which every adapter of this crate makes. What a call is and how
//! it is signed is in the crate's own docs.

use std::time::Duration;

use orch_leaf::{CALL_TTL, STREAM_HEADER, Signing, request_signature, sign_call};
use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use url::Url;

/// The longest an answer may be.
const MAX_ANSWER: usize = 1024 * 1024;
/// The time every other call may take.
pub(crate) const CALL_TIMEOUT: Duration = Duration::from_secs(5);
/// The wait before the one retry of a call that may be repeated.
const RETRY_AFTER: Duration = Duration::from_millis(200);
/// The media type of the inner body of a signed call.
const CBOR: &str = "application/cbor";

/// How to reach the gateway.
#[derive(Debug, Clone)]
pub struct GatewayConfig {
    /// The gateway's internal address (`https://gateway.internal:8443`).
    pub base_url: String,
    /// The name the gateway is known by to a signature (`Request-Signature` is bound to it).
    pub audience: String,
    /// PEM certificates the gateway's certificate is also checked against (a private authority).
    pub ca_pem: Option<String>,
}

/// Why the adapter could not be built.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BuildError {
    /// The address is not an `http` or `https` URL with a host and no credentials, query or fragment.
    #[error("the gateway address is not usable")]
    BadUrl,
    /// The audience is empty or holds a control character.
    #[error("the gateway audience is not usable")]
    BadAudience,
    /// The CA bundle is not PEM.
    #[error("the gateway CA is not PEM")]
    BadCa,
    /// The HTTP client could not be made.
    #[error("cannot build the gateway HTTP client")]
    Http,
}

/// The gateway did not do what was asked, and the reason is logged. Each port has its own word for it.
#[derive(Debug)]
pub(crate) struct Down;

/// The gateway's internal listener.
pub(crate) struct Client {
    http: reqwest::Client,
    base: Url,
    audience: String,
    signing: Option<Signing>,
}

/// One answer: the status and the bytes.
pub(crate) struct Answer {
    pub(crate) status: StatusCode,
    pub(crate) body: Vec<u8>,
}

pub(crate) fn unavailable(what: &'static str) -> Down {
    tracing::debug!(what, "the model gateway did not do what was asked");
    Down
}

/// A call the gateway refused or did not take: the status is the only thing of its answer that is logged, at `warn`, so
/// that an operator sees a wrong audience (401), a wrong caller (403) or an address that is not the gateway's (404).
/// Never the body, a name or a key.
pub(crate) fn refused(status: StatusCode, what: &'static str) -> Down {
    tracing::warn!(
        status = status.as_u16(),
        what,
        "the model gateway did not take a call"
    );
    Down
}

pub(crate) fn cbor<T: Serialize>(value: &T) -> Result<Vec<u8>, Down> {
    let mut out = Vec::new();
    ciborium::into_writer(value, &mut out)
        .map_err(|_| unavailable("a request cannot be written"))?;
    Ok(out)
}

pub(crate) fn read<T: for<'de> Deserialize<'de>>(body: &[u8]) -> Result<T, Down> {
    ciborium::from_reader(body).map_err(|_| unavailable("an answer is not what was expected"))
}

impl Client {
    /// A client for `cfg`, signing with `signing` (`None`: nothing is sent).
    ///
    /// # Errors
    /// [`BuildError`].
    pub(crate) fn new(cfg: &GatewayConfig, signing: Option<Signing>) -> Result<Self, BuildError> {
        let base = Url::parse(cfg.base_url.trim()).map_err(|_| BuildError::BadUrl)?;
        if !matches!(base.scheme(), "http" | "https")
            || base.host_str().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err(BuildError::BadUrl);
        }
        if cfg.audience.is_empty() || cfg.audience.chars().any(char::is_control) {
            return Err(BuildError::BadAudience);
        }
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let mut builder = reqwest::Client::builder()
            .connect_timeout(CALL_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy();
        if let Some(pem) = &cfg.ca_pem {
            let roots = reqwest::Certificate::from_pem_bundle(pem.as_bytes())
                .map_err(|_| BuildError::BadCa)?;
            if roots.is_empty() {
                return Err(BuildError::BadCa);
            }
            for root in roots {
                builder = builder.add_root_certificate(root);
            }
        }
        Ok(Self {
            http: builder.build().map_err(|_| BuildError::Http)?,
            base,
            audience: cfg.audience.clone(),
            signing,
        })
    }

    /// `{base}/internal/{segments...}`, each segment percent-encoded.
    pub(crate) fn url(&self, segments: &[&str], query: Option<&str>) -> Result<Url, Down> {
        let mut url = self.base.clone();
        {
            let mut path = url
                .path_segments_mut()
                .map_err(|()| unavailable("the address cannot take a path"))?;
            path.pop_if_empty().push("internal").extend(segments);
        }
        url.set_query(query);
        Ok(url)
    }

    /// One signed request. A failure to reach the gateway or to read its answer is `Unavailable`.
    pub(crate) async fn send(
        &self,
        method: Method,
        url: &Url,
        body: Option<Vec<u8>>,
        timeout: Duration,
    ) -> Result<Answer, Down> {
        let signing = self
            .signing
            .as_ref()
            .ok_or_else(|| unavailable("there is no leaf to sign with"))?;
        let mut request = self
            .http
            .request(method.clone(), url.clone())
            .timeout(timeout);
        match body {
            Some(body) => {
                let call = sign_call(
                    signing,
                    CALL_TTL,
                    method.as_str(),
                    url.as_str(),
                    CBOR,
                    &body,
                )
                .await
                .map_err(|_| unavailable("the call cannot be signed"))?;
                request = request
                    .header(reqwest::header::CONTENT_TYPE, call.media_type)
                    .body(call.body);
                if let Some(head) = call.stream_header {
                    request = request.header(STREAM_HEADER, head);
                }
            }
            None => {
                let signature =
                    request_signature(signing, &self.audience, method.as_str(), url.as_str(), b"")
                        .map_err(|_| unavailable("the call cannot be signed"))?;
                request = request.header("Request-Signature", signature);
            }
        }
        let mut response = request
            .send()
            .await
            .map_err(|_| unavailable("the call did not reach the gateway"))?;
        let status = response.status();
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| unavailable("an answer is unreadable"))?
        {
            if body.len() + chunk.len() > MAX_ANSWER {
                return Err(unavailable("an answer is too large"));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Answer { status, body })
    }

    /// A call that may be repeated: once more after a short wait on a transport error or a 503.
    pub(crate) async fn send_again(
        &self,
        method: Method,
        url: &Url,
        body: Option<Vec<u8>>,
    ) -> Result<Answer, Down> {
        match self
            .send(method.clone(), url, body.clone(), CALL_TIMEOUT)
            .await
        {
            Ok(answer) if answer.status != StatusCode::SERVICE_UNAVAILABLE => Ok(answer),
            _ => {
                tokio::time::sleep(RETRY_AFTER).await;
                self.send(method, url, body, CALL_TIMEOUT).await
            }
        }
    }
}

/// `Ok` for the status wanted, `Unavailable` for any other (the gateway's class of failure is not the caller's).
pub(crate) fn expect(answer: &Answer, wanted: StatusCode) -> Result<(), Down> {
    if answer.status == wanted {
        Ok(())
    } else {
        Err(refused(
            answer.status,
            "the gateway answered with a status that was not expected",
        ))
    }
}
