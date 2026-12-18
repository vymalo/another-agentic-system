//! The model port: one question to a language model and its answer (ADR 0005, ADR 0009).
//!
//! The orchestrator's own use of a model is small: the utility tasks of ADR 0035, the title of a
//! thread and its description, each written from the conversation (`orch_core::task_prompt`). It is
//! not an agent, it has no tools and no memory, and it speaks the one protocol every model endpoint
//! speaks (an OpenAI-compatible Responses call, ADR 0005, ADR 0123). A request names the **endpoint** it is
//! for, by the name the configuration gives it, so one deployment can ask several providers. The
//! port is what the dispatcher calls, so a deployment without a model (`NoModel`) and a test with a
//! scripted one (`memory::ScriptedModel`) are the same code path.

use std::future::Future;
use std::time::Duration;

use orch_core::{BoxError, Classify, ErrorClass, TokenCounts};

/// One question: the endpoint to ask, the model to ask there, the instruction (`system`), the
/// text to work on (`user`) and how long an answer may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRequest {
    /// The endpoint to ask: its name in the configuration (`models.endpoints.<name>`), never an
    /// implementation type (ADR 0009). A model that holds no endpoint of this name answers
    /// [`ModelError::NotConfigured`].
    pub endpoint: String,
    /// The model's name at the endpoint (a deployment's choice, never a secret).
    pub model: String,
    /// What the model is told to do.
    pub system: String,
    /// What it is told it about. Untrusted data, fenced by whoever wrote it.
    pub user: String,
    /// Most tokens of answer.
    pub max_tokens: u32,
    /// The person's signed prompt of the message the call summarises (ADR 0123): the envelope and
    /// its binding, which the endpoint checks and bills against. A call with none is not made:
    /// the caller skips it. The orchestrator holds no key and no bearer for this call; the
    /// workload signature is the signer's, added on the way out.
    pub signed_prompt: Option<orch_core::SignedPrompt>,
}

/// What a transcription asks for (`POST {base}/audio/transcriptions`, the OpenAI shape): a speech
/// model is asked for the words of a short recording, and each call is billed.
#[derive(Clone, PartialEq, Eq)]
pub struct TranscribeRequest {
    /// The endpoint to ask: its name in the configuration (`models.endpoints.<name>`).
    pub endpoint: String,
    /// The speech model's name at the endpoint.
    pub model: String,
    /// The recording as a WAV file (16-bit PCM). The gateway reads WAV only.
    pub wav: Vec<u8>,
    /// The person's signed prompt of the message the call serves, as for [`ChatRequest`]. A call
    /// with none is not made.
    pub signed_prompt: Option<orch_core::SignedPrompt>,
    /// How long the call may take, upload included. `None`: the endpoint's own timeout. A long
    /// recording takes longer than a chat call, so the caller sets its own.
    pub timeout: Option<std::time::Duration>,
}

impl std::fmt::Debug for TranscribeRequest {
    /// The endpoint and the model, and the size of the recording: never its bytes, never the
    /// signed prompt.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TranscribeRequest")
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .field("wav_bytes", &self.wav.len())
            .finish_non_exhaustive()
    }
}

/// The model's answer: its text and, when the endpoint said, the tokens the call spent.
///
/// The tokens are what the endpoint reported for this one call, checked (`total_tokens` is the sum
/// of the others, no count past 2^53 - 1); an endpoint that said none, or said numbers that do not
/// pass, leaves them `None`, and the answer is still the answer. They feed the person's usage
/// (ADR 0065, amended 2026-12-12): a count the endpoint did not give is never made up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatAnswer {
    /// The text of the model's first answer.
    pub text: String,
    /// The tokens the call spent, when the endpoint said.
    pub tokens: Option<TokenCounts>,
}

impl ChatAnswer {
    /// An answer whose tokens are not known.
    pub fn without_tokens(text: String) -> Self {
        ChatAnswer { text, tokens: None }
    }
}

/// The model's answer, as text.
///
/// An implementation never stores anything, never retries (the caller decides, by
/// [`Classify::class`]) and never puts the endpoint's credential into an error.
pub trait ChatModel: Send + Sync + 'static {
    /// Asks the model and returns the text of its first answer.
    ///
    /// # Errors
    /// [`ModelError`]; its class says whether asking again can help.
    fn complete(
        &self,
        request: &ChatRequest,
    ) -> impl Future<Output = Result<String, ModelError>> + Send;

    /// Asks the model as [`complete`](Self::complete) does and returns its text with the tokens the
    /// call spent, when the endpoint said. The default is `complete` with no tokens: an adapter that
    /// reads them overrides it, and `complete` is then its text.
    ///
    /// # Errors
    /// [`ModelError`], as `complete`.
    fn answer(
        &self,
        request: &ChatRequest,
    ) -> impl Future<Output = Result<ChatAnswer, ModelError>> + Send {
        async move { self.complete(request).await.map(ChatAnswer::without_tokens) }
    }

    /// Asks the speech model for the words of a recording. The default holds no such endpoint:
    /// [`ModelError::NotConfigured`]; an adapter that reaches a gateway overrides it. Nothing is
    /// stored and nothing is retried here, as for [`complete`](Self::complete).
    ///
    /// # Errors
    /// [`ModelError`]; its class says whether asking again can help.
    fn transcribe(
        &self,
        request: &TranscribeRequest,
    ) -> impl Future<Output = Result<String, ModelError>> + Send {
        async move {
            let _ = request;
            Err(ModelError::NotConfigured)
        }
    }
}

