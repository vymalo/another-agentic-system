//! A person's own cloud agents, in the composition root (ADR 0131, ADR 0009): the one place that knows which
//! adapters stand behind the three ports of the service and that chooses them from the configuration.
//! **Off unless `cloudAgents` is configured**: nothing is built, and every procedure answers
//! `cloud_agents_off`.
//!
//! | Port | Adapter |
//! |---|---|
//! | `CloudAgentStore` (the rows, the lock of one person's writes) | [`PgCloudAgents`](orch_store_postgres::PgCloudAgents), on the thread store's pool |
//! | `CloudAgents` (the platform) | `PlatformProvisioner` (`orch-provisioner-platform`), built with the folder form and the models of `cloudAgents` |
//! | `TierSource` (which tier a person is on) | [`StampTier`](orch_ports::StampTier), the edge's stamp |
//!
//! **Which roles build it.** Only a process that serves routes (`all`, `control-plane`): the procedures are the
//! control plane's, and a worker builds nothing for them.

use std::collections::{BTreeMap, BTreeSet};

use adam_host::Role;
#[cfg(not(feature = "provisioner-platform"))]
use orch_core::{AccountId, CloudAgentForm, CloudAgentId};
use orch_core::{CloudAgentKind, CloudAgentOffer, Tier, TierLimits};
use orch_ports::StampTier;
#[cfg(not(feature = "provisioner-platform"))]
use orch_ports::{AgentOwner, CloudAgentRecord, CloudAgents, CloudAgentsError};

/// What `cloudAgents` (and the `toolServers` it names) say, in the terms of this process: present only when the
/// section is. Its `Debug` shows ids and numbers, never a form.
#[derive(Debug, Clone)]
pub struct CloudAgentsSettings {
    /// The kinds, models and tool servers a form may name.
    pub offer: CloudAgentOffer,
    /// `cloudAgents.skills.library`: whether people have a library of skills (ADR 0140).
    pub skill_library: bool,
    /// The label of each model, by id.
    pub model_labels: BTreeMap<String, String>,
    /// The name of each tool server, by id.
    pub tool_server_names: BTreeMap<String, String>,
    /// `cloudAgents.limit`, resolved: `None` sends no limit and the platform's own setting applies.
    pub limits: Option<TierLimits>,
    /// The header of the edge's stamp that carries the tier (`cloudAgents.limit.tierHeader`): the seam the
    /// authenticator that copies the stamp into the `Principal` reads.
    #[allow(dead_code)]
    pub tier_header: Option<String>,
    /// `cloudAgents.forms.folder`: the platform's form of a folder agent, to which the person's text is
    /// merged. `None` when the section names no folder form.
    #[cfg_attr(not(feature = "provisioner-platform"), allow(dead_code))]
    pub folder_form: Option<serde_json::Value>,
    /// `cloudAgents.models`, as the platform wants them: the id, the endpoint and the alias.
    #[cfg_attr(not(feature = "provisioner-platform"), allow(dead_code))]
    pub platform_models: Vec<(String, String, String)>,
}

impl CloudAgentsSettings {
    /// The settings of a valid file, or `None` when `cloudAgents` is absent.
    ///
    /// The file's rules have checked the shapes, so an error here is not a path a valid file takes: it is
    /// refused, never ignored.
    ///
    /// # Errors
    /// The words for the operator, naming the key.
    pub fn from_file(valid: &orch_config::Validated) -> Result<Option<Self>, String> {
        let Some(section) = valid.config.cloud_agents.as_ref() else {
            return Ok(None);
        };
        let kinds: BTreeSet<CloudAgentKind> = section
            .forms
            .keys()
            .map(|kind| match kind {
                orch_config::CloudAgentKindName::Folder => CloudAgentKind::Folder,
                orch_config::CloudAgentKindName::Coder => CloudAgentKind::Coder,
            })
            .collect();
        let offer = CloudAgentOffer {
            kinds,
            models: section.models.iter().map(|m| m.id.clone()).collect(),
            tool_servers: section.tool_servers.iter().cloned().collect(),
            per_agent_tool_servers: valid
                .config
                .tool_servers
                .iter()
                .filter(|server| server.per_agent() && section.tool_servers.contains(&server.id))
                .map(|server| server.id.clone())
                .collect(),
            skills: {
                let mut limits = orch_core::SkillLimits::default();
                if let Some(skills) = &section.skills {
                    if let Some(n) = skills.max_skill_bytes {
                        limits.max_skill_bytes = n as usize;
                    }
                    if let Some(n) = skills.max_total_bytes {
                        limits.max_total_bytes = n as usize;
                    }
                }
                limits
            },
        };
        let tool_server_names = valid
            .config
            .tool_servers
            .iter()
            .filter(|server| section.tool_servers.contains(&server.id))
            .map(|server| (server.id.clone(), server.name.trim().to_owned()))
            .collect();
        let (limits, tier_header) = match &section.limit {
            None => (None, None),
            Some(limit) => {
                let mut table = BTreeMap::new();
                for (tier, n) in &limit.tiers {
                    let tier = Tier::parse(tier)
                        .map_err(|e| format!("cloudAgents.limit.tiers.{tier}: {e}"))?;
                    table.insert(tier, *n);
                }
                let limits = TierLimits::new(table, limit.unknown)
                    .map_err(|e| format!("cloudAgents.limit: {e}"))?;
                (Some(limits), Some(limit.tier_header.clone()))
            }
        };
        Ok(Some(CloudAgentsSettings {
            offer,
            skill_library: section.skills.as_ref().is_some_and(|s| s.library),
            model_labels: section
                .models
                .iter()
                .map(|m| (m.id.clone(), m.label.clone()))
                .collect(),
            tool_server_names,
            limits,
            tier_header,
            folder_form: section
                .forms
                .get(&orch_config::CloudAgentKindName::Folder)
                .map(|form| serde_json::Value::Object(form.clone())),
            platform_models: section
                .models
                .iter()
                .map(|m| (m.id.clone(), m.endpoint.clone(), m.model.clone()))
                .collect(),
        }))
    }
}

