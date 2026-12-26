//! The agents and the teams a shared project uses in its chats (ADR 0139): who adds them, and who works in a chat.
//!
//! - **They stay their maker's.** The project keeps an id and who added it. The title, the instructions and the members are
//!   read where the maker keeps them, and the project's people read the title, the description and the names of a team's
//!   members only. When the maker leaves the project, they leave with them.
//! - **Nothing of the maker's own goes along**: a cloud agent that works with its maker's accounts (a coder) or model key
//!   is refused when it is added, when a chat starts and when it would run.
//! - **A cloud agent works in a chat of a project only while the project has it**: [`App::lent_in`] is asked for every
//!   message, and by the dispatcher before anything is sent. Its maker is no exception.

use std::collections::BTreeSet;

use orch_core::{
    AgentId, AgentTarget, CloudAgentId, Project, ProjectAgent, ProjectAgentKind, ProjectChatWith,
    ProjectRefusal, ProjectThreads, TeamFormedData, TeamPreset, TeamPresetId, ThreadRecord, UserId,
};
use orch_ports::{AgentOwner, Clock, Ports, Principal, ThreadStore};

use super::project_copies::CopiedChat;
use super::projects::{SeenProject, project_id};
use super::{App, denied_agent};
use crate::teams::{TeamPresetRefusal, preset_store_error};
use crate::{Access, AppError, Permission, Resource};

/// An agent or a team of a project, as its people see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectAgentView {
    /// What the project keeps.
    pub agent: ProjectAgent,
    /// What its maker calls it.
    pub title: String,
    /// What its maker says it does; the names of a team's members.
    pub description: String,
}

/// What a chat of a project starts with.
#[derive(Debug, Clone)]
pub(crate) struct ProjectOpening {
    /// Whom its first message goes to.
    pub(crate) target: AgentTarget,
    /// The team, a copy: a later change of its maker's changes no chat.
    pub(crate) team: Option<TeamFormedData>,
    /// Whom of the project's own a person named.
    pub(crate) with: Option<ProjectChatWith>,
    /// What it begins with, when it is a copy of a chat.
    pub(crate) copied: Option<CopiedChat>,
}

impl ProjectOpening {
    /// A chat with an agent of the deployment, which nobody named.
    pub(crate) fn with_nobody_named(agent: AgentId) -> Self {
        ProjectOpening {
            target: AgentTarget {
                agent_id: agent,
                release: None,
            },
            team: None,
            with: None,
            copied: None,
        }
    }
}

/// Who may work in a chat that is with an agent or a team of its project.
#[derive(Debug, Clone)]
pub(crate) struct Lent {
    maker: UserId,
    /// The agent, or each agent of the team, by canonical id.
    agents: BTreeSet<AgentId>,
}

/// The cloud agent `agent` is; `None` for an agent of the deployment.
fn cloud_agent(agent: &AgentId) -> Option<CloudAgentId> {
    CloudAgentId::parse(agent.as_str()).ok()
}

fn made_by(agent: &CloudAgentId, maker: &UserId) -> bool {
    agent.owner() == AgentOwner::of(maker).as_str()
}

impl<P: Ports> App<P> {
    /// `listProjectAgents`: the project's agents and teams, in the order they were added. One its maker deleted is left out.
    ///
    /// # Errors
    /// Those of [`App::get_project`].
    pub async fn list_project_agents(
        &self,
        who: &Principal,
        id: &str,
    ) -> Result<Vec<ProjectAgentView>, AppError> {
        let SeenProject { project, .. } = self.get_project(who, id).await?;
        self.agents_of(&project).await
    }

    pub(super) async fn agents_of(
        &self,
        project: &Project,
    ) -> Result<Vec<ProjectAgentView>, AppError> {
        let mut views = Vec::with_capacity(project.agents.len());
        for agent in &project.agents {
            views.extend(self.view_of(project, agent).await?);
        }
        Ok(views)
    }

