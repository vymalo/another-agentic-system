//! The webhook routes and their secrets; the values a typed file path hands to the load.

use std::net::SocketAddr;
#[cfg(feature = "surface-webhook")]
use std::time::Duration;

use orch_app::{PublicConfig, SharingSettings, ToolServerInfo};
use orch_ports::ToolServerEndpoint;
#[cfg(feature = "surface-webhook")]
use orch_surface_webhook::{GenericConfig, GithubConfig, Secrets};
#[cfg(feature = "surface-webhook")]
use secrecy::SecretString;

use crate::artifacts::ArtifactSettings;
use crate::provisioner::ProvisionerSettings;
use crate::user_tools::UserToolsSettings;

use super::auth::AuthSettings;
#[cfg(feature = "surface-webhook")]
use super::defaults::DEFAULT_WEBHOOK_MAX_SKEW_SECS;
#[cfg(feature = "surface-webhook")]
use super::error::ConfigError;
use super::models::ModelsSettings;
use super::settings::{AgentTlsFiles, AgentVerifySettings, InternalSettings};
#[cfg(feature = "surface-webhook")]
use super::surface::Surface;
#[cfg(feature = "surface-webhook")]
use super::values::number;

/// The secrets of a webhook route as they arrive: one string of one or two comma-separated
/// secrets (the variable), or the secrets already separated (the configuration file, where a
/// secret may contain a comma).
#[cfg(feature = "surface-webhook")]
pub(super) enum WebhookSecrets {
    Joined(String),
    Separate(Vec<String>),
}

#[cfg(feature = "surface-webhook")]
impl WebhookSecrets {
    pub(super) fn parse(self) -> Result<Secrets, orch_surface_webhook::SecretsError> {
        match self {
            WebhookSecrets::Joined(raw) => Secrets::parse(&raw),
            WebhookSecrets::Separate(all) => Secrets::new(all.into_iter().map(SecretString::from)),
        }
    }
}

/// `chat.parts` as [`Resolved`] holds it: its default is the file's default (on, ADR 0128), so a configuration loaded from
/// variables alone takes parts exactly as one loaded from a file that does not name the setting.
#[derive(Clone, Copy, Debug)]
pub(super) struct ChatParts(pub(super) bool);

impl Default for ChatParts {
    fn default() -> Self {
        Self(orch_config::Chat::default().parts)
    }
}

