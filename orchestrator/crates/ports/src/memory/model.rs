//! A scripted model: answers a test says it will give, in order, and remembers what it was asked.

use orch_cell::Cell;
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use orch_core::TokenCounts;

use crate::{ChatAnswer, ChatModel, ChatRequest, ModelError, TranscribeRequest};

/// What the scripted model does with the next question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelStep {
    /// Answer with this text.
    Answer(String),
    /// Answer with this text and say the call spent these tokens.
    Counted(String, TokenCounts),
    /// Fail as an unreachable endpoint does (transient).
    Unreachable,
    /// Fail as a rate limited one does.
    RateLimited,
    /// Fail as one that refuses the request for good does.
    Reject,
    /// Fail as one that refuses the credential does.
    Unauthenticated,
    /// Fail as one that says the person's signed prompt is too old does.
    PromptExpired,
    /// Fail as one that refuses the person's signed prompt does.
    PromptInvalid,
    /// Fail as one that answers something unreadable does.
    Nonsense,
    /// Never answer (the caller's timeout is what ends the question).
    Hang,
}

#[derive(Debug)]
struct Inner {
    /// The endpoints the model holds; `None` holds every name (a test that does not care).
    endpoints: Option<BTreeSet<String>>,
    steps: VecDeque<ModelStep>,
    /// What to do when the script has run out.
    otherwise: ModelStep,
    calls: Vec<ChatRequest>,
    /// What to do with the next transcription: `Answer` is the transcript. Out of steps: not configured.
    transcripts: VecDeque<ModelStep>,
    transcriptions: Vec<TranscribeRequest>,
}

/// The in-memory [`ChatModel`]. Cheap to clone: clones share the script and the record, so a
/// test keeps one to script and read while the application holds another.
#[derive(Debug, Clone)]
pub struct ScriptedModel {
    inner: Arc<Cell<Inner>>,
}

impl Default for ScriptedModel {
    /// A model with no script, which says `NONE` (it has no topic to give) to every question.
    fn default() -> Self {
        ScriptedModel::new(ModelStep::Answer("NONE".to_owned()))
    }
}

impl ScriptedModel {
    /// A model that does `otherwise` once its script has run out.
    pub fn new(otherwise: ModelStep) -> Self {
        ScriptedModel {
            inner: Arc::new(Cell::new(Inner {
                endpoints: None,
                steps: VecDeque::new(),
                otherwise,
                calls: Vec::new(),
                transcripts: VecDeque::new(),
                transcriptions: Vec::new(),
            })),
        }
    }

    /// A model that holds only the endpoints `names`, as the real one holds those of the
    /// configuration: a question for any other is [`ModelError::NotConfigured`] and is not
    /// recorded. Without this it holds every name.
    #[must_use]
    pub fn with_endpoints<'a>(self, names: impl IntoIterator<Item = &'a str>) -> Self {
        self.inner
            .with(|state| state.endpoints = Some(names.into_iter().map(str::to_owned).collect()));
        self
    }

    /// The next question gets `step` (after the ones already scripted).
    pub fn then(&self, step: ModelStep) -> &Self {
        self.inner.with(|state| state.steps.push_back(step));
        self
    }

    /// The next question is answered with `text`.
    pub fn then_answer(&self, text: &str) -> &Self {
        self.then(ModelStep::Answer(text.to_owned()))
    }

    /// The next question is answered with `text`, and the answer says the call spent `input`
    /// tokens in and `output` out.
    pub fn then_answer_spending(&self, text: &str, input: u64, output: u64) -> &Self {
        self.then(ModelStep::Counted(
            text.to_owned(),
            TokenCounts {
                input_tokens: input,
                output_tokens: output,
                total_tokens: input + output,
                ..TokenCounts::default()
            },
        ))
    }

    /// The next transcription is answered with `text`.
    pub fn then_transcript(&self, text: &str) -> &Self {
        self.then_transcription(ModelStep::Answer(text.to_owned()))
    }

    /// The next transcription gets `step` (`Answer` is the transcript; the rest fail as they do for
    /// a question). With none scripted a transcription is [`ModelError::NotConfigured`].
    pub fn then_transcription(&self, step: ModelStep) -> &Self {
        self.inner.with(|state| state.transcripts.push_back(step));
        self
    }

    /// Every transcription the model was asked for, oldest first.
    pub fn transcriptions(&self) -> Vec<TranscribeRequest> {
        self.inner.with(|state| state.transcriptions.clone())
    }

    /// Every question the model was asked, oldest first.
    pub fn calls(&self) -> Vec<ChatRequest> {
        self.inner.with(|state| state.calls.clone())
    }
}

impl ChatModel for ScriptedModel {
    async fn complete(&self, request: &ChatRequest) -> Result<String, ModelError> {
        self.answer(request).await.map(|answer| answer.text)
    }

    async fn answer(&self, request: &ChatRequest) -> Result<ChatAnswer, ModelError> {
        let step = self.inner.with(|inner| {
            if inner
                .endpoints
                .as_ref()
                .is_some_and(|held| !held.contains(&request.endpoint))
            {
                return Err(ModelError::NotConfigured);
            }
            inner.calls.push(request.clone());
            Ok(inner
                .steps
                .pop_front()
                .unwrap_or_else(|| inner.otherwise.clone()))
        })?;
        match step {
            ModelStep::Answer(text) => Ok(ChatAnswer::without_tokens(text)),
            ModelStep::Counted(text, tokens) => Ok(ChatAnswer {
                text,
                tokens: Some(tokens),
            }),
            ModelStep::Unreachable => Err(ModelError::unreachable("scripted outage")),
            ModelStep::RateLimited => Err(ModelError::RateLimited {
                retry_after: Some(Duration::from_secs(1)),
            }),
            ModelStep::Reject => Err(ModelError::Rejected("scripted refusal".to_owned())),
            ModelStep::Unauthenticated => Err(ModelError::Unauthenticated),
            ModelStep::PromptExpired => Err(ModelError::PromptExpired),
            ModelStep::PromptInvalid => Err(ModelError::PromptInvalid),
            ModelStep::Nonsense => Err(ModelError::protocol("scripted nonsense")),
            ModelStep::Hang => std::future::pending().await,
        }
    }

    async fn transcribe(&self, request: &TranscribeRequest) -> Result<String, ModelError> {
        let step = self.inner.with(|inner| {
            if inner
                .endpoints
                .as_ref()
                .is_some_and(|held| !held.contains(&request.endpoint))
            {
                return Err(ModelError::NotConfigured);
            }
            inner.transcriptions.push(request.clone());
            inner
                .transcripts
                .pop_front()
                .ok_or(ModelError::NotConfigured)
        })?;
        match step {
            ModelStep::Answer(text) | ModelStep::Counted(text, _) => Ok(text),
            ModelStep::Unreachable => Err(ModelError::unreachable("scripted outage")),
            ModelStep::RateLimited => Err(ModelError::RateLimited {
                retry_after: Some(Duration::from_secs(1)),
            }),
            ModelStep::Reject => Err(ModelError::Rejected("scripted refusal".to_owned())),
            ModelStep::Unauthenticated => Err(ModelError::Unauthenticated),
            ModelStep::PromptExpired => Err(ModelError::PromptExpired),
            ModelStep::PromptInvalid => Err(ModelError::PromptInvalid),
            ModelStep::Nonsense => Err(ModelError::protocol("scripted nonsense")),
            ModelStep::Hang => std::future::pending().await,
        }
    }
}
