//! [`HttpModelKeyGateway`]: the [`ModelKeyGateway`] of a person's own model key over the model gateway's internal
//! routes (`/internal/own-keys/...`).
//!
//! **No key crosses this adapter.** A request holds the person's id, the provider, the vault id and the version of the
//! key in the vault; the gateway reads the key from the vault itself. No type here has a place for a key.
//!
//! Every call is signed with the orchestrator's own leaf ([`orch_leaf::Signing`]): a call with a body on the compact
//! signed wire, a call with none with a `Request-Signature`. A process with no valid leaf sends nothing.
//!
//! **Transport.** The address is `http` or `https`: the same rule as the orchestrator's connection to the model gateway
//! for a model call. The internal API carries no key (a vault id and a version), every call is signed, and the network
//! policy limits the port to the orchestrator, so this connection asks no more than that one does.
//!
//! The body of a request and of an answer is CBOR with text keys. No error holds a URL, a body or the gateway's words:
//! a failure is a class of the check ([`KeyCheckFailure`]) or `Unavailable`. `check` is never retried (the person's next
//! offer repeats it); `forget`, `forget_all` and `set_cap` are retried once, after 200 ms, on a transport error or a 503.

use std::collections::BTreeMap;
use std::time::Duration;

use orch_core::{ModelKeyState, OwnModel, ProviderId, Timestamp, UsageMonth, UserId};
use orch_leaf::{CALL_TTL, STREAM_HEADER, Signing, request_signature, sign_call};
use orch_ports::{KeyCheckFailure, KeyStatus, ModelKeyGateway, ModelKeyGatewayError};
use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use url::Url;

/// The longest an answer may be.
const MAX_ANSWER: usize = 1024 * 1024;
/// The time a check may take: the gateway's own budget is 20 s (3 s for the vault, 10 s for the provider, and a
/// margin), so the caller waits longer.
const CHECK_TIMEOUT: Duration = Duration::from_secs(25);
/// The time every other call may take.
const CALL_TIMEOUT: Duration = Duration::from_secs(5);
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

/// The gateway's internal routes, as a port.
pub struct HttpModelKeyGateway {
    http: reqwest::Client,
    base: Url,
    audience: String,
    signing: Option<Signing>,
}

