//! [`ChatModel`] over OpenAI-compatible Responses endpoints (ADR 0005, ADR 0035, ADR 0123).
//!
//! One JSON `POST {base}/responses` with `stream: false` and `store: false`, and the text of the
//! answer's `output_text` parts as the answer. It is the one protocol every model endpoint speaks
//! (a hosted model, a gateway, a local server), so nothing here is specific to a vendor: no host
//! SDK, no gateway product (ADR 0007).
//!
//! [`OpenAiChat`] holds **one client configuration per endpoint name** (`models.endpoints.<name>`
//! of the configuration file: a base URL and a timeout) and sends each request to the endpoint it
//! names ([`ChatRequest::endpoint`]). A name it does not hold is [`ModelError::NotConfigured`]:
//! the configuration checks that every task names an endpoint, so that is a bug and never a
//! configuration outcome, and nothing is sent anywhere else.
//!
//! **The adapter holds no key and sends no bearer** (ADR 0123, ADR 0126). Each call is signed in
//! process with the orchestrator's own leaf ([`orch_leaf::Signing`]) on the compact signed wire: a
//! single message when the body is at most 4 KiB, else a stream with a `Stream-Header`. The base
//! URL is the model gateway itself, not a signing proxy. A process with no valid leaf sends nothing.
//! What the call carries beside the signature is the person's: the envelope and the binding of the
//! message it summarises, byte for byte, in the headers `Prompt-User-Signature` and
//! `Prompt-Binding`. A request with none is not sent. Both are
//! marked sensitive in the request and are never part of an error or of a `Debug` (which prints
//! `<redacted>` for the address too: a deployment may keep it in a secret store). A redirect is
//! never followed.
//!
//! How an answer maps to the port's errors: a refusal of the request for good (4xx other than the
//! cases below) is [`ModelError::Rejected`]; 401 and 403 are [`ModelError::Unauthenticated`],
//! except the 403 whose body says `prompt_expired` ([`ModelError::PromptExpired`]) or
//! `prompt_signature_invalid` ([`ModelError::PromptInvalid`]); 429 is [`ModelError::RateLimited`]
//! with the `Retry-After` the endpoint gave; 408, 5xx, a timeout and a connection that failed are
//! [`ModelError::Unreachable`]; a 2xx that is not a Responses answer is [`ModelError::Protocol`].
//! The last two are transient: the caller may ask again.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use orch_core::{BoxError, TokenCounts};
use orch_leaf::{CALL_TTL, STREAM_HEADER, SignError, Signing, sign_call};
use orch_ports::{ChatAnswer, ChatModel, ChatRequest, ModelError, TranscribeRequest};
use reqwest::StatusCode;
use reqwest::header::{CONTENT_TYPE, HeaderName, HeaderValue, RETRY_AFTER};
use serde::{Deserialize, Serialize};

mod relay;

pub use relay::OpenAiForwarder;

/// The longest `Retry-After` honoured: an endpoint cannot park a request for longer.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(3600);
/// Most bytes of an answer that are read: a title is a few words.
const MAX_BODY_BYTES: usize = 256 * 1024;
/// Most characters of an endpoint's own error message that are kept.
const MAX_ERROR_CHARS: usize = 300;
/// The header the person's COSE envelope goes in, as the orchestrator stored it (base64url).
const PROMPT_USER_SIGNATURE: HeaderName = HeaderName::from_static("prompt-user-signature");
/// The header the binding of that envelope goes in, as the orchestrator stored it (base64url).
const PROMPT_BINDING: HeaderName = HeaderName::from_static("prompt-binding");
/// The header the statement of a shared project's owner goes in: by it the call counts for the owner.
const PROJECT_PLEDGE: HeaderName = HeaderName::from_static("project-pledge");
/// The gateway's error code for a signed prompt that is too old.
const CODE_PROMPT_EXPIRED: &str = "prompt_expired";
/// The gateway's error code for a signed prompt it refuses.
const CODE_PROMPT_INVALID: &str = "prompt_signature_invalid";

/// How to reach the endpoint.
#[derive(Clone)]
pub struct OpenAiConfig {
    /// The endpoint's base URL, up to and not including `/responses` (for example
    /// `http://127.0.0.1:8081/openai/v1`). `http` or `https`.
    pub base_url: String,
    /// How long one question may take, connecting and answering together.
    pub timeout: Duration,
    /// Whether to honour `HTTP(S)_PROXY` from the environment (off by default: the endpoint is
    /// reached directly).
    pub use_system_proxy: bool,
    /// The `reasoning.effort` every call names (`none`, `low`, ...). `None` (the default): the
    /// call has no `reasoning` member and the model's own default applies.
    pub reasoning_effort: Option<&'static str>,
}