/// Why a model did not answer.
///
/// `Unreachable` and `Protocol` describe this side; the transport error is their `source` (adapters
/// box theirs: ADR 0009) and may hold URLs, so it never reaches the chat log. None of them ever
/// holds the credential. `Rejected` carries the peer's own message.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ModelError {
    /// Could not reach the model (connection, timeout, 5xx). Retryable.
    #[error("model unreachable: {detail}")]
    Unreachable {
        /// What was attempted, without URLs or secrets.
        detail: String,
        /// The transport error.
        #[source]
        source: Option<BoxError>,
    },
    /// The endpoint asked the orchestrator to slow down (429).
    #[error("model rate limited the request")]
    RateLimited {
        /// How long the peer asked to wait, when it said.
        retry_after: Option<Duration>,
    },
    /// The endpoint refused the request for good (an unknown model, a request it cannot read).
    #[error("model rejected the request: {0}")]
    Rejected(String),
    /// The endpoint refused the credential, or wants one it was not given.
    #[error("model refused the credentials")]
    Unauthenticated,
    /// The endpoint answered something that is not a Responses answer. Retryable (bounded).
    #[error("model protocol error: {detail}")]
    Protocol {
        /// What was unexpected, without URLs or secrets.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
    /// The endpoint says the person's signed prompt is too old (`403 prompt_expired`). Nothing can
    /// be done until the person's next signed message: the caller skips the call, without a log.
    #[error("the person's signed prompt has expired")]
    PromptExpired,
    /// The endpoint refused the person's signed prompt (`403 prompt_signature_invalid`). The
    /// caller skips the call and warns, never with the value.
    #[error("the person's signed prompt was refused")]
    PromptInvalid,
    /// This deployment has no model to ask ([`NoModel`]), or none at the endpoint the request
    /// names.
    #[error("no model is configured")]
    NotConfigured,
}

impl ModelError {
    /// The model could not be reached.
    pub fn unreachable(detail: impl Into<String>) -> Self {
        ModelError::Unreachable {
            detail: detail.into(),
            source: None,
        }
    }

    /// The model answered something unexpected.
    pub fn protocol(detail: impl Into<String>) -> Self {
        ModelError::Protocol {
            detail: detail.into(),
            source: None,
        }
    }

    /// Keeps `source` as the cause of an `Unreachable` or `Protocol` error; the other variants
    /// have no source and are returned unchanged.
    #[must_use]
    pub fn with_source(self, source: impl Into<BoxError>) -> Self {
        match self {
            ModelError::Unreachable { detail, .. } => ModelError::Unreachable {
                detail,
                source: Some(source.into()),
            },
            ModelError::Protocol { detail, .. } => ModelError::Protocol {
                detail,
                source: Some(source.into()),
            },
            other @ (ModelError::RateLimited { .. }
            | ModelError::Rejected(_)
            | ModelError::Unauthenticated
            | ModelError::PromptExpired
            | ModelError::PromptInvalid
            | ModelError::NotConfigured) => other,
        }
    }
}

impl Classify for ModelError {
    fn class(&self) -> ErrorClass {
        match self {
            ModelError::Unreachable { .. } | ModelError::Protocol { .. } => ErrorClass::Transient,
            ModelError::RateLimited { .. } => ErrorClass::RateLimited,
            ModelError::Rejected(_) => ErrorClass::Invalid,
            ModelError::Unauthenticated => ErrorClass::Unauthenticated,
            ModelError::PromptExpired => ErrorClass::Rejected,
            ModelError::PromptInvalid => ErrorClass::Invalid,
            ModelError::NotConfigured => ErrorClass::Unsupported,
        }
    }

    fn retry_after(&self) -> Option<Duration> {
        match self {
            ModelError::RateLimited { retry_after } => *retry_after,
            ModelError::Unreachable { .. }
            | ModelError::Rejected(_)
            | ModelError::Unauthenticated
            | ModelError::PromptExpired
            | ModelError::PromptInvalid
            | ModelError::Protocol { .. }
            | ModelError::NotConfigured => None,
        }
    }
}

/// The model of a deployment that has none: every question is [`ModelError::NotConfigured`].
#[derive(Debug, Clone, Copy, Default)]
pub struct NoModel;

impl ChatModel for NoModel {
    async fn complete(&self, _request: &ChatRequest) -> Result<String, ModelError> {
        Err(ModelError::NotConfigured)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_has_the_class_that_says_what_to_do() {
        let cases: [(ModelError, ErrorClass); 8] = [
            (ModelError::unreachable("down"), ErrorClass::Transient),
            (ModelError::protocol("not json"), ErrorClass::Transient),
            (
                ModelError::RateLimited {
                    retry_after: Some(Duration::from_secs(3)),
                },
                ErrorClass::RateLimited,
            ),
            (
                ModelError::Rejected("no such model".into()),
                ErrorClass::Invalid,
            ),
            (ModelError::Unauthenticated, ErrorClass::Unauthenticated),
            (ModelError::PromptExpired, ErrorClass::Rejected),
            (ModelError::PromptInvalid, ErrorClass::Invalid),
            (ModelError::NotConfigured, ErrorClass::Unsupported),
        ];
        for (err, class) in cases {
            assert_eq!(err.class(), class, "{err}");
        }
        assert!(ModelError::unreachable("x").is_retryable());
        assert!(!ModelError::Rejected("x".into()).is_retryable());
        assert_eq!(
            ModelError::RateLimited {
                retry_after: Some(Duration::from_secs(3))
            }
            .retry_after(),
            Some(Duration::from_secs(3))
        );
    }

    #[tokio::test]
    async fn no_model_is_not_configured() {
        let request = ChatRequest {
            endpoint: "default".into(),
            model: "m".into(),
            system: "s".into(),
            user: "u".into(),
            max_tokens: 10,
            signed_prompt: None,
        };
        let answer = NoModel.complete(&request).await;
        assert!(
            matches!(answer, Err(ModelError::NotConfigured)),
            "{answer:?}"
        );
    }
}
