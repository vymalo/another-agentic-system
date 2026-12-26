//! The memory of a shared project (ADR 0139, `docs/api/shared-projects-v1/memory.md`), as far as the orchestrator has a part
//! in it: an agent keeps it, and is told with each message which project it is for, who asks and what the run may do with it.
//! When the project is deleted, each agent is asked to forget it.

use futures::StreamExt as _;
use orch_core::{
    IdentityGrant, ProjectClaim, ProjectId, ProjectMemory, ProjectReaders, ProjectRole,
    ProjectThreads, ThreadId, ThreadRecord, UserId, report,
};
use orch_ports::{
    AgentClient, AgentError, AgentRegistry, IdGen, PersonStamp, Ports, RegistryEntry,
    RegistryError, ThreadStore,
};

use super::{App, CARD_READS_AT_ONCE};
use crate::error::AppError;

impl<P: Ports> App<P> {
    /// Whose message the agent answers in the thread `id`, kept under a project's key `owner`, and what the assertion says of
    /// the project. `None` when nobody can be named: the project or the thread is gone, or the person is out.
    ///
    /// A run has the project's memory when a team works in the chat, when somebody named one of the project's agents for it, or
    /// when the owner switched it on for every chat, and never the person's own. It adds to it only where everybody reads what it learns from.
    pub(super) async fn project_asker(
        &self,
        id: ThreadId,
        owner: &UserId,
    ) -> Result<Option<(UserId, ProjectClaim)>, AppError> {
        let (Some(threads), Some(projects)) =
            (ProjectThreads::parse(owner), self.cfg.projects.as_ref())
        else {
            return Ok(None);
        };
        let Some(thread) = self.asked_in(id).await? else {
            return Ok(None);
        };
        let Some(asker) = thread.job.project.as_ref().map(|chat| chat.asker) else {
            return Ok(None);
        };
        let Some(project) = projects.find(threads.project()).await? else {
            return Ok(None);
        };
        let person = project
            .people
            .iter()
            .find(|p| p.id == asker && p.left_at.is_none());
        let Some((person, user)) = person.and_then(|p| Some((p, p.user.clone()?))) else {
            return Ok(None);
        };
        let named = thread
            .job
            .project
            .as_ref()
            .is_some_and(|chat| chat.with.is_some());
        let remembers = named || project.chat_memory || self.is_team_thread(thread.id).await?;
        let memory = remembers.then(|| match threads.readers() {
            ProjectReaders::Everyone if project.learning => ProjectMemory::Write,
            ProjectReaders::Everyone | ProjectReaders::OnlyMe => ProjectMemory::Read,
        });
        let claim = ProjectClaim {
            id: project.id,
            role: person.role,
            memory,
        };
        Ok(Some((user, claim)))
    }

    /// The thread whose person asks in `id`: a helper session has none of its own, so the chat that started it.
    async fn asked_in(&self, id: ThreadId) -> Result<Option<ThreadRecord>, AppError> {
        let store = self.ports.store();
        let thread = store.get_thread(None, id).await?;
        match thread.as_ref().and_then(|t| t.child_of.as_ref()) {
            Some(parent) => Ok(store.get_thread(None, parent.thread).await?),
            None => Ok(thread),
        }
    }

    /// Has every agent forget the project `project` for `owner`, who deletes it. Nothing in a deployment that signs no
    /// assertion: no agent there was ever told of a project. Asking again is harmless.
    ///
    /// # Errors
    /// [`AppError::RegistryUnavailable`] and [`AppError::CardUnavailable`] when an agent that may keep some of it cannot be
    /// asked, or did not say that it forgot: the project stays, and the owner deletes it again later.
    pub(super) async fn forget_project_memory(
        &self,
        owner: &UserId,
        project: ProjectId,
    ) -> Result<(), AppError> {
        if self.cfg.identity.is_none() {
            return Ok(());
        }
        let listing = self.ports.registry().list().await;
        if let Some(source) = listing.unavailable().next() {
            return Err(AppError::RegistryUnavailable {
                source: RegistryError::unavailable(&source.name, "its agents may keep a memory"),
            });
        }
        let mut asked = futures::stream::iter(listing.entries)
            .map(|entry| self.forget_at(entry, owner, project))
            .buffer_unordered(CARD_READS_AT_ONCE);
        // every agent is asked, so that one that is down keeps no other from forgetting
        let mut failed = None;
        while let Some(answer) = asked.next().await {
            failed = failed.or(answer.err());
        }
        failed.map_or(Ok(()), Err)
    }

    async fn forget_at(
        &self,
        entry: RegistryEntry,
        owner: &UserId,
        project: ProjectId,
    ) -> Result<(), AppError> {
        let agent = entry.endpoint.id.clone();
        // a call of no chat: the thread is one made up for it
        let thread = ThreadId(self.ports.ids().new_id());
        let person = PersonStamp {
            thread,
            sub: owner.as_str().to_owned(),
            device: None,
            kind: None,
        };
        let grant = IdentityGrant::main(thread, 1, agent.clone(), owner.clone()).with_project(
            Some(ProjectClaim {
                id: project,
                role: ProjectRole::Owner,
                memory: None,
            }),
        );
        let client = self.ports.agents();
        match client
            .forget_project(&entry.endpoint, &person, &grant)
            .await
        {
            Ok(forgotten) => {
                if let Some(forgotten) = forgotten {
                    tracing::info!(%project, %agent, forgotten, "an agent forgot a deleted project");
                }
                Ok(())
            }
            Err(error) => {
                tracing::warn!(%project, %agent, error = %report(&error), "an agent could not be made to forget a project that is being deleted");
                Err(AppError::CardUnavailable { agent })
            }
        }
    }
}

/// A send that cannot learn whose message it is waits and is tried again.
pub(super) fn asker_unknown(thread: ThreadId, error: &AppError) -> AgentError {
    tracing::warn!(%thread, error = %report(error), "who asks in a chat of a project could not be read; the send waits");
    AgentError::Unavailable {
        detail: "the people of the project could not be read".to_owned(),
    }
}