/// What the typed file path hands to [`Config::load_with`] beside [`Args`]: the values that
/// cannot go through a string without being read again (a secret that has a comma in it).
#[derive(Default)]
pub(super) struct Resolved {
    /// `artifacts`, read as the file said it (it has no variable).
    pub(super) artifacts: Option<ArtifactSettings>,
    /// `userToolServers` and the keys of `secrets`, when the feature is enabled (no variable).
    pub(super) user_tools: Option<UserToolsSettings>,
    /// `links` (ADR 0064): the GitHub App a person links their account through, with the keys of
    /// `secrets` that seal the tokens (no variable).
    pub(super) links: Option<crate::links::LinksSettings>,
    /// `push` (ADR 0077): the key of the address digests and the VAPID identity, with the keys of `secrets`
    /// that seal the addresses (no variable).
    pub(super) push: Option<crate::push::PushSettings>,
    /// `account.erase` (ADR 0098): how long the counts of an erased account are kept, with the key of the
    /// pseudonym read from the variable the file names (no variable of its own).
    pub(super) account_erase: Option<orch_app::AccountEraseSettings>,
    /// `signup` (issue #295), as the file said it (it has no variable).
    pub(super) signup: Option<orch_config::Signup>,
    /// `signup.hook` (issue #295) with its secret read: the URL, the signing secret and the timeout.
    pub(super) signup_hook: Option<orch_signup_hook::HookSettings>,
    /// `killSwitch` (issue #295), as the file said it (it has no variable).
    pub(super) kill_switch: Option<orch_config::KillSwitch>,
    /// `memory` (ADR 0091), as the file said it (it has no variable).
    pub(super) memory: Option<orch_config::PersonMemory>,
    /// `limits` (issue #282), as the file said it (it has no variable).
    pub(super) limits: Option<orch_config::Limits>,
    /// `cloudAgents`, read as the file said it (it has no variable).
    pub(super) cloud_agents: Option<crate::cloud_agents::CloudAgentsSettings>,
    /// `ownKeys` (ADR 0137), read as the file said it (it has no variable).
    pub(super) own_keys: Option<crate::model_keys::OwnKeysSettings>,
    /// `modelRelay` (ADR 0063), read as the file said it (it has no variable).
    pub(super) model_relay: Option<orch_config::ModelRelay>,
    /// `marketplace` (the skills catalogue), as the file said it (it has no variable).
    pub(super) marketplace: Option<orch_config::Marketplace>,
    /// `projects` (ADR 0139), as the file said it (it has no variable).
    pub(super) projects: Option<crate::project_payer::ProjectsSettings>,
    /// `provisioner`, read as the file said it (it has no variable).
    pub(super) provisioner: Option<ProvisionerSettings>,
    /// `webhooks.githubApps` (ADR 0136), read as the file said it (it has no variable).
    #[cfg(feature = "surface-webhook-github-apps")]
    pub(super) github_apps: Option<crate::github_apps::GithubAppsSettings>,
    #[cfg(feature = "provisioner-dac-plane")]
    pub(super) dac_plane_provisioner: Option<crate::provisioner_dac_plane::Settings>,
    /// `auth.mode` and `auth.jwt`: keys that have no variable, so no string to go through.
    pub(super) auth: AuthSettings,
    /// `models.endpoints` and `tasks`, read: they replace what the legacy variables make.
    pub(super) models: Option<ModelsSettings>,
    /// `leaf` (ADR 0126), read as the file said it (it has no variable).
    pub(super) leaf: orch_leaf::LeafConfig,
    /// `ui`, for `GET /api/config`.
    pub(super) public: Option<PublicConfig>,
    /// `usage` (ADR 0065): the retention of the usage ledger and its price table.
    pub(super) usage: orch_app::UsageSettings,
    /// `retention.threads.days`.
    pub(super) thread_retention_days: u32,
    /// `retention.*` other than `threads` (ADR 0094).
    pub(super) retention: orch_app::RetentionSettings,
    /// `sharing` (ADR 0040), built from the file; disabled without the section.
    pub(super) sharing: SharingSettings,
    /// `person` (ADR 0064): the issuer of the assertion and the rule of what each agent is told.
    pub(super) person: Option<super::person::PersonSettings>,
    /// `sharing.rateLimit`.
    pub(super) public_limits: orch_api::PublicLimits,
    /// `sharing.rateLimit.backend`.
    pub(super) public_limit_backend: super::person::RateLimitStoreSettings,
    /// `server.cors.allowedOrigins`.
    pub(super) cors_allowed_origins: Vec<String>,
    /// `server.minClientVersion`.
    pub(super) min_client_version: Option<String>,
    /// `server.publicOrigin`.
    pub(super) public_origin: Option<String>,
    /// `server.basePath`, as a prefix: empty for the root.
    pub(super) route_prefix: String,
    /// `chat.parts`: on unless the file says not, whichever way the configuration was loaded.
    pub(super) chat_parts: ChatParts,
    /// `approvals.enabled` (ADR 0135): off unless the file says so (it has no variable).
    pub(super) approvals: bool,
    /// `catalog` (ADR 0117).
    pub(super) catalog: Option<orch_config::Catalog>,
    /// `server.history`.
    pub(super) history: orch_app::HistorySettings,
    /// `teams` (ADR 0074): what a hand-off waits for.
    pub(super) teams: orch_app::TeamSettings,
    /// `server.internal` (ADR 0084 decision 5): the listener, its tokens and the agents' read.
    pub(super) internal: Option<InternalSettings>,
    /// `server.agentListener.listen` (ADR 0122).
    pub(super) agent_listen: Option<SocketAddr>,
    /// `server.agentListener.tls`.
    pub(super) agent_tls: Option<AgentTlsFiles>,
    /// `server.agentListener.verify`.
    pub(super) agent_verify: Option<AgentVerifySettings>,
    /// `dispatcher.order` (ADR 0066).
    pub(super) dispatcher_order: orch_ports::ClaimOrder,
    /// `toolServers`, the public part of each server.
    pub(super) tool_servers: Vec<ToolServerInfo>,
    /// `toolServers`, the URL and the credentials of each, for the relay.
    pub(super) tool_endpoints: Vec<ToolServerEndpoint>,
    /// `webhooks.generic.secrets`, separated.
    #[cfg(feature = "surface-webhook")]
    pub(super) webhook_generic: Option<Vec<String>>,
    /// `webhooks.github.secrets`, separated.
    #[cfg(feature = "surface-webhook")]
    pub(super) webhook_github: Option<Vec<String>>,
}

