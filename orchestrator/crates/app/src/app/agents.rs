//! The agents a person can reach: the registry and card reads behind the lists, the visibility checks, and the
//! routes to a person's own provisioned agent (ADR 0045).

use futures::StreamExt;
use orch_core::{
    AgentBuild, AgentId, AgentInfo, AgentTarget, Classify, Input, ThreadId, TierListing, UserId,
    report,
};
use orch_ports::{
    AgentCardInfo, AgentClient, AgentEndpoint, AgentError, AgentListing, AgentRegistry,
    AgentTransport, Ports, RegistryEntry, SourceStatus,
};

use super::{AgentDescription, AgentList, App, CARD_READS_AT_ONCE, denied_agent};
use crate::provisioning::PrivateProvisioning;
use crate::{Access, AppError, Permission, Requester, Resource};

impl<P: Ports> App<P> {
    /// Makes or resumes the person's own agent for a message to `agent` and waits until it is
    /// ready, when the deployment provisions that kind (ANR-806); nothing otherwise.
    ///
    /// **The agent's names are the switch:** the kind is read from the agent's id and its aliases
    /// (ADR 0049), so aliasing any agent to `coder` turns provisioning on for it.
    pub(crate) async fn ensure_own_agent(
        &self,
        user: &UserId,
        agent: &AgentId,
    ) -> Result<Option<AgentId>, AppError> {
        self.ensure_own_agent_on(user, agent, None).await
    }

    /// Wake the backend of a recorded route, or select a backend for a new thread.
    pub(crate) async fn ensure_own_agent_on(
        &self,
        user: &UserId,
        agent: &AgentId,
        recorded: Option<&AgentId>,
    ) -> Result<Option<AgentId>, AppError> {
        // every run of a person on an agent comes through here: a thread made, a message sent, a helper session
        // started, a fork, an import, a hook's run, a schedule's. A Kombi on an own model is its owner's alone.
        self.check_own_model_run(user, agent).await?;
        let names = self.agent_names(agent);
        if let Some(private) = self.private_provisioner_for(user, recorded) {
            if let Some(recorded) = recorded
                && private
                    .backend
                    .own_agent_id(user, &names)
                    .map(|id| private.record(id))
                    .as_ref()
                    != Some(recorded)
            {
                return Ok(None);
            }
            return Ok(private
                .backend
                .ensure(user, &names)
                .await?
                .map(|id| private.record(id)));
        }
        if let Some(backend) = &self.cfg.provisioning
            && !recorded.is_some_and(PrivateProvisioning::is_route)
        {
            return backend.ensure(user, &names).await;
        }
        Ok(None)
    }

    fn private_provisioner_for(
        &self,
        user: &UserId,
        recorded: Option<&AgentId>,
    ) -> Option<&PrivateProvisioning> {
        self.cfg.private_provisioning.as_ref().filter(|p| {
            recorded.map_or_else(|| p.selects(user), |route| p.route_name(route).is_some())
        })
    }

    /// The names an agent answers to: its id and its aliases (ADR 0049). The agent the deployment
    /// calls `coder` may be configured as `adam` with the alias `coder`: any of them says the kind.
    /// Whether the deployment gives each person an agent of their own for `agent` (provisioning),
    /// which the registry's entry for it is not: what such an agent keeps is the person's, and
    /// cannot be reached through the registry's endpoint.
    pub(crate) fn provisioned_per_person(&self, agent: &AgentId) -> bool {
        let names = self.agent_names(agent);
        self.cfg
            .provisioning
            .as_ref()
            .is_some_and(|p| p.kind_of(&names).is_some())
            || self
                .cfg
                .private_provisioning
                .as_ref()
                .is_some_and(|p| p.backend.kind_of(&names).is_some())
    }

    pub(crate) fn agent_names(&self, agent: &AgentId) -> Vec<AgentId> {
        let mut names = vec![agent.clone()];
        names.extend(self.agents.aliases_of(agent));
        names
    }

