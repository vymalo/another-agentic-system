//! A person's own model keys, in the composition root (ADR 0137, ADR 0009): the one place that knows which adapters
//! stand behind the three ports of the service and that chooses them from the configuration. **Off unless `ownKeys`
//! is configured**: nothing is built, and every procedure answers `model_keys_off`. It does not depend on
//! `cloudAgents`: a person's own chats use the key whether or not Kombis are on.
//!
//! | Port | Adapter |
//! |---|---|
//! | `ModelKeyStore` (the rows, the lock of one person's changes) | [`PgModelKeys`](orch_store_postgres::PgModelKeys), on the thread store's pool |
//! | `ModelKeyVault` (write only) | [`OpenBaoModelKeys`](orch_model_keys_openbao::OpenBaoModelKeys) |
//! | `ModelKeyGateway` | [`HttpModelKeyGateway`](orch_model_keys_gateway::HttpModelKeyGateway), signed with the orchestrator's own leaf |
//!
//! **Which roles build it.** Only a process that serves routes (`all`, `control-plane`).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use adam_host::Role;
use orch_app::{ModelKeyService, ModelKeySettings};
use orch_core::ProviderId;
use orch_leaf::Signing;
use orch_model_keys_gateway::{GatewayConfig, HttpModelKeyGateway};
use orch_model_keys_openbao::{BaoAuth, OpenBaoModelKeys, OpenBaoModelKeysConfig};

use crate::config::ConfigError;

/// Where a pod's service-account token is projected.
const DEFAULT_TOKEN_FILE: &str = "/var/run/secrets/kubernetes.io/serviceaccount/token";

/// What `ownKeys` says, in the terms of this process: the section of a valid file and the certificates it names, read.
/// It holds no key and no token. Its `Debug` shows addresses and names.
#[derive(Clone)]
pub struct OwnKeysSettings {
    /// The section.
    pub section: orch_config::OwnKeys,
    /// The PEM text of the certificates the vault is checked against.
    pub vault_ca: Option<String>,
    /// The PEM text of the certificates the gateway is checked against.
    pub gateway_ca: Option<String>,
}

impl std::fmt::Debug for OwnKeysSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwnKeysSettings")
            .field("providers", &self.section.providers)
            .field("vault", &self.section.vault.address)
            .field("gateway", &self.section.gateway.url)
            .finish_non_exhaustive()
    }
}

impl OwnKeysSettings {
    /// The settings of a valid file, or `None` when `ownKeys` is absent.
    pub fn from_file(valid: &orch_config::Validated) -> Option<Self> {
        let section = valid.config.own_keys.clone()?;
        Some(OwnKeysSettings {
            section,
            vault_ca: valid
                .secrets
                .own_keys_vault_ca
                .as_ref()
                .map(|ca| ca.expose().to_owned()),
            gateway_ca: valid
                .secrets
                .own_keys_gateway_ca
                .as_ref()
                .map(|ca| ca.expose().to_owned()),
        })
    }
}

fn invalid(reason: &str) -> ConfigError {
    ConfigError::Invalid {
        var: "ownKeys",
        reason: reason.to_owned(),
    }
}

/// The service for `settings`, or `None` when the section is absent or this process serves no routes.
///
/// # Errors
/// A configuration error naming the key, for what the adapters refuse (an address, a name, a certificate) and for a
/// process that holds no leaf to sign with.
pub fn build_for_role(
    role: Role,
    settings: Option<&OwnKeysSettings>,
    store: &orch_store_postgres::PgStore,
    signing: Option<Signing>,
) -> Result<Option<ModelKeyService>, ConfigError> {
    let Some(settings) = settings else {
        return Ok(None);
    };
    if !role.runs_control_plane() {
        tracing::info!(
            role = %role,
            "ownKeys is configured, and this process serves no routes: the control plane serves them, so it builds \
             nothing for them"
        );
        return Ok(None);
    }
    let section = &settings.section;
    let signing = signing.ok_or_else(|| {
        invalid("needs the orchestrator's own leaf (leaf.source): every call to the model gateway is signed with it")
    })?;
    let providers = section
        .providers
        .iter()
        .map(|p| ProviderId::parse(p))
        .collect::<Result<BTreeSet<_>, _>>()
        .map_err(|_| invalid("providers: a name is not a provider name"))?;
    let vault = OpenBaoModelKeys::new(OpenBaoModelKeysConfig {
        address: section.vault.address.clone(),
        mount: section.vault.mount.clone(),
        path_prefix: section.vault.path_prefix.clone(),
        auth: BaoAuth::Kubernetes {
            role: section.vault.auth_role.clone(),
            mount: section.vault.kubernetes_mount.clone(),
            token_file: PathBuf::from(
                section
                    .vault
                    .service_account_token_file
                    .as_deref()
                    .unwrap_or(DEFAULT_TOKEN_FILE),
            ),
        },
        ca_pem: settings.vault_ca.clone(),
        timeout: Duration::from_secs(u64::from(section.vault.timeout_secs.unwrap_or(10))),
        allow_insecure: section.allow_insecure,
    })
    .map_err(|e| invalid(&format!("vault: {e}")))?;
    let audience = match &section.gateway.audience {
        Some(audience) => audience.clone(),
        None => {
            let url = url::Url::parse(section.gateway.url.trim())
                .map_err(|_| invalid("gateway.url: not a URL"))?;
            url.origin().ascii_serialization()
        }
    };
    let gateway = HttpModelKeyGateway::new(
        &GatewayConfig {
            base_url: section.gateway.url.clone(),
            audience,
            ca_pem: settings.gateway_ca.clone(),
        },
        Some(signing),
    )
    .map_err(|e| invalid(&format!("gateway: {e}")))?;
    let mut service_settings = ModelKeySettings::new(providers);
    if let Some(n) = section.offers_per_hour {
        service_settings.offers_per_hour = n;
    }
    if let Some(n) = section.lock_wait_secs {
        service_settings.lock_wait = Duration::from_secs(u64::from(n));
    }
    tracing::info!(
        providers = section.providers.len(),
        "people may keep their own model keys (ownKeys)"
    );
    Ok(Some(ModelKeyService::new(
        orch_store_postgres::PgModelKeys::from_pool(store.pool().clone()),
        vault,
        gateway,
        service_settings,
    )))
}
