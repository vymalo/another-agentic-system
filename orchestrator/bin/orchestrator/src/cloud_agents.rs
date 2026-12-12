//! A person's own cloud agents, in the composition root (ADR 0131, ADR 0009): the one place that knows which
//! adapters stand behind the three ports of the service and that chooses them from the configuration.
//! **Off unless `cloudAgents` is configured**: nothing is built, and every procedure answers
//! `cloud_agents_off`.
//!
//! | Port | Adapter |
//! |---|---|
//! | `CloudAgentStore` (the rows, the lock of one person's writes) | [`PgCloudAgents`](orch_store_postgres::PgCloudAgents), on the thread store's pool |
//! | `CloudAgents` (the platform) | [`platform`], **the seam**: see below |
//! | `TierSource` (which tier a person is on) | [`StampTier`](orch_ports::StampTier), the edge's stamp |
//!
//! **The platform seam.** [`platform`] is the only place that names the platform's adapter. It answers
//! [`Unwired`] today: every call that needs the platform fails as unavailable (a create is a 503 and leaves no
//! row; a list of a person with no rows answers without asking). The platform adapter
//! (`impl CloudAgents for` the platform provisioner, `orch-provisioner-platform`) replaces the body of
//! [`platform`] with one line, and nothing else in this file changes.
//!
//! **Which roles build it.** Only a process that serves routes (`all`, `control-plane`): the procedures are the
//! control plane's, and a worker builds nothing for them.

use std::collections::{BTreeMap, BTreeSet};

use adam_host::Role;
use orch_core::{
    AccountId, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentOffer, Tier, TierLimits,
};
use orch_ports::{AgentOwner, CloudAgentRecord, CloudAgents, CloudAgentsError, StampTier};

/// What `cloudAgents` (and the `toolServers` it names) say, in the terms of this process: present only when the
/// section is. Its `Debug` shows ids and numbers, never a form.
#[derive(Debug, Clone)]
pub struct CloudAgentsSettings {
    /// The kinds, models and tool servers a form may name.
    pub offer: CloudAgentOffer,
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
            model_labels: section
                .models
                .iter()
                .map(|m| (m.id.clone(), m.label.clone()))
                .collect(),
            tool_server_names,
            limits,
            tier_header,
        }))
    }
}

/// The platform's cloud agents, before its adapter is wired: every call is the platform being unavailable.
#[derive(Debug, Clone, Copy)]
pub struct Unwired;

fn unwired() -> CloudAgentsError {
    CloudAgentsError::unavailable(
        "the platform adapter for cloud agents is not wired into this build",
    )
}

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
        _: &CloudAgentId,
        _: &CloudAgentForm,
    ) -> Result<CloudAgentRecord, CloudAgentsError> {
        Err(unwired())
    }

    async fn delete(&self, _: &AgentOwner, _: &CloudAgentId) -> Result<(), CloudAgentsError> {
        Err(unwired())
    }
}

/// **The seam**: the platform adapter the configuration selects. It is [`Unwired`] until
/// `orch-provisioner-platform` implements [`CloudAgents`]; then this function builds that adapter from
/// `provisioner` and `cloudAgents.forms`, and the rest of this file is unchanged.
fn platform(_settings: &CloudAgentsSettings) -> Unwired {
    Unwired
}

/// The service for `settings`, or `None` when the section is absent or this process serves no routes.
pub fn build_for_role(
    role: Role,
    settings: Option<&CloudAgentsSettings>,
    store: &orch_store_postgres::PgStore,
) -> Option<orch_app::CloudAgentService> {
    let settings = settings?;
    if !role.runs_control_plane() {
        tracing::info!(
            role = %role,
            "cloudAgents is configured, and this process serves no routes: the control plane serves them, \
             so it builds nothing for them"
        );
        return None;
    }
    let mut service_settings =
        orch_app::CloudAgentSettings::new(settings.offer.clone(), settings.limits.clone());
    service_settings.model_labels = settings.model_labels.clone();
    service_settings.tool_server_names = settings.tool_server_names.clone();
    tracing::info!(
        kinds = settings.offer.kinds.len(),
        models = settings.offer.models.len(),
        tool_servers = settings.offer.tool_servers.len(),
        limited = settings.limits.is_some(),
        "people may make cloud agents of their own (cloudAgents)"
    );
    Some(orch_app::CloudAgentService::new(
        orch_store_postgres::PgCloudAgents::from_pool(store.pool().clone()),
        platform(settings),
        StampTier,
        service_settings,
    ))
}
