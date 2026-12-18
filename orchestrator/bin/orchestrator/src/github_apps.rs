//! The `webhooks.githubApps` section of the configuration, as the composition root uses it (ADR 0136, ADR 0009): what
//! the App webhook route is built from, the registry behind it, and the Kombi an event is for.
//!
//! | Port | Adapter |
//! |---|---|
//! | `GithubAppRegistry` | [`PlatformGithubApps`](orch_github_apps::PlatformGithubApps): the platform's registry (`provisioner`'s URL and credentials), then OpenBao for the App's webhook secrets (read only) |
//! | `GithubDeliveryLedger` | the orchestrator's own Postgres (`PgStore`) |
//! | `GithubTargets` | [`KombiTargets`](orch_github_apps::KombiTargets) |
//!
//! **Which roles build what.** The route is a control plane's (`all`, `control-plane`). The targets are the inbox
//! worker's and are built wherever the section is, so a worker that shares the file routes what a control plane
//! stored.

use std::time::Duration;

use orch_config::Validated;
use orch_surface_webhook::GithubAppsConfig;

/// `webhooks.githubApps`, read and resolved. `Debug` shows no secret: there is none, only references.
#[derive(Clone, Debug)]
pub struct GithubAppsSettings {
    /// What the route is asked to do.
    pub route: GithubAppsConfig,
    /// The prefix a secret path must be under.
    pub secrets_path: String,
    /// OpenBao, where the secrets are read.
    pub openbao: OpenBaoSettings,
    /// The start label, and the prefix of `<label>:<name>`.
    pub label: String,
    /// Where an event of a person's App goes when no label names a Kombi.
    pub default_agent: String,
}

/// OpenBao, as the section names it.
#[derive(Clone, Debug)]
pub struct OpenBaoSettings {
    /// The address.
    pub address: String,
    /// The PEM certificates its certificate is checked against, read.
    pub ca_pem: Option<String>,
    /// The KV v2 mount.
    pub mount: String,
    /// The Kubernetes auth mount.
    pub kubernetes_mount: String,
    /// The role the pod logs in as.
    pub auth_role: String,
    /// The service-account token file.
    pub token_file: String,
}

/// Where a pod's service-account token is projected.
const DEFAULT_TOKEN_FILE: &str = "/var/run/secrets/kubernetes.io/serviceaccount/token";

impl GithubAppsSettings {
    /// The section of a valid file; `None` without it.
    pub fn from_file(valid: &Validated) -> Option<Self> {
        let s = valid.config.webhooks.github_apps.as_ref()?;
        let route = GithubAppsConfig {
            body_limit: usize::try_from(s.body_limit_bytes).unwrap_or(usize::MAX),
            read_timeout: Duration::from_secs(s.read_timeout_secs),
            max_age: Duration::from_secs(s.max_age_secs),
            // Longer than `max_age`, so that an event old enough to be accepted again is old enough to be
            // refused: a day more than GitHub's redelivery window of the file.
            retain: Duration::from_secs(s.max_age_secs.saturating_add(86_400)),
            triggers: s.triggers.iter().map(|t| t.as_str().to_owned()).collect(),
            label: s.label.clone(),
            mention: s.mention,
            limits: orch_ports::GithubLimits {
                starts_per_hour: s.limits.starts_per_hour,
                starts_per_sender_per_hour: s.limits.starts_per_sender_per_hour,
                deliveries_per_hour: s.limits.deliveries_per_hour,
            },
        };
        Some(Self {
            route,
            secrets_path: s.secrets_path.clone(),
            openbao: OpenBaoSettings {
                address: s.openbao.address.clone(),
                ca_pem: valid
                    .secrets
                    .github_apps_openbao_ca
                    .as_ref()
                    .map(|ca| ca.expose().to_owned()),
                mount: s.openbao.mount.clone(),
                kubernetes_mount: s.openbao.kubernetes_mount.clone(),
                auth_role: s.openbao.auth_role.clone(),
                token_file: s
                    .openbao
                    .service_account_token_file
                    .clone()
                    .unwrap_or_else(|| DEFAULT_TOKEN_FILE.to_owned()),
            },
            label: s.label.clone(),
            default_agent: s.default_agent.clone(),
        })
    }
}

/// Which Kombi an event is for: the inbox worker's port, built wherever the section is.
#[cfg(feature = "surface-webhook-github-apps")]
pub fn targets(settings: &GithubAppsSettings) -> std::sync::Arc<orch_github_apps::KombiTargets> {
    std::sync::Arc::new(orch_github_apps::KombiTargets::new(
        settings.label.clone(),
        Some(orch_core::AgentId::new(&settings.default_agent)),
    ))
}

/// The routes of `webhook-github-apps`: the registry (the platform's, with OpenBao behind it), the ledger and the
/// route's own settings.
///
/// # Errors
/// A configuration error naming the key, for what the adapters refuse (a URL, a name, a certificate).
#[cfg(feature = "surface-webhook-github-apps")]
pub fn routes<P: orch_ports::Ports>(
    app: &std::sync::Arc<orch_app::App<P>>,
    settings: &GithubAppsSettings,
    provisioner: &crate::provisioner::ProvisionerSettings,
    ledger: std::sync::Arc<dyn orch_ports::GithubDeliveryLedger>,
) -> Result<orch_api::SurfaceRoutes, crate::config::ConfigError> {
    use std::sync::Arc;

    use orch_github_apps::{
        OpenBaoAuth, OpenBaoWebhookConfig, OpenBaoWebhookSecrets, PlatformGithubApps,
        RegistryConfig,
    };

    use crate::config::ConfigError;

    let invalid = |var: &'static str, reason: String| ConfigError::Invalid { var, reason };
    let directory = Arc::new(crate::provisioner::build(provisioner)?);
    let o = &settings.openbao;
    let secrets = OpenBaoWebhookSecrets::new(OpenBaoWebhookConfig {
        address: o.address.clone(),
        mount: o.mount.clone(),
        auth: OpenBaoAuth::Kubernetes {
            role: o.auth_role.clone(),
            mount: o.kubernetes_mount.clone(),
            token_file: o.token_file.clone().into(),
        },
        ca_pem: o.ca_pem.clone(),
        timeout: provisioner.request_timeout,
    })
    .map_err(|e| invalid("webhooks.githubApps.openbao", e.to_string()))?;
    let registry = PlatformGithubApps::new(
        directory,
        Arc::new(secrets),
        RegistryConfig {
            secrets_path: settings.secrets_path.clone(),
            ..RegistryConfig::default()
        },
    );
    tracing::info!(
        label = %settings.label,
        triggers = ?settings.route.triggers,
        "the GitHub App webhook route is built (ADR 0136)"
    );
    Ok(orch_surface_webhook::github_apps::routes(
        Arc::clone(app),
        Arc::new(registry),
        ledger,
        settings.route.clone(),
    ))
}
