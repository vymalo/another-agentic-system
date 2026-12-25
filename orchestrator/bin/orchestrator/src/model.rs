//! The models this process asks (ADR 0005, ADR 0009, ADR 0035, ADR 0123): the OpenAI-compatible Responses endpoints
//! the configuration names (`models.endpoints`), or none. A composition detail of the binary: the
//! application sees only the `ChatModel` port, and names the endpoint of each request.

use anyhow::Context as _;
use orch_leaf::Signing;
use orch_model_openai::{OpenAiChat, OpenAiConfig};
use orch_ports::{ChatAnswer, ChatModel, ChatRequest, ModelError, NoModel, TranscribeRequest};

use crate::config::{EndpointSettings, ModelsSettings};

/// The one model type of the binary's `PortSet`, so that "tasks on" and "tasks off" are the same
/// build (static dispatch over two variants, not a runtime plugin).
#[derive(Debug, Clone)]
pub enum ConfiguredModel {
    /// No endpoint: every question is `ModelError::NotConfigured`, and the application asks none.
    Off(NoModel),
    /// The configured endpoints.
    OpenAi(OpenAiChat),
}

impl ConfiguredModel {
    /// The model `settings` name: one client per endpoint, or none when no task is on
    /// and no endpoint takes voice notes. Every call is signed with the
    /// leaf of `signing` (ADR 0126); with none, a task is asked of nobody and says so at start.
    pub fn build(settings: &ModelsSettings, signing: Option<Signing>) -> anyhow::Result<Self> {
        // the voice note task is not among `tasks`, and needs a model as they do
        let voice = &settings.transcription;
        let voice = voice.enabled && settings.endpoints.contains_key(&voice.endpoint);
        if settings.tasks.is_empty() && !voice {
            return Ok(ConfiguredModel::Off(NoModel));
        }
        let endpoints = settings.endpoints.iter().map(|(name, endpoint)| {
            // No key and no bearer (ADR 0123, ADR 0126): the endpoint is the model gateway, a call is signed in
            // process with the orchestrator's own leaf, and it carries the person's signed prompt.
            let cfg = OpenAiConfig::new(endpoint.base_url.clone())
                .with_timeout(endpoint.timeout)
                .with_reasoning_effort(endpoint.reasoning_effort.map(|e| e.as_str()));
            (name.clone(), cfg)
        });
        if signing.is_none() {
            tracing::warn!(
                "a task asks a model, but leaf.source is none: no call can be signed, so none is sent \
                 and no title or description is made (ADR 0126)"
            );
        }
        let chat =
            OpenAiChat::new(endpoints, signing).context("cannot build the model endpoints")?;
        for (kind, task) in &settings.tasks {
            let endpoint = settings.endpoints.get(&task.endpoint);
            tracing::info!(
                task = kind.as_str(),
                endpoint = %task.endpoint,
                url = %endpoint.map(EndpointSettings::shown_url).unwrap_or_default(),
                reasoning_effort = endpoint
                    .and_then(|e| e.reasoning_effort)
                    .map_or("the model's own", |e| e.as_str()),
                model = %task.model,
                max_tokens = task.max_tokens,
                guidance = if task.guidance.is_some() { "configured" } else { "the core's" },
                "a model is asked for the {}",
                kind.as_str()
            );
        }
        Ok(ConfiguredModel::OpenAi(chat))
    }
}

impl ChatModel for ConfiguredModel {
    async fn complete(&self, request: &ChatRequest) -> Result<String, ModelError> {
        match self {
            ConfiguredModel::Off(off) => off.complete(request).await,
            ConfiguredModel::OpenAi(chat) => chat.complete(request).await,
        }
    }

    async fn answer(&self, request: &ChatRequest) -> Result<ChatAnswer, ModelError> {
        match self {
            ConfiguredModel::Off(off) => off.answer(request).await,
            ConfiguredModel::OpenAi(chat) => chat.answer(request).await,
        }
    }

    async fn transcribe(&self, request: &TranscribeRequest) -> Result<String, ModelError> {
        match self {
            ConfiguredModel::Off(off) => off.transcribe(request).await,
            ConfiguredModel::OpenAi(chat) => chat.transcribe(request).await,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)] // a test fails by it
mod tests {
    use super::*;

    /// A method with a default that is not forwarded answers `NotConfigured` for every endpoint, and no
    /// recording is ever put into words. This one gets as far as the endpoint, which has nothing to sign with.
    #[tokio::test]
    async fn a_recording_reaches_the_configured_endpoint() {
        let endpoint = OpenAiConfig::new("http://127.0.0.1:9/v1".to_owned());
        let chat = OpenAiChat::new([("gateway".to_owned(), endpoint)], None).unwrap();
        let request = TranscribeRequest {
            endpoint: "gateway".to_owned(),
            model: "speech".to_owned(),
            wav: Vec::new(),
            signed_prompt: None,
            timeout: None,
        };
        let refused = ConfiguredModel::OpenAi(chat).transcribe(&request).await;
        assert!(
            !matches!(refused, Err(ModelError::NotConfigured)),
            "{refused:?}"
        );
        let off = ConfiguredModel::Off(NoModel).transcribe(&request).await;
        assert!(matches!(off, Err(ModelError::NotConfigured)), "{off:?}");
    }

    #[test]
    fn an_endpoint_for_voice_notes_is_a_model_with_no_other_task() {
        let mut settings = ModelsSettings::default();
        let built = |s: &ModelsSettings| ConfiguredModel::build(s, None).unwrap();
        assert!(matches!(built(&settings), ConfiguredModel::Off(_)));
        let endpoint = EndpointSettings {
            base_url: "http://127.0.0.1:9/v1".to_owned(),
            base_url_ref: None,
            timeout: std::time::Duration::from_secs(1),
            reasoning_effort: None,
        };
        let name = settings.transcription.endpoint.clone();
        settings.endpoints.insert(name, endpoint);
        assert!(matches!(built(&settings), ConfiguredModel::OpenAi(_)));
        settings.transcription.enabled = false;
        assert!(matches!(built(&settings), ConfiguredModel::Off(_)));
    }
}