    async fn view_of(
        &self,
        project: &Project,
        agent: &ProjectAgent,
    ) -> Result<Option<ProjectAgentView>, AppError> {
        let Some(maker) = project.maker_of(agent) else {
            return Ok(None);
        };
        let seen = match agent.kind {
            ProjectAgentKind::Agent => self
                .cloud_agent_form(maker, &agent.id)
                .await?
                .map(|form| (form.title, form.description)),
            ProjectAgentKind::Team => self.preset_of(maker, &agent.id).await?.map(|preset| {
                let names: Vec<&str> = preset.members().iter().map(|m| m.name().as_str()).collect();
                let title = if preset.title().is_empty() {
                    preset.name()
                } else {
                    preset.title()
                };
                (title.to_owned(), names.join(", "))
            }),
        };
        Ok(seen.map(|(title, description)| ProjectAgentView {
            agent: agent.clone(),
            title,
            description,
        }))
    }

    /// `addProjectAgent`: lets the project's people use an agent or a team of the caller's own. One that is there already is
    /// answered as it is.
    ///
    /// # Errors
    /// [`ProjectRefusal::AgentNotFound`] for one that is not the caller's, [`ProjectRefusal::AgentNotShareable`],
    /// [`ProjectRefusal::AgentLimit`], [`TeamPresetRefusal::AgentRefused`] for a member of the team the caller may not use
    /// themselves, and those of [`App::list_projects`].
    pub async fn add_project_agent(
        &self,
        who: &Principal,
        id: &str,
        kind: ProjectAgentKind,
        agent: &str,
    ) -> Result<ProjectAgentView, AppError> {
        let projects = self.projects_for_change(who).await?;
        let SeenProject { project, .. } = self.get_project(who, id).await?;
        self.opening_of(who, &who.user, kind, agent).await?;
        // what its maker deleted meanwhile takes no room
        let mut gone = Vec::new();
        if project.agents.len() >= orch_core::MAX_PROJECT_AGENTS {
            for kept in &project.agents {
                if self.view_of(&project, kept).await?.is_none() {
                    gone.push(kept.clone());
                }
            }
        }
        let (user, now) = (who.user.clone(), self.ports().clock().now());
        let wanted = agent.to_owned();
        let project = projects
            .change(
                project.id,
                super::projects::keep(move |p| {
                    p.agents.retain(|kept| !gone.contains(kept));
                    p.add_agent(&user, kind, &wanted, now)
                }),
            )
            .await?;
        let added = project
            .agent(kind, agent)
            .ok_or(ProjectRefusal::AgentNotFound)?;
        let view = self.view_of(&project, added).await?;
        tracing::info!(project = %project.id, person = %added.added_by, kind = kind.as_str(), "a shared project has one more agent or team");
        view.ok_or_else(|| ProjectRefusal::AgentNotFound.into())
    }

    /// `removeProjectAgent`: nothing more is sent to it, and what it works on in a chat of the project is stopped. The chats
    /// stay and can be read.
    ///
    /// # Errors
    /// Those of [`Project::remove_agent`] and [`App::list_projects`].
    pub async fn remove_project_agent(
        &self,
        who: &Principal,
        id: &str,
        agent: &str,
    ) -> Result<(), AppError> {
        let projects = self.projects_for_change(who).await?;
        let id = project_id(id)?;
        let (user, wanted) = (who.user.clone(), agent.to_owned());
        let project = projects
            .change(
                id,
                super::projects::keep(move |p| p.remove_agent(&user, &wanted)),
            )
            .await?;
        self.stop_what_is_not_lent(&project).await;
        tracing::info!(project = %id, "a shared project has one agent or team less");
        Ok(())
    }

    /// What a chat of `project` with its agent or team `id` starts with, for `who`, who is in the project.
    ///
    /// # Errors
    /// [`ProjectRefusal::AgentNotFound`] for one the project does not have and one its maker deleted,
    /// [`ProjectRefusal::AgentNotShareable`] for one that changed since it was added, and
    /// [`TeamPresetRefusal::AgentRefused`] for a member of the team the caller may not use.
    pub(crate) async fn opening_with(
        &self,
        who: &Principal,
        project: &Project,
        kind: ProjectAgentKind,
        id: &str,
    ) -> Result<ProjectOpening, AppError> {
        let maker = project
            .agent(kind, id)
            .and_then(|agent| project.maker_of(agent))
            .ok_or(ProjectRefusal::AgentNotFound)?;
        self.opening_of(who, maker, kind, id).await
    }

