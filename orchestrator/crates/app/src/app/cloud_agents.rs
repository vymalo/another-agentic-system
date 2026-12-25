//! The three procedures of a person's own cloud agents, and the two of decision 11, as methods of the
//! application (ADR 0131): the HTTP handlers call these and nothing else. See
//! [`CloudAgentService`] for the rules.

use orch_core::{CloudAgentForm, CloudAgentSkill};
use orch_ports::{Clock, IdGen, Ports, Principal};

use super::App;
use crate::cloud_agents::{
    CloudAgentDraw, CloudAgentOfferView, CloudAgentRefusal, CloudAgentService, CloudAgentView,
    ToolBindings,
};
use crate::error::AppError;
use crate::skill_marketplace::{SkillMarketplace, SkillMarketplacePage};

impl<P: Ports> App<P> {
    /// Whether the deployment offers cloud agents (`cloudAgents` is configured).
    pub fn cloud_agents_enabled(&self) -> bool {
        self.cfg.cloud_agents.is_some()
    }

    /// One pass of the report of cloud agents with no row ([`CloudAgentAudit`](crate::CloudAgentAudit));
    /// nothing where this process has none. It waits `pause` between two people.
    pub async fn audit_cloud_agents(&self, pause: std::time::Duration) {
        if let Some(audit) = &self.cfg.cloud_agent_audit {
            audit.pass(|| self.ports.clock().now(), pause).await;
        }
    }

    /// Whether this process has a report of cloud agents with no row to run.
    pub fn has_cloud_agent_audit(&self) -> bool {
        self.cfg.cloud_agent_audit.is_some()
    }

    /// `cloud_agents_without_row`: what the last pass of this process counted; `None` when it cannot say
    /// or this process runs no report.
    pub fn cloud_agents_without_row(&self) -> Option<u64> {
        self.cfg.cloud_agent_audit.as_ref()?.count()
    }

    fn cloud_agent_service(&self) -> Result<&CloudAgentService, AppError> {
        self.cfg
            .cloud_agents
            .as_ref()
            .ok_or_else(|| CloudAgentRefusal::Off.into())
    }

    /// `createCloudAgent`: makes an agent of `who` from `form` on the platform, answering at once with
    /// the agent `Starting` (ADR 0131). Any signed-in person may; no role is needed.
    ///
    /// `stamp` is the edge's tier header of this request, when the edge authenticated it.
    ///
    /// # Errors
    /// [`CloudAgentRefusal`] inside [`AppError::CloudAgent`], and the store's failures.
    pub async fn create_cloud_agent(
        &self,
        who: &Principal,
        stamp: Option<&str>,
        form: &CloudAgentForm,
    ) -> Result<CloudAgentView, AppError> {
        let service = self.cloud_agent_service()?;
        let draw = CloudAgentDraw {
            now: self.ports().clock().now(),
            entropy: self.ports().ids().new_token_bytes(),
        };
        service.create(who, stamp, form, draw).await
    }

    /// `listMyCloudAgents`: the caller's own agents, with the platform's state of each.
    ///
    /// # Errors
    /// As [`create_cloud_agent`](Self::create_cloud_agent).
    pub async fn list_my_cloud_agents(
        &self,
        who: &Principal,
    ) -> Result<Vec<CloudAgentView>, AppError> {
        self.cloud_agent_service()?.list(who).await
    }

    /// `updateCloudAgent`: changes the caller's agent `id` to `form` (ADR 0131, decision 11).
    ///
    /// # Errors
    /// As [`CloudAgentService::update`], and [`CloudAgentRefusal::Off`] with no section.
    pub async fn update_cloud_agent(
        &self,
        who: &Principal,
        id: &str,
        form: &CloudAgentForm,
    ) -> Result<CloudAgentView, AppError> {
        self.cloud_agent_service()?.update(who, id, form).await
    }

    /// `getCloudAgentOffer`: what the deployment offers a form.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::Off`] with no section.
    pub fn cloud_agent_offer(&self) -> Result<CloudAgentOfferView, AppError> {
        Ok(self.cloud_agent_service()?.offer())
    }

    /// `getCloudAgentOffer` for `owner`: what the deployment offers a form, and after the platform's models
    /// the `own.` models of the person's ready model keys.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::Off`] with no section, and the store's failures.
    pub async fn cloud_agent_offer_for(
        &self,
        owner: &orch_core::UserId,
    ) -> Result<CloudAgentOfferView, AppError> {
        self.cloud_agent_service()?.offer_for(owner).await
    }

    /// What the agent `agent` reads on each tool server that has one address per agent
    /// (`toolServers[].personStamp`, `toolServers[].signing.perAgent`), and who made the agent. Empty for an agent that is no cloud agent of the
    /// deployment's, and with no `cloudAgents` section.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn tool_bindings(
        &self,
        agent: &orch_core::AgentId,
    ) -> Result<ToolBindings, AppError> {
        match &self.cfg.cloud_agents {
            Some(service) => service.tool_bindings(agent.as_str()).await,
            None => Ok(ToolBindings::default()),
        }
    }

    /// `deleteCloudAgent`: deletes the caller's agent `id`. Another person's id is
    /// [`CloudAgentRefusal::NotFound`].
    ///
    /// # Errors
    /// As [`create_cloud_agent`](Self::create_cloud_agent).
    pub async fn delete_cloud_agent(&self, who: &Principal, id: &str) -> Result<(), AppError> {
        self.cloud_agent_service()?.delete(who, id).await
    }

    fn skill_marketplace(&self) -> Result<&SkillMarketplace, AppError> {
        self.cfg
            .skill_marketplace
            .as_ref()
            .ok_or_else(|| CloudAgentRefusal::MarketplaceOff.into())
    }

    /// `listSkillMarketplace`: the skills of the catalogue that match `query`, `limit` of them from
    /// `offset`. Any signed-in person may read it, so the caller is not asked for.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::MarketplaceOff`] with no catalogue.
    pub fn list_skill_marketplace(
        &self,
        query: Option<&str>,
        limit: Option<usize>,
        offset: usize,
    ) -> Result<SkillMarketplacePage, AppError> {
        Ok(self.skill_marketplace()?.list(query, limit, offset))
    }

    /// `getSkillMarketplaceItem`: the skill of `id`, as a Kombi holds it.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::MarketplaceOff`] with no catalogue, and
    /// [`CloudAgentRefusal::MarketplaceItemNotFound`] for an id it does not hold.
    pub fn get_skill_marketplace_item(&self, id: &str) -> Result<&CloudAgentSkill, AppError> {
        self.skill_marketplace()?
            .get(id)
            .ok_or_else(|| CloudAgentRefusal::MarketplaceItemNotFound.into())
    }
}
