//! The settings of the orchestrator's own model calls, the utility tasks (ADR 0035).
//!
//! `AppConfig::tasks` maps each [`TaskKind`] to the [`TaskSettings`] it runs with. A task that is
//! absent is off: the application writes no outbox row for it and no model is ever asked. The
//! settings are what the configuration file says, validated before they get here (an endpoint that
//! exists, a guidance that is not empty), plus the bound of one try, which is the endpoint's
//! timeout. The core's prompt parts that no configuration can remove are not settings.

use std::time::Duration;

use orch_core::{DEFAULT_DESCRIPTION_CHARS, DEFAULT_MIN_NEW_MESSAGES, LanguageRule, TaskKind};

/// How one task asks its model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSettings {
    /// The endpoint to ask: a name of `models.endpoints`, which the model port resolves.
    pub endpoint: String,
    /// The model's name at that endpoint.
    pub model: String,
    /// The guidance that replaces the core's own (what to write and in what style), read from the
    /// configuration once; `None` is the core's guidance.
    pub guidance: Option<String>,
    /// Most tokens of answer.
    pub max_tokens: u32,
    /// The language rule.
    pub language: LanguageRule,
    /// The longest one try may take, whatever the adapter does: the endpoint's timeout.
    pub timeout: Duration,
    /// Description only: where a description is cut, at a word.
    pub max_chars: usize,
    /// Description only: how many messages the conversation has to have grown by since the last
    /// description before a new one is asked for.
    pub min_new_messages: u32,
}

impl TaskSettings {
    /// The settings of `kind` at `endpoint` with `model`, and the defaults of ADR 0035 for the
    /// rest: the core's guidance, 32 tokens for a title, 160 for a description and 200 for
    /// suggestions, the person's language, a 20 second timeout, 300 characters and 4 new
    /// messages.
    pub fn new(kind: TaskKind, endpoint: impl Into<String>, model: impl Into<String>) -> Self {
        TaskSettings {
            endpoint: endpoint.into(),
            model: model.into(),
            guidance: None,
            max_tokens: match kind {
                TaskKind::Title => 32,
                TaskKind::Description => 160,
                TaskKind::Suggestions => 200,
            },
            language: LanguageRule::Conversation,
            timeout: Duration::from_secs(20),
            max_chars: DEFAULT_DESCRIPTION_CHARS,
            min_new_messages: DEFAULT_MIN_NEW_MESSAGES,
        }
    }

    /// The same with another bound for one try.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

/// How the voice note task asks the model gateway (`tasks.transcription`): a message that carries a
/// voice note is sent to the agent with the person's dictated words beside the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptionSettings {
    /// The switch. `false`: no call is made, and the agent gets the file alone.
    pub enabled: bool,
    /// The endpoint to ask: a name of `models.endpoints`. A model that holds none of this name makes
    /// the call a failure, which the agent is told in a note.
    pub endpoint: String,
    /// The speech model's name at the endpoint.
    pub model: String,
    /// The largest voice note that is transcribed, in bytes.
    pub max_bytes: u64,
    /// The longest voice note that is transcribed, in seconds.
    pub max_seconds: u32,
    /// The longest the call may take, whatever the adapter does: its own bound, not the endpoint's.
    pub timeout: Duration,
}

impl Default for TranscriptionSettings {
    /// On, at the endpoint `default` with `whisper-1`, 10 MiB, two minutes, a 90 second timeout.
    fn default() -> Self {
        TranscriptionSettings {
            enabled: true,
            endpoint: "default".to_owned(),
            model: "whisper-1".to_owned(),
            max_bytes: 10 * 1024 * 1024,
            max_seconds: 120,
            timeout: Duration::from_secs(90),
        }
    }
}

/// The public subset of the configuration, which the web reads from `GET /api/config` (ADR 0034).
/// It is the `ui` section of the file with its effective values; nothing else of the file is ever
/// in it, and no field of it is a secret.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct PublicConfig {
    /// The `ui` section.
    pub ui: UiSettings,
    /// `windows` (ADR 0092 decision 8): **present only when this deployment serves the window
    /// tools**, so a client draws nothing where it is absent. It is the capability of the process,
    /// not a key of the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub windows: Option<WindowsSettings>,
}

/// `windows` of `GET /api/config` (ADR 0092 decision 8, `docs/api/windows-v1.md`): which adapters
/// the deployment's window tools run on. A later slice adds `headless` and `preview`; today the
/// only one is `fake`, which draws made-up frames and touches no network.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct WindowsSettings {
    /// The adapters, by name.
    pub adapters: Vec<String>,
}

/// The `ui` section: what the web is told about how to show things. A key is added here, in the
/// configuration's `ui` type and in the contract together, and never renamed or retyped in
/// `version: 1`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiSettings {
    /// `ui.showDescriptions`: whether the web shows a thread's description (ADR 0035). The API
    /// returns the description either way.
    pub show_descriptions: bool,
    /// `ui.history` (ADR 0059): how the web opens a long thread. **Present only when the process
    /// serves the history route**, which is its presence being the capability: an older
    /// orchestrator, or one without the AG-UI surface, leaves it out and the web replays the log.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history: Option<UiHistory>,
    /// `ui.languages` (ADR 0085): the interface languages this deployment offers — a language, an
    /// optional script and an optional region — which the web draws a picker from. Always there:
    /// [`DEFAULT_LANGUAGES`] when the file names none.
    pub languages: Vec<String>,
}

/// The interface languages a deployment offers when its file names none (ADR 0085): British
/// English, French, Swiss German and Friulian. It mirrors `orch_config`'s default; this crate does
/// not depend on `orch-config`, so the two copies are held equal by the binary's own test.
pub const DEFAULT_LANGUAGES: [&str; 4] = ["en-GB", "fr-FR", "gsw-CH", "fur-IT"];

impl Default for UiSettings {
    fn default() -> Self {
        UiSettings {
            show_descriptions: true,
            history: None,
            languages: DEFAULT_LANGUAGES
                .iter()
                .map(|tag| (*tag).to_owned())
                .collect(),
        }
    }
}

/// `ui.history`: what the web asks for when it opens a thread at its end, and the version of the
/// projection that writes the frames it gets (ADR 0059, `docs/api/history.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiHistory {
    /// The turns the web asks for when it opens a thread.
    pub initial_turns: u32,
    /// The turns of the first older page; each later one asks for more, up to `max_turns`.
    pub page_turns: u32,
    /// The most turns a page holds (`server.history.maxTurns`): the largest `limit` the server accepts,
    /// which the pages that grow stop at.
    pub max_turns: u32,
    /// `PROJECTION_VERSION` of this build: the version of the frames the routes write.
    pub projection: u32,
    /// Whether the web opens a thread from its history.
    pub windowed: bool,
}

impl Default for UiHistory {
    fn default() -> Self {
        UiHistory {
            initial_turns: 12,
            page_turns: 20,
            max_turns: 100,
            projection: 0,
            windowed: true,
        }
    }
}