    /// What a chat with `maker`'s agent or team `id` starts with, for `who`.
    async fn opening_of(
        &self,
        who: &Principal,
        maker: &UserId,
        kind: ProjectAgentKind,
        id: &str,
    ) -> Result<ProjectOpening, AppError> {
        let access = self.access(who);
        let with = Some(ProjectChatWith {
            kind,
            id: id.to_owned(),
        });
        match kind {
            ProjectAgentKind::Agent => {
                self.check_lendable(maker, id).await?;
                let agent = AgentId::new(id);
                access
                    .check_scope(Permission::AgentInvoke, &agent)
                    .map_err(|denied| denied_agent(denied, &agent))?;
                Ok(ProjectOpening {
                    with,
                    ..ProjectOpening::with_nobody_named(agent)
                })
            }
            ProjectAgentKind::Team => {
                let preset = self
                    .preset_of(maker, id)
                    .await?
                    .ok_or(ProjectRefusal::AgentNotFound)?;
                for (i, member) in preset.members().iter().enumerate() {
                    let agent = self.canonical_agent(&member.target().agent_id);
                    if cloud_agent(&agent).is_some() {
                        // a team may have somebody else's agent, which is not the maker's to lend
                        match self.check_lendable(maker, agent.as_str()).await {
                            Err(AppError::Project(ProjectRefusal::AgentNotFound)) => {
                                return Err(ProjectRefusal::AgentNotShareable.into());
                            }
                            checked => checked?,
                        }
                    } else if !self.may_use(&access, &agent).await? {
                        return Err(TeamPresetRefusal::AgentRefused {
                            at: format!("members.{i}.agentId"),
                        }
                        .into());
                    }
                }
                Ok(ProjectOpening {
                    target: self.lead_target(&preset)?,
                    team: Some(TeamFormedData::from_preset(&preset)),
                    with,
                    copied: None,
                })
            }
        }
    }

    /// Whether the agent `agent` of the deployment is one of the caller's to use.
    async fn may_use(&self, access: &Access<'_>, agent: &AgentId) -> Result<bool, AppError> {
        Ok(access.check_scope(Permission::AgentInvoke, agent).is_ok()
            && self
                .visible_agent(access, Permission::AgentInvoke, agent)
                .await?
                .is_some())
    }

    /// Whether `maker` may let others use their cloud agent `id`.
    async fn check_lendable(&self, maker: &UserId, id: &str) -> Result<(), AppError> {
        let form = self
            .cloud_agent_form(maker, id)
            .await?
            .ok_or(ProjectRefusal::AgentNotFound)?;
        if crate::cloud_agent_sharing::is_lendable(&form) {
            Ok(())
        } else {
            Err(ProjectRefusal::AgentNotShareable.into())
        }
    }

    async fn cloud_agent_form(
        &self,
        maker: &UserId,
        id: &str,
    ) -> Result<Option<orch_core::CloudAgentForm>, AppError> {
        match &self.cfg.kombi_sharing {
            Some(kept) => kept.form_of(maker, id).await,
            None => Ok(None),
        }
    }

    async fn preset_of(&self, maker: &UserId, id: &str) -> Result<Option<TeamPreset>, AppError> {
        use orch_ports::TeamPresetStore as _;
        let Ok(id) = TeamPresetId::parse(id) else {
            return Ok(None);
        };
        let stored = self
            .ports()
            .store()
            .get_team_preset(maker, &id)
            .await
            .map_err(preset_store_error)?;
        Ok(stored.map(orch_ports::StoredTeamPreset::into_preset))
    }

