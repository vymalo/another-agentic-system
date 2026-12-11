//! The models this process asks (ADR 0005, ADR 0009, ADR 0035, ADR 0123): the OpenAI-compatible Responses endpoints
//! the configuration names (`models.endpoints`), or none. A composition detail of the binary: the
//! application sees only the `ChatModel` port, and names the endpoint of each request.

use anyhow::Context as _;
use orch_leaf::Signing;
use orch_model_openai::{OpenAiChat, OpenAiConfig};
use orch_ports::{ChatModel, ChatRequest, ModelError, NoModel};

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
    /// The model `settings` name: one client per endpoint, or none when no task is on. Every call is signed with the
    /// leaf of `signing` (ADR 0126); with none, a task is asked of nobody and says so at start.
    pub fn build(settings: &ModelsSettings, signing: Option<Signing>) -> anyhow::Result<Self> {
        if settings.tasks.is_empty() {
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
}