impl std::fmt::Debug for HttpModelKeyGateway {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HttpModelKeyGateway")
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CheckBody<'a> {
    vault_id: &'a str,
    version: u64,
    /// always present, a number or null: the orchestrator is the source of truth of the cap
    daily_tokens: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CapBody {
    daily_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct Checked {
    models: Vec<OwnModel>,
}

#[derive(Deserialize)]
struct Failure {
    class: String,
}

#[derive(Deserialize)]
struct Statuses {
    providers: Vec<WireStatus>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireStatus {
    provider: String,
    state: String,
    last_used_at: Option<String>,
}

#[derive(Deserialize)]
struct Served {
    models: BTreeMap<String, u64>,
}

/// One answer: the status and the bytes.
struct Answer {
    status: StatusCode,
    body: Vec<u8>,
}

fn unavailable(what: &'static str) -> ModelKeyGatewayError {
    tracing::debug!(what, "the model gateway did not do what was asked");
    ModelKeyGatewayError::Unavailable
}

/// A call the gateway refused or did not take: the status is the only thing of its answer that is logged, at `warn`, so
/// that an operator sees a wrong audience (401), a wrong caller (403) or an address that is not the gateway's (404).
/// Never the body, a name or a key.
fn refused(status: StatusCode, what: &'static str) -> ModelKeyGatewayError {
    tracing::warn!(
        status = status.as_u16(),
        what,
        "the model gateway did not take a call"
    );
    ModelKeyGatewayError::Unavailable
}

fn cbor<T: Serialize>(value: &T) -> Result<Vec<u8>, ModelKeyGatewayError> {
    let mut out = Vec::new();
    ciborium::into_writer(value, &mut out)
        .map_err(|_| unavailable("a request cannot be written"))?;
    Ok(out)
}

fn read<T: for<'de> Deserialize<'de>>(body: &[u8]) -> Result<T, ModelKeyGatewayError> {
    ciborium::from_reader(body).map_err(|_| unavailable("an answer is not what was expected"))
}

impl HttpModelKeyGateway {
    /// An adapter for `cfg`, signing with `signing` (`None`: nothing is sent).
    ///
    /// # Errors
    /// [`BuildError`].
    pub fn new(cfg: &GatewayConfig, signing: Option<Signing>) -> Result<Self, BuildError> {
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

    /// `{base}/internal/own-keys/{segments...}`, each segment percent-encoded.
    fn url(&self, segments: &[&str], query: Option<&str>) -> Result<Url, ModelKeyGatewayError> {
        let mut url = self.base.clone();
        {
            let mut path = url
                .path_segments_mut()
                .map_err(|()| unavailable("the address cannot take a path"))?;
            path.pop_if_empty()
                .extend(["internal", "own-keys"])
                .extend(segments);
        }
        url.set_query(query);
        Ok(url)
    }

    /// One signed request. A failure to reach the gateway or to read its answer is `Unavailable`.
    async fn send(
        &self,
        method: Method,
        url: &Url,
        body: Option<Vec<u8>>,
        timeout: Duration,
    ) -> Result<Answer, ModelKeyGatewayError> {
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
    async fn send_again(
        &self,
        method: Method,
        url: &Url,
        body: Option<Vec<u8>>,
    ) -> Result<Answer, ModelKeyGatewayError> {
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
fn expect(answer: &Answer, wanted: StatusCode) -> Result<(), ModelKeyGatewayError> {
    if answer.status == wanted {
        Ok(())
    } else {
        Err(refused(
            answer.status,
            "the gateway answered with a status that was not expected",
        ))
    }
}

impl ModelKeyGateway for HttpModelKeyGateway {
    async fn check(
        &self,
        owner: &UserId,
        vault_id: &str,
        provider: &ProviderId,
        version: u64,
        daily_cap_tokens: Option<u64>,
    ) -> Result<Vec<OwnModel>, ModelKeyGatewayError> {
        let url = self.url(&[owner.as_str(), provider.as_str()], None)?;
        let body = cbor(&CheckBody {
            vault_id,
            version,
            daily_tokens: daily_cap_tokens,
        })?;
        // never retried: a check is the person's offer, and the next one counts toward the hour's ten
        let answer = self
            .send(Method::PUT, &url, Some(body), CHECK_TIMEOUT)
            .await?;
        match answer.status {
            StatusCode::OK => Ok(read::<Checked>(&answer.body)?.models),
            StatusCode::UNPROCESSABLE_ENTITY => {
                let class = match read::<Failure>(&answer.body)?.class.as_str() {
                    "auth" => KeyCheckFailure::Auth,
                    "quota" => KeyCheckFailure::Quota,
                    "unreachable" => KeyCheckFailure::Unreachable,
                    _ => return Err(unavailable("the gateway named a class that is not known")),
                };
                Err(ModelKeyGatewayError::Check(class))
            }
            // the gateway holds a newer version than the one asked for: `forget` and the check again puts it back
            StatusCode::CONFLICT => Err(ModelKeyGatewayError::Stale),
            other => Err(refused(other, "the check was not answered")),
        }
    }

    async fn forget(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<(), ModelKeyGatewayError> {
        let url = self.url(&[owner.as_str(), provider.as_str()], None)?;
        expect(
            &self.send_again(Method::DELETE, &url, None).await?,
            StatusCode::NO_CONTENT,
        )
    }

    async fn forget_all(&self, owner: &UserId) -> Result<(), ModelKeyGatewayError> {
        let url = self.url(&[owner.as_str()], None)?;
        expect(
            &self.send_again(Method::DELETE, &url, None).await?,
            StatusCode::NO_CONTENT,
        )
    }

    async fn status(&self, owner: &UserId) -> Result<Vec<KeyStatus>, ModelKeyGatewayError> {
        let url = self.url(&[owner.as_str()], None)?;
        let answer = self.send(Method::GET, &url, None, CALL_TIMEOUT).await?;
        expect(&answer, StatusCode::OK)?;
        let wire: Statuses = read(&answer.body)?;
        // a line that is not understood is left out: the list shows the stored row for it
        Ok(wire
            .providers
            .into_iter()
            .filter_map(|p| {
                Some(KeyStatus {
                    provider: ProviderId::parse(&p.provider).ok()?,
                    state: ModelKeyState::parse(&p.state)?,
                    last_used_at: match p.last_used_at {
                        Some(at) => Some(at.parse::<Timestamp>().ok()?),
                        None => None,
                    },
                })
            })
            .collect())
    }

    async fn served(
        &self,
        owner: &UserId,
        month: UsageMonth,
    ) -> Result<BTreeMap<String, u64>, ModelKeyGatewayError> {
        let url = self.url(&[owner.as_str(), "served"], Some(&format!("month={month}")))?;
        let answer = self.send(Method::GET, &url, None, CALL_TIMEOUT).await?;
        expect(&answer, StatusCode::OK)?;
        Ok(read::<Served>(&answer.body)?.models)
    }

    async fn set_cap(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> Result<(), ModelKeyGatewayError> {
        let url = self.url(&[owner.as_str(), provider.as_str(), "cap"], None)?;
        let body = cbor(&CapBody {
            daily_tokens: daily_cap_tokens,
        })?;
        expect(
            &self.send_again(Method::PUT, &url, Some(body)).await?,
            StatusCode::NO_CONTENT,
        )
    }
}