    /// Makes or resumes the agent a thread is routed to, when it is routed (ANR-1061): a thread
    /// with no recorded route (it began before provisioning, or the kind is not provisioned) asks
    /// the platform nothing and stays where it is.
    pub(crate) async fn ensure_route(
        &self,
        user: &UserId,
        thread: &orch_core::ThreadRecord,
    ) -> Result<(), AppError> {
        if let Some(route) = &thread.job.route {
            self.ensure_own_agent_on(user, &thread.target.agent_id, Some(route))
                .await?;
        }
        Ok(())
    }

    /// How long a person's own agent may take to wake for a row (ANR-1061): the wait-ready bound
    /// plus the backstop of [`ensure_own_agent`](Self::ensure_own_agent). `None` when provisioning
    /// is off.
    pub(crate) fn own_agent_wake_bound(&self) -> Option<std::time::Duration> {
        let registry = self.cfg.provisioning.as_ref();
        let private = self.cfg.private_provisioning.as_ref().map(|p| &p.backend);
        registry
            .into_iter()
            .chain(private)
            .map(|backend| backend.ready_timeout())
            .max()
            .map(|bound| bound.saturating_add(crate::provisioning::OUTER_SLACK))
    }

    /// The id under which `user`'s own agent for a thread bound to `agent` would be listed, when the
    /// deployment provisions that kind (ANR-1061). Nothing is asked of the platform: a fork that
    /// has no `ensure_own_agent` answer (it carries no message) records this as its route; one that
    /// has records the answer's name instead. `None` when provisioning is off or the agent's names
    /// (its id and aliases) say no provisioned kind.
    pub(crate) fn own_agent_id(&self, user: &UserId, agent: &AgentId) -> Option<AgentId> {
        let names = self.agent_names(agent);
        if let Some(private) = self.private_provisioner_for(user, None) {
            return private
                .backend
                .own_agent_id(user, &names)
                .map(|id| private.record(id));
        }
        self.cfg.provisioning.as_ref()?.own_agent_id(user, &names)
    }

    pub(crate) async fn dispatch_endpoint(
        &self,
        owner: &UserId,
        target: &AgentId,
        route: Option<&AgentId>,
    ) -> Result<Option<orch_ports::AgentEndpoint>, AppError> {
        if let Some(recorded) = route
            && PrivateProvisioning::is_route(recorded)
        {
            let Some(private) = &self.cfg.private_provisioning else {
                return Ok(None);
            };
            let Some(name) = private.route_name(recorded) else {
                return Ok(None);
            };
            return match private
                .backend
                .dispatch_route(owner, &self.agent_names(target), &AgentId::new(name))
                .await?
            {
                orch_ports::ProvisionedRoute::Private(endpoint) => Ok(endpoint),
                orch_ports::ProvisionedRoute::Registry => Ok(None),
            };
        }
        if let (Some(provisioning), Some(recorded)) = (&self.cfg.provisioning, route) {
            let route = provisioning
                .dispatch_route(owner, &self.agent_names(target), recorded)
                .await?;
            if let orch_ports::ProvisionedRoute::Private(endpoint) = route {
                return Ok(endpoint);
            }
        }
        Ok(self
            .resolve_agent(route.unwrap_or(target))
            .await?
            .map(|entry| entry.endpoint))
    }

    /// The live card of an agent; `None` when it cannot be read in time (fail closed,
    /// ADR 0008: nothing the card would have said is assumed).
    pub(crate) async fn live_card(&self, endpoint: &AgentEndpoint) -> Option<AgentCardInfo> {
        let card = tokio::time::timeout(
            self.cfg.card_timeout,
            self.ports.agents().read_card(endpoint),
        )
        .await;
        match card {
            Ok(Ok(card)) => Some(card),
            Ok(Err(e)) => {
                tracing::warn!(agent = %endpoint.id, error = %report(&e), class = ?e.class(), "agent card unreadable");
                None
            }
            Err(_) => {
                tracing::warn!(agent = %endpoint.id, "agent card timed out");
                None
            }
        }
    }

    /// The live card of `endpoint`, read **now** (never cached, ADR 0008).
    ///
    /// # Errors
    /// The card could not be read in [`AppConfig::card_timeout`](crate::AppConfig::card_timeout).
    pub(crate) async fn read_card_in_time(
        &self,
        endpoint: &AgentEndpoint,
    ) -> Result<AgentCardInfo, AgentError> {
        tokio::time::timeout(
            self.cfg.card_timeout,
            self.ports.agents().read_card(endpoint),
        )
        .await
        .unwrap_or_else(|_| {
            Err(AgentError::unreachable(format!(
                "the agent card did not arrive within {:?}",
                self.cfg.card_timeout
            )))
        })
    }

