//! The port of the model relay (`model-relay/v1`, ADR 0063): an agent's model call, sent on to a
//! named endpoint as it is and answered as a stream of bytes.
//!
//! It is another kind of work than [`ChatModel`](crate::ChatModel): nothing of the call is read or
//! made here, and the answer is passed on while it is made. What the call may be, which model serves
//! it, the time it may take and what it cost are the relay's to decide; an adapter only carries it.

use std::fmt;
use std::future::Future;
use std::time::Duration;

use bytes::Bytes;
use futures::stream::BoxStream;
use orch_core::{BoxError, Classify, ErrorClass, SignedPrompt};

/// One chat completion to send on.
#[derive(Clone, PartialEq)]
pub struct ForwardRequest {
    /// The endpoint to send it to: its name in the configuration (`models.endpoints.<name>`). An
    /// adapter that holds none of this name answers [`ForwardError::NotConfigured`].
    pub endpoint: String,
    /// The JSON body of `POST {base}/chat/completions`, sent as it is.
    pub body: Bytes,
    /// Whether the call asked for a stream: what the `Accept` of the request says.
    pub stream: bool,
    /// The person's signed prompt of the message the agent works on (ADR 0123): what the endpoint
    /// bills the call to. A call without a whole one is not sent ([`ForwardError::NotSigned`]).
    pub signed_prompt: Option<SignedPrompt>,
}

impl fmt::Debug for ForwardRequest {
    /// The endpoint and the size of the body: never its text, never the signed prompt.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ForwardRequest")
            .field("endpoint", &self.endpoint)
            .field("body_bytes", &self.body.len())
            .field("stream", &self.stream)
            .finish_non_exhaustive()
    }
}

/// The body of an answer: its chunks as they come. Dropping it hangs up on the endpoint.
pub type ForwardBody = BoxStream<'static, Result<Bytes, ForwardError>>;

/// What the endpoint answered: its status whatever it is, the two headers the relay passes on, and
/// the body, not read yet.
pub struct ForwardAnswer {
    /// The HTTP status: never a redirect ([`ForwardError::Redirected`]).
    pub status: u16,
    /// `Content-Type`, when it is text.
    pub content_type: Option<String>,
    /// `Retry-After` in seconds, at most an hour.
    pub retry_after: Option<Duration>,
    /// The body.
    pub body: ForwardBody,
}

impl fmt::Debug for ForwardAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ForwardAnswer")
            .field("status", &self.status)
            .field("content_type", &self.content_type)
            .field("retry_after", &self.retry_after)
            .finish_non_exhaustive()
    }
}

/// Why a call has no answer. None shows the address of an endpoint, a body or a signed prompt.
#[derive(Debug, thiserror::Error)]
pub enum ForwardError {
    /// The adapter holds no endpoint of this name. Nothing was sent.
    #[error("no model endpoint of this name is configured")]
    NotConfigured,
    /// The call carries no signed prompt with its binding. Nothing was sent.
    #[error("the call carries no signed prompt")]
    NotSigned,
    /// This process cannot sign the call (no valid leaf). Nothing was sent.
    #[error("the call cannot be signed by this process")]
    CannotSign,
    /// The endpoint answered with a redirect, which is never followed.
    #[error("the model endpoint redirected: configure its final URL")]
    Redirected,
    /// The connection broke after the call may have reached the endpoint, which may have worked on it.
    #[error("the connection to the model broke")]
    Broken {
        /// The cause, without the address.
        #[source]
        source: Option<BoxError>,
    },
    /// The endpoint cannot be reached. Nothing was sent.
    #[error("{detail}")]
    Unreachable {
        /// What happened, in words.
        detail: &'static str,
        /// The cause, without the address.
        #[source]
        source: Option<BoxError>,
    },
}

impl Classify for ForwardError {
    fn class(&self) -> ErrorClass {
        match self {
            ForwardError::NotConfigured => ErrorClass::Unsupported,
            ForwardError::NotSigned | ForwardError::Redirected => ErrorClass::Invalid,
            ForwardError::CannotSign
            | ForwardError::Broken { .. }
            | ForwardError::Unreachable { .. } => ErrorClass::Transient,
        }
    }
}

/// Sends a model call on and gives back what the endpoint answers.
///
/// An implementation retries nothing, follows no redirect, reads and changes nothing of the body,
/// and sends no header of its caller. It bounds the time to connect; every other time is the
/// caller's, who drops the future or the body to end the call. The testkit
/// (`model_forwarder_conformance!`) says all of it.
pub trait ModelForwarder: Send + Sync + 'static {
    /// Sends `request` and returns once the endpoint's status and headers are there.
    ///
    /// # Errors
    /// [`ForwardError`] when there is no answer; a refusal by the endpoint **is** an answer.
    fn forward(
        &self,
        request: ForwardRequest,
    ) -> impl Future<Output = Result<ForwardAnswer, ForwardError>> + Send;
}

impl<T: ModelForwarder> ModelForwarder for std::sync::Arc<T> {
    async fn forward(&self, request: ForwardRequest) -> Result<ForwardAnswer, ForwardError> {
        T::forward(self, request).await
    }
}