impl OpenAiConfig {
    /// A configuration for `base_url` with a 20 second timeout and no proxy.
    pub fn new(base_url: impl Into<String>) -> Self {
        OpenAiConfig {
            base_url: base_url.into(),
            timeout: Duration::from_secs(20),
            use_system_proxy: false,
            reasoning_effort: None,
        }
    }

    /// Sets the `reasoning.effort` of every call. A model that thinks spends the few tokens of a
    /// title on its thinking, so `Some("none")` is what a task asks of one.
    #[must_use]
    pub fn with_reasoning_effort(mut self, effort: Option<&'static str>) -> Self {
        self.reasoning_effort = effort;
        self
    }

    /// Sets the time one question may take.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

impl fmt::Debug for OpenAiConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiConfig")
            // the address may be one a deployment keeps in a secret store (`baseUrl: { file }`)
            .field("base_url", &"<redacted>")
            .field("timeout", &self.timeout)
            .field("use_system_proxy", &self.use_system_proxy)
            .field("reasoning_effort", &self.reasoning_effort)
            .finish()
    }
}

/// The adapter could not be built. Each error names the endpoint, by the name the configuration
/// gives it (never a URL or a credential).
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    /// The base URL is not an `http` or `https` URL.
    #[error("the base URL of the model endpoint `{endpoint}` must start with http:// or https://")]
    BadBaseUrl {
        /// The endpoint's name.
        endpoint: String,
    },
    /// The HTTP client could not be built (TLS backend initialisation).
    #[error("cannot build the HTTP client of the model endpoint `{endpoint}`")]
    Http {
        /// The endpoint's name.
        endpoint: String,
        /// The cause.
        #[source]
        source: BoxError,
    },
}

/// A [`ChatModel`] that asks OpenAI-compatible Responses endpoints, one per name.
#[derive(Clone)]
pub struct OpenAiChat {
    endpoints: Arc<BTreeMap<String, Endpoint>>,
    signing: Option<Signing>,
}

/// One endpoint: its client (with its timeout) and its URL.
struct Endpoint {
    http: reqwest::Client,
    url: String,
    /// `{base}/audio/transcriptions`.
    transcription_url: String,
    reasoning_effort: Option<&'static str>,
}

impl fmt::Debug for OpenAiChat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(
                self.endpoints
                    .keys()
                    .map(|name| (name, "<redacted address>")),
            )
            .finish()
    }
}

impl OpenAiChat {
    /// Builds the adapter over the endpoints `endpoints` (name and configuration) and installs the
    /// `rustls` crypto provider if none is installed yet. No endpoints is a model that holds none:
    /// every question is [`ModelError::NotConfigured`]. Every call is signed with the leaf of
    /// `signing`; with `None`, or while the leaf is not valid, a call fails and nothing is sent.
    ///
    /// # Errors
    /// [`BuildError`] for a base URL that is not `http(s)`, a TLS backend that fails to start; the first endpoint (by name) that is wrong.
    pub fn new(
        endpoints: impl IntoIterator<Item = (String, OpenAiConfig)>,
        signing: Option<Signing>,
    ) -> Result<Self, BuildError> {
        let mut built = BTreeMap::new();
        for (name, cfg) in endpoints {
            let endpoint = Endpoint::new(&name, &cfg)?;
            built.insert(name, endpoint);
        }
        Ok(OpenAiChat {
            endpoints: Arc::new(built),
            signing,
        })
    }

    /// The names of the endpoints this model holds, in order.
    pub fn endpoint_names(&self) -> impl Iterator<Item = &str> {
        self.endpoints.keys().map(String::as_str)
    }
}

/// The base URL of the endpoint `name` without a trailing slash, once it is an `http(s)` one.
fn base_of<'a>(name: &str, base_url: &'a str) -> Result<&'a str, BuildError> {
    let base = base_url.trim().trim_end_matches('/');
    if !(base.starts_with("http://") || base.starts_with("https://")) || base.len() < 9 {
        return Err(BuildError::BadBaseUrl {
            endpoint: name.to_owned(),
        });
    }
    Ok(base)
}