    /// What the live card of `endpoint` says about `access-tier/v1`, read **now** (never cached,
    /// ADR 0008).
    ///
    /// # Errors
    /// The card could not be read in [`AppConfig::card_timeout`](crate::AppConfig::card_timeout).
    pub(crate) async fn card_listing(
        &self,
        endpoint: &AgentEndpoint,
    ) -> Result<TierListing, AgentError> {
        Ok(self.read_card_in_time(endpoint).await?.access_tier)
    }

    /// What the live card of `endpoint` says about `model-pick/v1` and `reasoning/v1`, read **now**
    /// (never cached, ADR 0008).
    ///
    /// # Errors
    /// The card could not be read in [`AppConfig::card_timeout`](crate::AppConfig::card_timeout).
    pub(crate) async fn card_pick_listings(
        &self,
        endpoint: &AgentEndpoint,
    ) -> Result<orch_core::PickListings, AgentError> {
        Ok(self.read_card_in_time(endpoint).await?.pick)
    }

    /// Notes in the thread's job ledger what `agent`'s live card says now, as the build the thread
    /// works with (ADR 0053): called by the dispatcher just before it gives an agent work (a
    /// delegation, an ask, a verification). **Never fails and never waits long**: a card that
    /// cannot be read in [`AppConfig::card_timeout`] records nothing (the export then says
    /// `unknown` rather than guess), and so does a thread that cannot be written. The ledger
    /// changes, and a commit is written, only when the agent's latest entry differs from what the
    /// card says now.
    pub async fn record_agent_build(&self, thread: ThreadId, endpoint: &AgentEndpoint) {
        let Some(card) = self.live_card(endpoint).await else {
            return;
        };
        let build = AgentBuild::new(
            endpoint.id.clone(),
            card.name.as_deref(),
            card.version.as_deref(),
            card.build,
        );
        if let Err(e) = self
            .apply(thread, Input::AgentBuild { build }, None, None, None)
            .await
        {
            tracing::warn!(%thread, agent = %endpoint.id, error = %report(&e), "the agent's build could not be noted");
        }
    }

    /// Lists the agents a person can pick, with their live card data, and how each source of
    /// agents fared. The registry is read now (ADR 0022); a source that cannot be read lists
    /// none of its agents and says so in `sources`. A card that cannot be read in time yields an
    /// agent without `description` and `releases` (fail closed, ADR 0008).
    ///
    /// Only the agents `who` may read are listed (`agent.read`, the agents of their roles, ADR 0033,
    /// **and**, for an agent a registry lists, its audience, ADR 0045); the sources are as they
    /// are.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] when no role of `who` holds `agent.read`.
    pub async fn list_agents(&self, who: &impl Requester) -> Result<AgentList, AppError> {
        let access = self.access(who);
        if !access.has(Permission::AgentRead) {
            return Err(AppError::missing_permission(Permission::AgentRead));
        }
        let (listing, shared_assistants) = self.listing_for(who.user()).await;
        for source in listing.unavailable() {
            tracing::warn!(source = %source.name, detail = ?source.detail, "a source of agents could not be read; its agents are not listed");
        }
        let AgentListing { entries, sources } = listing;
        // The person's assistants (the Kombis of the role `assistant`) are no choice of the picker: each is one
        // chat, pinned in the app. A deployment without cloud agents has none.
        let assistants = match &self.cfg.cloud_agents {
            Some(service) => service.assistants_of(who.user()).await.unwrap_or_else(|e| {
                // a choice of the picker, no secret: the list is served whole rather than not at all
                tracing::warn!(error = %report(&e), "the person's assistants could not be read; the picker lists them");
                std::collections::BTreeSet::new()
            }),
            None => std::collections::BTreeSet::new(),
        };
        let entries = entries
            .into_iter()
            .filter(|entry| {
                let id = entry.endpoint.id.as_str();
                !assistants.contains(id) && !shared_assistants.contains(id)
            })
            .filter(|entry| {
                access.allows(
                    Permission::AgentRead,
                    &Resource::Agent {
                        id: &entry.endpoint.id,
                        audience: &entry.audience,
                    },
                )
            });
        let access = &access;
        let lookups = entries.map(|entry| async move {
            let (description, releases, pick, input_modes) =
                match self.live_card(&entry.endpoint).await {
                    Some(card) => {
                        // the types a person may attach, only to an agent that takes files by id
                        let input_modes = card
                            .offers(orch_core::KnownExtension::FileRefs)
                            .then(|| card.input_modes.clone());
                        let pick = orch_core::AgentPick::of(&self.pick_listings_of(
                            access,
                            &entry.endpoint.id,
                            &card,
                        ));
                        (card.description, card.releases, pick, input_modes)
                    }
                    None => (None, None, None, None),
                };
            // Only an A2A agent has a card URL; the contract's `cardUrl` is optional for that.
            let card_url = match &entry.endpoint.transport {
                AgentTransport::A2a { card_url, .. } => Some(card_url.clone()),
                AgentTransport::Local { .. } => None,
            };
            AgentInfo {
                aliases: self.agents.aliases_of(&entry.endpoint.id),
                id: entry.endpoint.id,
                name: entry.name,
                description,
                card_url,
                releases,
                source: entry.origin,
                tags: entry.tags,
                pick,
                input_modes,
            }
        });
        // `buffered` keeps the registry's order, which is the display order.
        let agents = futures::stream::iter(lookups)
            .buffered(CARD_READS_AT_ONCE)
            .collect()
            .await;
        Ok(AgentList { agents, sources })
    }

