//! The statement of a shared project's owner on every run of its chats, and what a service that counts the work asks about them
//! (ADR 0139). The work of the others counts for the owner, so a run a person signed for is
//! never sent without the statement.

use orch_core::{
    ProjectId, ProjectPersonId, ProjectReaders, ProjectRefusal, ProjectRole, ProjectThreads,
    SignedPrompt, ThreadId, UserId, report,
};
use orch_ports::{AgentEndpoint, AgentError, Ports, ThreadStore};

use super::App;
use crate::AppError;

/// Who may use a chat of a shared project, and whom its work counts for. No `Debug`: it holds the owner's statement.
pub struct ProjectAccess {
    /// The project.
    pub project: ProjectId,
    /// The person who was asked about, by their id in the project.
    pub person: ProjectPersonId,
    /// Their role.
    pub role: ProjectRole,
    /// The owner, by their id in the project.
    pub owner_person: ProjectPersonId,
    /// The owner, as the orchestrator knows them.
    pub owner: UserId,
    /// Who reads the chat.
    pub readers: ProjectReaders,
    /// The owner's statement of today; `None` while the project is paused, and then the work counts for nobody.
    pub statement: Option<String>,
}

impl<P: Ports> App<P> {
    /// The statement the runs of thread `id` count under: the owner's of today. `None` for a thread that is no project's.
    ///
    /// # Errors
    /// [`ProjectRefusal::NoPledge`] while the project is paused, closing or gone, and [`AppError::Store`].
    pub(crate) async fn statement_of(&self, id: ThreadId) -> Result<Option<String>, AppError> {
        let Some(projects) = self.cfg.projects.as_ref() else {
            return Ok(None);
        };
        let Some(thread) = self.ports.store().get_thread(None, id).await? else {
            return Ok(None);
        };
        if !ProjectThreads::is_key(&thread.owner) {
            return Ok(None);
        }
        let threads = ProjectThreads::parse(&thread.owner).ok_or(ProjectRefusal::NoPledge)?;
        projects
            .find(threads.project())
            .await?
            .filter(|project| !project.closing && project.paused().is_none())
            .and_then(|project| Some(project.pledge()?.statement.clone()))
            .map(Some)
            .ok_or_else(|| ProjectRefusal::NoPledge.into())
    }

    /// `signed` as it goes to the agent at `endpoint` for thread `thread`: as it is, and in a chat of a project with the
    /// owner's statement. The agent's live card is read for it (ADR 0008).
    ///
    /// The statement stands beside a person's signed pair and is nothing without one: a run nobody signed for (a follow-up the
    /// orchestrator starts itself) goes without both, as in a person's own chat, and counts for nobody.
    ///
    /// # Errors
    /// Nothing may be sent: the project has no statement, the agent does not hand one on, or either could not be read.
    pub(crate) async fn prompt_for_run(
        &self,
        endpoint: &AgentEndpoint,
        thread: ThreadId,
        signed: Option<SignedPrompt>,
    ) -> Result<Option<SignedPrompt>, AgentError> {
        let statement = match self.statement_of(thread).await {
            Ok(None) => return Ok(signed),
            Ok(Some(statement)) => statement,
            Err(AppError::Project(ProjectRefusal::NoPledge)) => {
                return Err(AgentError::Rejected(
                    "the project's agents are paused: its owner has not signed a limit".to_owned(),
                ));
            }
            Err(error) => {
                tracing::warn!(%thread, error = %report(&error), "the project of a chat could not be read; the send waits");
                return Err(AgentError::Unavailable {
                    detail: "the store of projects could not be read".to_owned(),
                });
            }
        };
        if !self.read_card_in_time(endpoint).await?.takes_pledge {
            return Err(AgentError::Unsupported(
                "this agent cannot work in a shared project".to_owned(),
            ));
        }
        Ok(signed.map(|signed| signed.with_pledge(statement)))
    }

    /// Whether `subject`, a person by the identity provider's `sub`, may use the chat `thread` of the project `project`, and
    /// whom its work counts for. For the service that counts what a project uses.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`] for every reason it is no: another project's chat, one they cannot read, a person who is
    /// out or blocked, a project that is being deleted, and an id that is none. And the store's failures.
    pub async fn project_access_for_service(
        &self,
        project: &str,
        thread: &str,
        subject: &UserId,
    ) -> Result<ProjectAccess, AppError> {
        let not_found = || AppError::from(ProjectRefusal::NotFound);
        let projects = self.cfg.projects.as_ref().ok_or_else(not_found)?;
        let thread = thread.parse::<ThreadId>().map_err(|_| not_found())?;
        let record = self.ports.store().get_thread(None, thread).await?;
        let threads = record
            .and_then(|record| ProjectThreads::parse(&record.owner))
            .filter(|threads| threads.project().to_string() == project)
            .ok_or_else(not_found)?;
        let project = projects
            .find(threads.project())
            .await?
            .filter(|project| !project.closing)
            .ok_or_else(not_found)?;
        let me = project.person_of(subject)?;
        if !threads.read_by(me.id) || self.person_is_blocked(subject).await? {
            return Err(not_found());
        }
        let owner = project.owner().ok_or_else(not_found)?;
        let statement = match project.paused() {
            None => project.pledge().map(|pledge| pledge.statement.clone()),
            Some(_) => None,
        };
        Ok(ProjectAccess {
            project: project.id,
            person: me.id,
            role: me.role,
            owner_person: owner.id,
            owner: owner.user.clone().ok_or_else(not_found)?,
            readers: threads.readers(),
            statement,
        })
    }
}