impl Endpoint {
    fn new(name: &str, cfg: &OpenAiConfig) -> Result<Self, BuildError> {
        let base = base_of(name, &cfg.base_url)?;
        // Err means a provider is already installed, which is what we want.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let builder = reqwest::Client::builder()
            .timeout(cfg.timeout)
            .redirect(reqwest::redirect::Policy::none());
        let builder = if cfg.use_system_proxy {
            builder
        } else {
            builder.no_proxy()
        };
        let http = builder.build().map_err(|e| BuildError::Http {
            endpoint: name.to_owned(),
            source: e.without_url().into(),
        })?;
        Ok(Endpoint {
            http,
            url: format!("{base}/responses"),
            transcription_url: format!("{base}/audio/transcriptions"),
            reasoning_effort: cfg.reasoning_effort,
        })
    }
}

#[derive(Serialize)]
struct WireRequest<'a> {
    model: &'a str,
    instructions: &'a str,
    input: &'a str,
    max_output_tokens: u32,
    stream: bool,
    store: bool,
    /// Only when the endpoint names an effort: the member is left out otherwise, byte for byte.
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning: Option<WireReasoning>,
}

#[derive(Serialize)]
struct WireReasoning {
    effort: &'static str,
}

#[derive(Deserialize)]
struct WireResponse {
    #[serde(default)]
    output: Vec<WireItem>,
    /// What the call spent, when the endpoint says. Read leniently: a member of the wrong shape is
    /// no usage, never a refused answer.
    #[serde(default, deserialize_with = "lenient_usage")]
    usage: Option<WireUsage>,
}

#[derive(Deserialize)]
struct WireUsage {
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: Option<u64>,
    input_tokens_details: Option<WireInputDetails>,
    output_tokens_details: Option<WireOutputDetails>,
}

#[derive(Deserialize)]
struct WireInputDetails {
    cached_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct WireOutputDetails {
    reasoning_tokens: Option<u64>,
}

/// A `usage` member of any shape reads: the one that fits is kept, anything else is none.
fn lenient_usage<'de, D>(deserializer: D) -> Result<Option<WireUsage>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value.and_then(|v| serde_json::from_value(v).ok()))
}

impl WireUsage {
    /// The counts, when they pass the door (`total_tokens` the sum, no count past 2^53 - 1): the
    /// endpoint's mistake is no number in a person's usage.
    fn counts(self) -> Option<TokenCounts> {
        let counts = TokenCounts {
            input_tokens: self.input_tokens,
            output_tokens: self.output_tokens,
            total_tokens: self
                .total_tokens
                .unwrap_or_else(|| self.input_tokens.saturating_add(self.output_tokens)),
            reasoning_tokens: self.output_tokens_details.and_then(|d| d.reasoning_tokens),
            cached_input_tokens: self.input_tokens_details.and_then(|d| d.cached_tokens),
            cache_write_input_tokens: None,
        };
        counts.check().ok().map(|()| counts)
    }
}

#[derive(Deserialize)]
struct WireItem {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    content: Vec<WirePart>,
}

#[derive(Deserialize)]
struct WirePart {
    #[serde(rename = "type", default)]
    kind: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct WireErrorBody {
    error: Option<WireError>,
}

#[derive(Deserialize)]
struct WireError {
    message: Option<String>,
    code: Option<String>,
}

/// `Retry-After` as delta-seconds, capped at [`MAX_RETRY_AFTER`] (an HTTP date is not read: the
/// caller backs off by its own schedule then).
fn retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let secs: u64 = headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Duration::from_secs(secs).min(MAX_RETRY_AFTER))
}

/// What a transport failure says, without the URL.
fn transport(err: reqwest::Error) -> ModelError {
    let detail = if err.is_timeout() {
        "the model did not answer in time"
    } else if err.is_connect() {
        "could not connect to the model"
    } else {
        "the request to the model failed"
    };
    ModelError::unreachable(detail).with_source(err.without_url())
}

/// The code of the endpoint's error body (`{"error":{"code":...}}`), when it has one.
fn error_code(body: &[u8]) -> Option<String> {
    serde_json::from_slice::<WireErrorBody>(body)
        .ok()?
        .error?
        .code
}

/// A header value for `text`, marked sensitive. Text a header cannot hold is a request that is not
/// sent: the error names neither header nor value.
fn sensitive(text: &str) -> Result<HeaderValue, ModelError> {
    let mut value = HeaderValue::from_str(text)
        .map_err(|_| ModelError::Rejected("the signed prompt cannot be sent as a header".into()))?;
    value.set_sensitive(true);
    Ok(value)
}

/// The endpoint's own message for a refusal, cut, or the status when it gave none.
fn refusal(status: StatusCode, body: &[u8]) -> String {
    let said = serde_json::from_slice::<WireErrorBody>(body)
        .ok()
        .and_then(|b| b.error)
        .and_then(|e| e.message)
        .map(|m| m.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|m| !m.is_empty());
    match said {
        Some(message) => {
            let cut: String = message.chars().take(MAX_ERROR_CHARS).collect();
            format!("{status}: {cut}")
        }
        None => status.to_string(),
    }
}