/// The platform's cloud agents in a build without the platform adapter (the Cargo feature
/// `provisioner-platform`): every call is the platform being unavailable. A file that has `cloudAgents`
/// needs `provisioner`, which such a build refuses, so this is not reached in a deployment.
#[cfg(not(feature = "provisioner-platform"))]
#[derive(Debug, Clone, Copy)]
pub struct Unwired;

#[cfg(not(feature = "provisioner-platform"))]
fn unwired() -> CloudAgentsError {
    CloudAgentsError::unavailable(
        "this build has no platform adapter (feature provisioner-platform)",
    )
}

#[cfg(not(feature = "provisioner-platform"))]
impl CloudAgents for Unwired {
    async fn create(
        &self,
        _: &AgentOwner,
        _: &AccountId,
        _: &CloudAgentId,
        _: &CloudAgentForm,
        _: Option<u32>,
    ) -> Result<CloudAgentRecord, CloudAgentsError> {
        Err(unwired())
    }

    async fn list(&self, _: &AgentOwner) -> Result<Vec<CloudAgentRecord>, CloudAgentsError> {
        Err(unwired())
    }

    async fn update(
        &self,
        _: &AgentOwner,
        _: &AccountId,
        _: &CloudAgentId,
        _: &CloudAgentForm,
    ) -> Result<CloudAgentRecord, CloudAgentsError> {
        Err(unwired())
    }

    async fn delete(&self, _: &AgentOwner, _: &CloudAgentId) -> Result<(), CloudAgentsError> {
        Err(unwired())
    }
}

/// The report of cloud agents on the platform with no row here, or `None` when the section is absent or
/// this process runs no sweeps. It asks the platform through the adapter the procedures use, with the
/// same credential, and only lists. A build with no platform adapter has nothing to ask.
pub fn audit_for_role(
    role: Role,
    settings: Option<&CloudAgentsSettings>,
    provisioner: Option<&crate::provisioner::ProvisionerSettings>,
    store: &orch_store_postgres::PgStore,
) -> Result<Option<orch_app::CloudAgentAudit>, crate::config::ConfigError> {
    let (Some(settings), Role::All | Role::Worker) = (settings, role) else {
        return Ok(None);
    };
    #[cfg(feature = "provisioner-platform")]
    {
        let provisioner = provisioner.ok_or(crate::config::ConfigError::Invalid {
            var: "cloudAgents",
            reason: "needs the provisioner section".to_owned(),
        })?;
        let platform = crate::provisioner::build_with_cloud_agents(provisioner, Some(settings))?;
        let rows = orch_store_postgres::PgCloudAgents::from_pool(store.pool().clone());
        Ok(Some(orch_app::CloudAgentAudit::new(rows, platform)))
    }
    #[cfg(not(feature = "provisioner-platform"))]
    {
        let _ = (settings, provisioner, store);
        Ok(None)
    }
}

/// The service for `settings`, or `None` when the section is absent or this process serves no routes.
pub fn build_for_role(
    role: Role,
    settings: Option<&CloudAgentsSettings>,
    provisioner: Option<&crate::provisioner::ProvisionerSettings>,
    store: &orch_store_postgres::PgStore,
    own_models: Option<orch_app::ModelKeyService>,
) -> Result<Option<orch_app::CloudAgentService>, crate::config::ConfigError> {
    let Some(settings) = settings else {
        return Ok(None);
    };
    if !role.runs_control_plane() {
        tracing::info!(
            role = %role,
            "cloudAgents is configured, and this process serves no routes: the control plane serves them, \
             so it builds nothing for them"
        );
        return Ok(None);
    }
    let mut service_settings =
        orch_app::CloudAgentSettings::new(settings.offer.clone(), settings.limits.clone());
    service_settings.model_labels = settings.model_labels.clone();
    service_settings.tool_server_names = settings.tool_server_names.clone();
    // a form may name a person's own model when the deployment offers own keys (ADR 0137)
    service_settings.own_models = own_models;
    tracing::info!(
        kinds = settings.offer.kinds.len(),
        models = settings.offer.models.len(),
        tool_servers = settings.offer.tool_servers.len(),
        limited = settings.limits.is_some(),
        "people may make cloud agents of their own (cloudAgents)"
    );
    let rows = orch_store_postgres::PgCloudAgents::from_pool(store.pool().clone());
    #[cfg(feature = "provisioner-platform")]
    {
        // The platform adapter the configuration selects: the same adapter as the provisioner, built
        // with the folder form and the models of `cloudAgents`.
        let provisioner = provisioner.ok_or(crate::config::ConfigError::Invalid {
            var: "cloudAgents",
            reason: "needs the provisioner section".to_owned(),
        })?;
        let platform = crate::provisioner::build_with_cloud_agents(provisioner, Some(settings))?;
        Ok(Some(orch_app::CloudAgentService::new(
            rows,
            platform,
            StampTier,
            service_settings,
        )))
    }
    #[cfg(not(feature = "provisioner-platform"))]
    {
        let _ = provisioner;
        Ok(Some(orch_app::CloudAgentService::new(
            rows,
            Unwired,
            StampTier,
            service_settings,
        )))
    }
}