    /// The agent `id` as the registry lists it now, for the system and for callers that have
    /// checked what the person may do with it (it asks nothing of anybody's roles): `Ok(Some)` when
    /// listed, `Ok(None)` when every
    /// source answered and none lists it, and [`AppError::RegistryUnavailable`] when a source
    /// that could list it did not answer (so "no such agent" is never said while the registry is
    /// down). Read live, never cached here (ADR 0022).
    pub async fn resolve_agent(&self, id: &AgentId) -> Result<Option<RegistryEntry>, AppError> {
        let entry = self
            .ports
            .registry()
            .get(&self.agents.canonical(id))
            .await
            .map_err(|source| AppError::RegistryUnavailable { source })?;
        match entry {
            Some(entry) => self.with_members(entry).await.map(Some),
            None => Ok(None),
        }
    }

    /// How each source of agents answers now (the static list, a platform registry): what
    /// `GET /api/registry` says. No agent card is read.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] when no role of `who` holds `agent.read`: the answer is about the
    /// list of agents.
    pub async fn registry_sources(
        &self,
        who: &impl Requester,
    ) -> Result<Vec<SourceStatus>, AppError> {
        if !self.access(who).has(Permission::AgentRead) {
            return Err(AppError::missing_permission(Permission::AgentRead));
        }
        Ok(self.ports.registry().list().await.sources)
    }

    /// The agent a job is started on when the caller does not name one: the first agent listed
    /// that `who` may invoke (ADR 0014: the first is the default; ADR 0033; ADR 0045: its audience
    /// lets them in), `None` when nothing is listed or they may invoke none of it.
    pub async fn default_agent(&self, who: &impl Requester) -> Option<AgentId> {
        let access = self.access(who);
        let (listing, _) = self.listing_for(who.user()).await;
        listing
            .entries
            .into_iter()
            .find(|e| {
                access.allows(
                    Permission::AgentInvoke,
                    &Resource::Agent {
                        id: &e.endpoint.id,
                        audience: &e.audience,
                    },
                )
            })
            .map(|e| e.endpoint.id)
    }

    /// The agent `id` as the registry lists it now, when the audience of an agent a registry lists
    /// lets `who` meet it (ADR 0045); `None` when no agent has this id **and when its audience
    /// leaves `who` out**, which are the same answer: an agent a person may not read looks, to
    /// them, like one that does not exist.
    ///
    /// For a surface that has to say "no such agent" before it knows what the person will do with
    /// the agent. It asks the audience and **not the roles' `agents`**, which each act asks for
    /// itself (a refusal for a role is a 403 and names no listing); it is never a grant to use the
    /// agent. [`AppError::RegistryUnavailable`] when the registry cannot say.
    pub async fn find_agent(
        &self,
        who: &impl Requester,
        id: &AgentId,
    ) -> Result<Option<RegistryEntry>, AppError> {
        let access = self.access(who);
        Ok(self
            .resolve_agent(id)
            .await?
            .filter(|entry| access.meets_audience(&entry.audience)))
    }