/// Reads at most [`MAX_BODY_BYTES`] of the answer.
async fn read_body(mut response: reqwest::Response) -> Result<Vec<u8>, ModelError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport)? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(ModelError::protocol("the model's answer is too large"));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

impl ChatModel for OpenAiChat {
    async fn complete(&self, request: &ChatRequest) -> Result<String, ModelError> {
        self.answer(request).await.map(|answer| answer.text)
    }

    async fn answer(&self, request: &ChatRequest) -> Result<ChatAnswer, ModelError> {
        let Some(endpoint) = self.endpoints.get(&request.endpoint) else {
            return Err(ModelError::NotConfigured);
        };
        endpoint.answer(request, self.signing.as_ref()).await
    }

    async fn transcribe(&self, request: &TranscribeRequest) -> Result<String, ModelError> {
        let Some(endpoint) = self.endpoints.get(&request.endpoint) else {
            return Err(ModelError::NotConfigured);
        };
        endpoint.transcribe(request, self.signing.as_ref()).await
    }
}

/// The answer of the transcription endpoint: `{"text": "..."}` (the OpenAI shape).
#[derive(Deserialize)]
struct WireTranscript {
    text: Option<String>,
}

/// The body of a `multipart/form-data` upload of one WAV file and the text fields `model` and
/// `response_format`, and its boundary. The boundary is chosen so that it is nowhere in the bytes.
fn transcription_form(model: &str, wav: &[u8]) -> (String, Vec<u8>) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut salt = u64::try_from(nanos & u128::from(u64::MAX)).unwrap_or(0);
    let boundary = loop {
        let candidate = format!("orch-transcription-{salt:016x}");
        let found = wav
            .windows(candidate.len())
            .any(|w| w == candidate.as_bytes())
            || model.contains(&candidate);
        if !found {
            break candidate;
        }
        salt = salt.wrapping_add(1);
    };
    let mut body = Vec::with_capacity(wav.len() + 512);
    for (name, value) in [("model", model), ("response_format", "json")] {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"voice-note.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (boundary, body)
}

/// What a refusing status means, as a [`ModelError`]; `Ok` for a success.
fn check_status(
    status: StatusCode,
    bytes: &[u8],
    wait: Option<Duration>,
) -> Result<(), ModelError> {
    match status {
        s if s.is_success() => Ok(()),
        StatusCode::TOO_MANY_REQUESTS => Err(ModelError::RateLimited { retry_after: wait }),
        StatusCode::FORBIDDEN => Err(match error_code(bytes).as_deref() {
            Some(CODE_PROMPT_EXPIRED) => ModelError::PromptExpired,
            Some(CODE_PROMPT_INVALID) => ModelError::PromptInvalid,
            _ => ModelError::Unauthenticated,
        }),
        StatusCode::UNAUTHORIZED => Err(ModelError::Unauthenticated),
        StatusCode::REQUEST_TIMEOUT => {
            Err(ModelError::unreachable("the model timed out the request"))
        }
        s if s.is_server_error() => Err(ModelError::unreachable(format!(
            "the model answered {}",
            s.as_u16()
        ))),
        s if s.is_redirection() => Err(ModelError::Rejected(format!(
            "the model endpoint redirected ({}): configure its final URL",
            s.as_u16()
        ))),
        s => Err(ModelError::Rejected(refusal(s, bytes))),
    }
}

