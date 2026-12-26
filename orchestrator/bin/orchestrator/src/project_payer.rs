//! Whoever counts a shared project's work for its owner, in the composition root (ADR 0139): the model gateway behind
//! `projects.gateway`. **Off unless that key is configured**: a pledge is then kept unchecked by anybody else, and
//! `getProjectUsage` answers `projects_off`. Every role builds it, and it asks nothing until it is used.

use orch_leaf::Signing;
use orch_model_keys_gateway::{GatewayConfig, HttpProjectPayer};

use crate::config::ConfigError;

/// What `projects` says, in the terms of this process: the section of a valid file and the certificates it names, read.
#[derive(Clone)]
pub struct ProjectsSettings {
    /// The section.
    pub section: orch_config::Projects,
    /// The PEM text of the certificates the gateway is checked against.
    pub gateway_ca: Option<String>,
}

impl std::fmt::Debug for ProjectsSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectsSettings")
            .field("section", &self.section)
            .finish_non_exhaustive()
    }
}

impl ProjectsSettings {
    /// The settings of a valid file, or `None` when `projects` is absent.
    pub fn from_file(valid: &orch_config::Validated) -> Option<Self> {
        let ca = valid.secrets.projects_gateway_ca.as_ref();
        Some(ProjectsSettings {
            section: valid.config.projects.clone()?,
            gateway_ca: ca.map(|ca| ca.expose().to_owned()),
        })
    }
}

/// The payer of `settings`, or `None` when no gateway is configured.
///
/// # Errors
/// A configuration error for what the adapter refuses (an address, a name, a certificate) and for a process that holds no
/// leaf to sign with.
pub fn build(
    settings: Option<&ProjectsSettings>,
    signing: Option<Signing>,
) -> Result<Option<HttpProjectPayer>, ConfigError> {
    let invalid = |reason: String| ConfigError::Invalid {
        var: "projects.gateway",
        reason,
    };
    let Some((settings, gateway)) =
        settings.and_then(|s| s.section.gateway.as_ref().map(|gateway| (s, gateway)))
    else {
        return Ok(None);
    };
    let signing = signing.ok_or_else(|| {
        invalid("needs the orchestrator's own leaf (leaf.source): every call to the model gateway is signed with it".to_owned())
    })?;
    let config = GatewayConfig {
        base_url: gateway.url.clone(),
        audience: gateway.audience.clone(),
        ca_pem: settings.gateway_ca.clone(),
    };
    HttpProjectPayer::new(&config, Some(signing))
        .map(Some)
        .map_err(|error| invalid(error.to_string()))
}
