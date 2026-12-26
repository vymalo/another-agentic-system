//! [`ModelForwarder`] over OpenAI-compatible Chat Completions endpoints (`model-relay/v1`, ADR 0063).
//!
//! One signed `POST {base}/chat/completions` with the body the relay gives, and the answer's bytes
//! as they come. The rules of the call are [`OpenAiChat`](crate::OpenAiChat)'s: signed in process
//! with the orchestrator's own leaf, the person's envelope and binding in two sensitive headers, no
//! bearer, no redirect followed. Nothing of the body is read, and nothing is tried again.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use orch_leaf::{CALL_TTL, STREAM_HEADER, SignError, Signing, sign_call};
use orch_ports::{ForwardAnswer, ForwardBody, ForwardError, ForwardRequest, ModelForwarder};
use reqwest::header::{ACCEPT, CONTENT_TYPE};

use crate::{
    BuildError, PROJECT_PLEDGE, PROMPT_BINDING, PROMPT_USER_SIGNATURE, base_of, retry_after,
    sensitive,
};

/// A [`ModelForwarder`] to OpenAI-compatible endpoints, one per name.
#[derive(Clone)]
pub struct OpenAiForwarder {
    http: reqwest::Client,
    /// `{base}/chat/completions` of each endpoint.
    urls: Arc<BTreeMap<String, String>>,
    signing: Option<Signing>,
}

impl fmt::Debug for OpenAiForwarder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.urls.keys().map(|name| (name, "<redacted address>")))
            .finish()
    }
}

impl OpenAiForwarder {
    /// Builds the forwarder over `endpoints` (name and base URL, as
    /// [`OpenAiConfig::base_url`](crate::OpenAiConfig)). `connect` bounds the time to connect; the
    /// caller bounds the rest. Every call is signed with the leaf of `signing`; with `None`, or while
    /// the leaf is not valid, nothing is sent.
    ///
    /// # Errors
    /// [`BuildError`] for a base URL that is not `http(s)` or a TLS backend that fails to start.
    pub fn new(
        endpoints: impl IntoIterator<Item = (String, String)>,
        connect: Duration,
        signing: Option<Signing>,
    ) -> Result<Self, BuildError> {
        let mut urls = BTreeMap::new();
        for (name, base_url) in endpoints {
            let url = format!("{}/chat/completions", base_of(&name, &base_url)?);
            urls.insert(name, url);
        }
        // Err means a provider is already installed, which is what we want.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let http = reqwest::Client::builder()
            .connect_timeout(connect)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()
            .map_err(|e| BuildError::Http {
                endpoint: "model relay".to_owned(),
                source: e.without_url().into(),
            })?;
        Ok(OpenAiForwarder {
            http,
            urls: Arc::new(urls),
            signing,
        })
    }
}

/// What a transport failure says, without the URL.
fn unreachable(err: reqwest::Error) -> ForwardError {
    let connect = err.is_connect();
    let source = Some(err.without_url().into());
    if connect {
        ForwardError::Unreachable {
            detail: "could not connect to the model",
            source,
        }
    } else {
        ForwardError::Broken { source }
    }
}

/// The chunks of `response` as they come. Dropping the stream drops the connection.
fn body_of(response: reqwest::Response) -> ForwardBody {
    futures::stream::try_unfold(response, |mut response| async move {
        let chunk = response.chunk().await.map_err(unreachable)?;
        Ok(chunk.map(|chunk| (chunk, response)))
    })
    .boxed()
}

impl ModelForwarder for OpenAiForwarder {
    async fn forward(&self, request: ForwardRequest) -> Result<ForwardAnswer, ForwardError> {
        let url = self
            .urls
            .get(&request.endpoint)
            .ok_or(ForwardError::NotConfigured)?;
        let (envelope, binding, pledge) = request
            .signed_prompt
            .as_ref()
            .and_then(|signed| {
                Some((
                    &signed.envelope,
                    signed.binding.as_ref()?,
                    signed.pledge.as_deref(),
                ))
            })
            .ok_or(ForwardError::NotSigned)?;
        // text a header cannot hold is no signed prompt
        let envelope = sensitive(envelope.as_str()).map_err(|_| ForwardError::NotSigned)?;
        let binding = sensitive(binding.as_str()).map_err(|_| ForwardError::NotSigned)?;
        let pledge = pledge
            .map(sensitive)
            .transpose()
            .map_err(|_| ForwardError::NotSigned)?;
        let signing = self.signing.as_ref().ok_or(ForwardError::CannotSign)?;
        let call = sign_call(
            signing,
            CALL_TTL,
            "POST",
            url,
            "application/json",
            &request.body,
        )
        .await
        .map_err(|error| match error {
            SignError::NoLeaf(_) | SignError::BadUrl | SignError::Codec(_) => {
                ForwardError::CannotSign
            }
        })?;
        let accept = if request.stream {
            "text/event-stream"
        } else {
            "application/json"
        };
        let mut post = self
            .http
            .post(url)
            .header(CONTENT_TYPE, call.media_type)
            .header(ACCEPT, accept)
            .header(PROMPT_USER_SIGNATURE, envelope)
            .header(PROMPT_BINDING, binding);
        if let Some(pledge) = pledge {
            post = post.header(PROJECT_PLEDGE, pledge);
        }
        if let Some(head) = call.stream_header {
            post = post.header(STREAM_HEADER, head);
        }
        let response = post.body(call.body).send().await.map_err(unreachable)?;
        let status = response.status();
        if status.is_redirection() {
            return Err(ForwardError::Redirected);
        }
        Ok(ForwardAnswer {
            status: status.as_u16(),
            content_type: response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned),
            retry_after: retry_after(response.headers()),
            body: body_of(response),
        })
    }
}
