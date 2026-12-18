//! The models the orchestrator asks itself (ADR 0035): endpoints and the utility tasks that use them.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use orch_app::TaskSettings;
use orch_core::TaskKind;

use super::defaults::DEFAULT_MODEL_TIMEOUT_SECS;
use super::error::ConfigError;
use super::values::number;

/// The models the orchestrator asks itself (ADR 0035): the endpoints it can reach, by name, and
/// the utility tasks that use them. Both are empty when no task is configured, which turns the
/// tasks off.
#[derive(Clone, Default)]
pub struct ModelsSettings {
    /// `models.endpoints`: name to endpoint.
    pub endpoints: BTreeMap<String, EndpointSettings>,
    /// `tasks`: how each task that is on asks its model. Every endpoint it names is in
    /// `endpoints` (the file's rules check it; the legacy variables make the one `default`).
    pub tasks: BTreeMap<TaskKind, TaskSettings>,
    /// `tasks.transcription`: the voice note task, on by default.
    pub transcription: orch_app::TranscriptionSettings,
}

impl fmt::Debug for ModelsSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModelsSettings")
            .field("endpoints", &self.endpoints)
            .field("tasks", &self.tasks)
            .field("transcription", &self.transcription)
            .finish()
    }
}

/// An OpenAI-compatible endpoint.
#[derive(Clone)]
pub struct EndpointSettings {
    /// The endpoint's base URL, `http` or `https`, without a trailing slash.
    pub base_url: String,
    /// The reference `base_url` was read through (`{ env: NAME }`, `{ file: PATH }`), when the
    /// file keeps the URL in a secret store instead of writing it. What is shown of the
    /// endpoint then, in place of the URL.
    pub base_url_ref: Option<orch_config::SecretRef>,
    /// How long one question may take.
    pub timeout: Duration,
    /// The `reasoning.effort` every call to the endpoint names (`models.endpoints.<name>.reasoningEffort`);
    /// `None`: the call names none.
    pub reasoning_effort: Option<orch_config::ReasoningEffort>,
}

impl EndpointSettings {
    /// The URL for a log line or a `Debug`: the one the file writes, or the reference the file
    /// keeps it behind (a deployment that keeps the address in a secret store does not print it).
    pub fn shown_url(&self) -> String {
        match &self.base_url_ref {
            Some(reference) => format!("{reference:?}"),
            None => self.base_url.clone(),
        }
    }
}

impl fmt::Debug for EndpointSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EndpointSettings")
            .field("base_url", &self.shown_url())
            .field("timeout", &self.timeout)
            .field("reasoning_effort", &self.reasoning_effort)
            .finish()
    }
}

/// The models of the legacy variables: none when `ORCH_TITLE_MODEL` is unset (titles are off, and
/// the endpoint variables are not read, but a bad timeout is still refused), else the endpoint
/// named `default` that they make, which is then required, and the title task on it.
pub(super) fn model_settings(
    title_model: Option<String>,
    base_url: Option<String>,
    timeout_secs: Option<String>,
) -> Result<ModelsSettings, ConfigError> {
    let timeout = number(
        timeout_secs,
        "ORCH_MODEL_TIMEOUT_SECS",
        DEFAULT_MODEL_TIMEOUT_SECS,
        1,
    )?;
    let Some(title_model) = title_model else {
        return Ok(ModelsSettings::default());
    };
    let base_url = base_url.ok_or(ConfigError::Missing("ORCH_MODEL_BASE_URL"))?;
    let base_url = base_url.trim_end_matches('/').to_owned();
    let hosted = base_url
        .strip_prefix("http://")
        .or_else(|| base_url.strip_prefix("https://"))
        .is_some_and(|rest| !rest.is_empty());
    if !hosted {
        return Err(ConfigError::Invalid {
            var: "ORCH_MODEL_BASE_URL",
            reason: "expected an http:// or https:// URL, like https://api.openai.com/v1"
                .to_owned(),
        });
    }
    let timeout = Duration::from_secs(timeout);
    Ok(ModelsSettings {
        endpoints: BTreeMap::from([(
            LEGACY_ENDPOINT.to_owned(),
            EndpointSettings {
                base_url,
                base_url_ref: None,
                timeout,
                reasoning_effort: None,
            },
        )]),
        tasks: BTreeMap::from([(
            TaskKind::Title,
            TaskSettings::new(TaskKind::Title, LEGACY_ENDPOINT, title_model).with_timeout(timeout),
        )]),
        // the legacy variables make the endpoint `default`, which the voice note task asks
        transcription: orch_app::TranscriptionSettings {
            timeout,
            ..orch_app::TranscriptionSettings::default()
        },
    })
}

/// The endpoint the legacy `ORCH_MODEL_*` variables make, and that `ORCH_TITLE_MODEL` asks.
pub(super) const LEGACY_ENDPOINT: &str = "default";