    /// Who may work in `thread`, a chat with an agent or a team of its project or a helper of one. `None` when nobody was
    /// named there, and when the project does not have what was named any more.
    pub(crate) async fn lent_in(&self, thread: &ThreadRecord) -> Result<Option<Lent>, AppError> {
        let (Some(threads), Some(projects)) = (
            ProjectThreads::parse(&thread.owner),
            self.cfg.projects.as_ref(),
        ) else {
            return Ok(None);
        };
        let store = self.ports().store();
        let mut seen = BTreeSet::from([thread.id]);
        let mut top = thread.clone();
        while let Some(of) = &top.child_of {
            match store.get_thread(None, of.thread).await? {
                Some(parent) if parent.owner == thread.owner && seen.insert(parent.id) => {
                    top = parent;
                }
                _ => return Ok(None),
            }
        }
        let Some(with) = top.job.project.as_ref().and_then(|chat| chat.with.as_ref()) else {
            return Ok(None);
        };
        let project = projects.find(threads.project()).await?;
        let maker = project.filter(|p| !p.closing).and_then(|project| {
            let agent = project.agent(with.kind, &with.id)?;
            project.maker_of(agent).cloned()
        });
        let Some(maker) = maker else {
            return Ok(None);
        };
        let agents = match with.kind {
            ProjectAgentKind::Agent => BTreeSet::from([AgentId::new(&with.id)]),
            ProjectAgentKind::Team => {
                let roster = self.team_roster(top.id).await?;
                let members = roster.map(|roster| roster.members).unwrap_or_default();
                members
                    .iter()
                    .map(|member| self.canonical_agent(&member.agent))
                    .collect()
            }
        };
        Ok(Some(Lent { maker, agents }))
    }

    /// Whether the cloud agent `agent` may work in `thread` of a project now.
    pub(crate) async fn is_lent(
        &self,
        thread: &ThreadRecord,
        agent: &CloudAgentId,
    ) -> Result<bool, AppError> {
        Ok(self.lent_in(thread).await?.is_some_and(|lent| {
            made_by(agent, &lent.maker) && lent.agents.contains(&AgentId::new(agent.as_str()))
        }))
    }

    /// Whether the caller may have the agent or the team that `thread`, a chat of a project, is with work for them.
    ///
    /// # Errors
    /// [`ProjectRefusal::AgentNotFound`] when the project does not have it any more, and [`AppError::Forbidden`] when the
    /// caller may not use one of its agents.
    pub(super) async fn may_invoke_lent(
        &self,
        access: &Access<'_>,
        thread: &ThreadRecord,
    ) -> Result<(), AppError> {
        let lent = self
            .lent_in(thread)
            .await?
            .ok_or(ProjectRefusal::AgentNotFound)?;
        for agent in &lent.agents {
            access
                .check_scope(Permission::AgentInvoke, agent)
                .map_err(|denied| denied_agent(denied, agent))?;
            if let Some(agent) = cloud_agent(agent) {
                if !made_by(&agent, &lent.maker) {
                    return Err(ProjectRefusal::AgentNotFound.into());
                }
            } else if let Some(entry) = self.resolve_agent(agent).await? {
                access
                    .check(
                        Permission::AgentInvoke,
                        &Resource::Agent {
                            id: agent,
                            audience: &entry.audience,
                        },
                    )
                    .map_err(|denied| denied_agent(denied, agent))?;
            }
        }
        Ok(())
    }

    /// Whether what `thread` is with is still in its project; always when nobody was named.
    pub(super) async fn is_with_its_own(&self, thread: &ThreadRecord) -> Result<bool, AppError> {
        let named = thread
            .job
            .project
            .as_ref()
            .is_some_and(|chat| chat.with.is_some());
        Ok(!named || self.lent_in(thread).await?.is_some())
    }

    /// Refuses a cloud agent for a chat of a project where nobody named one: it would be the caller's own.
    pub(super) fn check_opening(&self, opening: &ProjectOpening) -> Result<(), AppError> {
        let own = cloud_agent(&self.canonical_agent(&opening.target.agent_id)).is_some();
        if own && opening.with.is_none() {
            return Err(AppError::NotFound);
        }
        Ok(())
    }
}