impl Endpoint {
    async fn answer(
        &self,
        request: &ChatRequest,
        signing: Option<&Signing>,
    ) -> Result<ChatAnswer, ModelError> {
        // No signed prompt, no call: the endpoint would refuse it, and nothing is held that could
        // stand in for it (ADR 0123).
        let Some(signed) = request.signed_prompt.as_ref() else {
            return Err(ModelError::Rejected(
                "the call carries no signed prompt".to_owned(),
            ));
        };
        let Some(binding) = signed.binding.as_ref() else {
            return Err(ModelError::Rejected(
                "the signed prompt has no binding".to_owned(),
            ));
        };
        let body = WireRequest {
            model: &request.model,
            instructions: &request.system,
            input: &request.user,
            max_output_tokens: request.max_tokens,
            stream: false,
            store: false,
            reasoning: self.reasoning_effort.map(|effort| WireReasoning { effort }),
        };
        let user_signature = sensitive(signed.envelope.as_str())?;
        let binding = sensitive(binding.as_str())?;
        let pledge = signed.pledge.as_deref().map(sensitive).transpose()?;
        let json = serde_json::to_vec(&body)
            .map_err(|_| ModelError::Rejected("the request cannot be written".to_owned()))?;
        // The call is signed in process with the orchestrator's own leaf (ADR 0126), and sent only then.
        let Some(signing) = signing else {
            return Err(ModelError::unreachable(
                "the process holds no leaf: the call is not sent unsigned",
            ));
        };
        let call = sign_call(
            signing,
            CALL_TTL,
            "POST",
            &self.url,
            "application/json",
            &json,
        )
        .await
        .map_err(|e| match e {
            SignError::NoLeaf(_) => ModelError::unreachable(
                "the process holds no valid leaf: the call is not sent unsigned",
            ),
            other => ModelError::Rejected(other.to_string()),
        })?;
        let mut post = self
            .http
            .post(&self.url)
            .header(CONTENT_TYPE, call.media_type)
            .header(PROMPT_USER_SIGNATURE, user_signature)
            .header(PROMPT_BINDING, binding);
        if let Some(pledge) = pledge {
            post = post.header(PROJECT_PLEDGE, pledge);
        }
        if let Some(head) = call.stream_header {
            post = post.header(STREAM_HEADER, head);
        }
        let response = post.body(call.body).send().await.map_err(transport)?;
        let status = response.status();
        let wait = retry_after(response.headers());
        let bytes = read_body(response).await?;
        check_status(status, &bytes, wait)?;
        let parsed: WireResponse = serde_json::from_slice(&bytes)
            .map_err(|_| ModelError::protocol("the model's answer is not a Responses answer"))?;
        let tokens = parsed.usage.and_then(WireUsage::counts);
        let text: String = parsed
            .output
            .into_iter()
            .filter(|item| item.kind == "message")
            .flat_map(|item| item.content)
            .filter(|part| part.kind == "output_text")
            .filter_map(|part| part.text)
            .collect();
        if text.is_empty() {
            return Err(ModelError::protocol("the model's answer has no text"));
        }
        Ok(ChatAnswer { text, tokens })
    }

    /// One signed `POST {base}/audio/transcriptions` of `request.wav`, as [`Self::answer`] signs and
    /// maps its call.
    async fn transcribe(
        &self,
        request: &TranscribeRequest,
        signing: Option<&Signing>,
    ) -> Result<String, ModelError> {
        let Some(signed) = request.signed_prompt.as_ref() else {
            return Err(ModelError::Rejected(
                "the call carries no signed prompt".to_owned(),
            ));
        };
        let Some(binding) = signed.binding.as_ref() else {
            return Err(ModelError::Rejected(
                "the signed prompt has no binding".to_owned(),
            ));
        };
        let user_signature = sensitive(signed.envelope.as_str())?;
        let binding = sensitive(binding.as_str())?;
        let pledge = signed.pledge.as_deref().map(sensitive).transpose()?;
        let (boundary, form) = transcription_form(&request.model, &request.wav);
        let content_type = format!("multipart/form-data; boundary={boundary}");
        let Some(signing) = signing else {
            return Err(ModelError::unreachable(
                "the process holds no leaf: the call is not sent unsigned",
            ));
        };
        let call = sign_call(
            signing,
            CALL_TTL,
            "POST",
            &self.transcription_url,
            &content_type,
            &form,
        )
        .await
        .map_err(|e| match e {
            SignError::NoLeaf(_) => ModelError::unreachable(
                "the process holds no valid leaf: the call is not sent unsigned",
            ),
            other => ModelError::Rejected(other.to_string()),
        })?;
        let mut post = self
            .http
            .post(&self.transcription_url)
            .header(CONTENT_TYPE, call.media_type)
            .header(PROMPT_USER_SIGNATURE, user_signature)
            .header(PROMPT_BINDING, binding);
        if let Some(pledge) = pledge {
            post = post.header(PROJECT_PLEDGE, pledge);
        }
        if let Some(head) = call.stream_header {
            post = post.header(STREAM_HEADER, head);
        }
        if let Some(timeout) = request.timeout {
            // the request's bound replaces the client's, which a chat call keeps
            post = post.timeout(timeout);
        }
        let response = post.body(call.body).send().await.map_err(transport)?;
        let status = response.status();
        let wait = retry_after(response.headers());
        let bytes = read_body(response).await?;
        check_status(status, &bytes, wait)?;
        let parsed: WireTranscript = serde_json::from_slice(&bytes)
            .map_err(|_| ModelError::protocol("the model's answer is not a transcript"))?;
        parsed
            .text
            .ok_or_else(|| ModelError::protocol("the model's answer has no text"))
    }
}