/// The generic webhook route's settings (`WEBHOOK_GENERIC_*`). The secrets are required exactly
/// when the route is to be mounted (`mounted`: `webhook-generic` is in `ORCH_SURFACES` and this
/// role serves HTTP routes), so a worker that shares the environment of a control plane does not
/// need the secret; a value that is set is checked either way.
#[cfg(feature = "surface-webhook")]
pub(super) fn webhook_generic(
    secrets: Option<WebhookSecrets>,
    max_skew_secs: Option<String>,
    mounted: bool,
) -> Result<Option<GenericConfig>, ConfigError> {
    const VAR: &str = "WEBHOOK_GENERIC_SECRETS";
    let max_skew = number(
        max_skew_secs,
        "WEBHOOK_GENERIC_MAX_SKEW_SECS",
        DEFAULT_WEBHOOK_MAX_SKEW_SECS,
        1,
    )?;
    let secrets = match secrets {
        Some(raw) => Some(raw.parse().map_err(|e| ConfigError::Invalid {
            var: VAR,
            reason: e.to_string(),
        })?),
        None if mounted => {
            return Err(ConfigError::MissingForSurface {
                var: VAR,
                surface: Surface::WebhookGeneric.name(),
            });
        }
        None => None,
    };
    Ok(secrets.map(|secrets| GenericConfig {
        max_skew: Duration::from_secs(max_skew),
        ..GenericConfig::new(secrets)
    }))
}

/// The GitHub webhook route's settings (`WEBHOOK_GITHUB_SECRETS`), required exactly when the route
/// is to be mounted, like [`webhook_generic`].
#[cfg(feature = "surface-webhook")]
pub(super) fn webhook_github(
    secrets: Option<WebhookSecrets>,
    max_age_secs: Option<String>,
    mounted: bool,
) -> Result<Option<GithubConfig>, ConfigError> {
    const VAR: &str = "WEBHOOK_GITHUB_SECRETS";
    let max_age = number(
        max_age_secs,
        "WEBHOOK_GITHUB_MAX_AGE_SECS",
        orch_surface_webhook::github::DEFAULT_MAX_AGE_SECS,
        1,
    )?;
    match secrets {
        Some(raw) => raw
            .parse()
            .map(|secrets| {
                Some(GithubConfig {
                    max_age: Duration::from_secs(max_age),
                    ..GithubConfig::new(secrets)
                })
            })
            .map_err(|e| ConfigError::Invalid {
                var: VAR,
                reason: e.to_string(),
            }),
        None if mounted => Err(ConfigError::MissingForSurface {
            var: VAR,
            surface: Surface::WebhookGithub.name(),
        }),
        None => Ok(None),
    }
}