    /// The agent `id` as the registry lists it now, when `access` may use `permission` on it:
    /// a role grants it over the id **and** the agent's audience lets the person in (ADR 0045).
    /// `None` for an agent nobody lists, and for one the person may not use for either reason, in
    /// the same words: **what a person may not read is, to them, not there.**
    ///
    /// Asked after [`Access::check_scope`], which refuses what the roles' `agents` do not name
    /// before the registry is read, as it always has. [`AppError::RegistryUnavailable`] when the
    /// registry cannot say.
    pub(crate) async fn visible_agent(
        &self,
        access: &Access<'_>,
        permission: Permission,
        id: &AgentId,
    ) -> Result<Option<RegistryEntry>, AppError> {
        Ok(self.resolve_agent(id).await?.filter(|entry| {
            access.allows(
                permission,
                &Resource::Agent {
                    id,
                    audience: &entry.audience,
                },
            )
        }))
    }

    /// One listed agent and its live card, read now and never cached; `None` when no agent has
    /// this id, **or its audience leaves `who` out** (ADR 0045: the same answer, so what a person
    /// may not read does not look different from what is not there). `card` is `None` when the
    /// card cannot be read in time (fail closed, ADR 0008).
    /// [`AppError::RegistryUnavailable`] when the registry cannot say, and [`AppError::Forbidden`]
    /// for an agent the roles of `who` do not let them read (`agent.read`, ADR 0033).
    pub async fn describe_agent(
        &self,
        who: &impl Requester,
        id: &AgentId,
    ) -> Result<Option<AgentDescription>, AppError> {
        let id = &self.agents.canonical(id);
        let access = self.access(who);
        access
            .check_scope(Permission::AgentRead, id)
            .map_err(|denied| denied_agent(denied, id))?;
        let Some(entry) = self
            .visible_agent(&access, Permission::AgentRead, id)
            .await?
        else {
            return Ok(None);
        };
        Ok(Some(AgentDescription {
            id: entry.endpoint.id.clone(),
            name: entry.name.clone(),
            card: self.live_card(&entry.endpoint).await,
        }))
    }

    pub(super) async fn validate_target(
        &self,
        access: &Access<'_>,
        target: &AgentTarget,
    ) -> Result<(), AppError> {
        // Before the registry is asked: what the roles let a person invoke does not depend on it.
        access
            .check_scope(Permission::AgentInvoke, &target.agent_id)
            .map_err(|denied| denied_agent(denied, &target.agent_id))?;
        // An agent whose audience leaves the person out is unknown to them (ADR 0045).
        let entry = self
            .visible_agent(access, Permission::AgentInvoke, &target.agent_id)
            .await?
            .ok_or_else(|| AppError::Invalid(format!("unknown agent '{}'", target.agent_id)))?;
        let Some(release) = &target.release else {
            return Ok(());
        };
        let card = tokio::time::timeout(
            self.cfg.card_timeout,
            self.ports.agents().read_card(&entry.endpoint),
        )
        .await;
        // Fail closed: a release cannot be validated without the live card. That is the
        // agent's failure, not the caller's mistake.
        let releases = match card {
            Ok(Ok(card)) => card.releases,
            Ok(Err(e)) => return Err(AppError::upstream(&target.agent_id, e)),
            Err(_) => {
                return Err(AppError::upstream(
                    &target.agent_id,
                    AgentError::unreachable(format!(
                        "the agent card did not arrive within {:?}",
                        self.cfg.card_timeout
                    )),
                ));
            }
        };
        let releases = releases
            .ok_or_else(|| AppError::Invalid("agent does not offer releases".to_owned()))?;
        if releases.accepts(release) {
            Ok(())
        } else {
            Err(AppError::Invalid(format!("unknown release '{release}'")))
        }
    }
}
