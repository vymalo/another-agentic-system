//! A person's line in a shared project (ADR 0139): the private thread whose agent finds the chat a message belongs in, the
//! two things that agent may ask, and what the person did with a suggestion. The rules are `orch_core::project_line`'s.
//!
//! - **Only chats the person can read, now.** Every chat the line is shown or names comes from [`App::project_threads_of`] and
//!   [`App::project_thread_of`], the rule of every chat of a project, asked again at each call.
//! - **The line sends nothing.** A suggestion is one event of the line's own log. The person's device signs the words and
//!   sends them to the chat they pick.
//! - **The log is the only place** a proposal is kept: the last `project_proposal` with an id is what it is now.
//!
//! No title, text or reason appears in a log line.

use orch_core::{
    Actor, AgentId, DraftPlace, EventBody, EventKind, Input, LineChat, Project, ProjectChatWith,
    ProjectPersonId, ProjectProposal, ProjectRefusal, ProjectThreads, ProposalRefusal,
    ProposalState, ThreadId, ThreadRecord, UserId, best_chats, drafted_thread, latest_proposals,
    proposal_text, settle,
};
use orch_ports::{Ports, Principal, ThreadListing, ThreadStore};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::project_agents::ProjectAgentView;
use super::project_chats::ProjectThread;
use super::projects::project_id;
use super::{App, ApplyOutcome};
use crate::error::AppError;

/// The most chats that are compared with what the person needs. An older one is not found.
const COMPARED: usize = 1_000;
/// How many threads or events one read takes.
const PAGE: u32 = 100;

/// Whose line a thread is: the project, and the person in it, who is there now.
pub(crate) struct Line {
    project: Project,
    me: ProjectPersonId,
}

/// A chat as the line is shown it.
fn shown(chat: ProjectThread) -> LineChat {
    LineChat {
        running: chat.running(),
        with: chat.with,
        readers: chat.readers,
        thread: chat.record.id,
        title: chat.record.title,
        description: chat.record.description,
        updated_at: chat.record.updated_at,
    }
}

/// Whether a message to `chat` reaches somebody: a chat whose agent or team left the project can only be read.
fn takes_messages(project: &Project, chat: &LineChat) -> bool {
    chat.with
        .as_ref()
        .is_none_or(|with| project.agent(with.kind, &with.id).is_some())
}

/// The id of what a job suggests: the same suggestion sent twice, because its first answer was lost, is the same one.
fn proposal_id(line: ThreadId, job: u32, proposal: &ProjectProposal) -> Result<Uuid, AppError> {
    let said = serde_json::to_vec(&(line, job, &proposal.text, &proposal.places))
        .map_err(|e| AppError::internal(format!("a proposal could not be written: {e}")))?;
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&Sha256::digest(said)[..16]);
    Ok(uuid::Builder::from_custom_bytes(bytes).into_uuid())
}

impl<P: Ports> App<P> {
    /// Whose line a thread owned by `owner` is. `None` for every other thread, for a person who is no longer in the
    /// project, and while the project is being deleted: their line finds nothing.
    async fn line_of(&self, owner: &UserId) -> Result<Option<Line>, AppError> {
        let (Some(ProjectThreads::Line(id, me)), Some(projects)) =
            (ProjectThreads::parse(owner), self.cfg.projects.as_ref())
        else {
            return Ok(None);
        };
        Ok(projects
            .find(id)
            .await?
            .filter(|project| !project.closing && project.present().iter().any(|p| p.id == me))
            .map(|project| Line { project, me }))
    }

    /// The caller's own line in the project `id`: who they are there. Nothing is made.
    async fn my_line(&self, who: &Principal, id: &str) -> Result<Line, AppError> {
        let project = self
            .projects_of(who)?
            .seen_by(&who.user, project_id(id)?)
            .await?;
        if project.closing {
            return Err(ProjectRefusal::NotFound.into());
        }
        let me = project.person_of(&who.user)?.id;
        Ok(Line { project, me })
    }

    /// The agent the deployment chose for every line, when it chose one.
    fn chosen_line_agent(&self) -> Option<AgentId> {
        let projects = self.cfg.projects.as_ref()?;
        Some(self.agents.canonical(projects.line_agent()?))
    }

    /// The caller's line in the project, when they opened it. A deployment that chose another agent since has a new line;
    /// one that chose none keeps the line, whatever agent it would pick today.
    async fn opened_line(&self, line: &Line) -> Result<Option<ThreadRecord>, AppError> {
        let owner = ProjectThreads::Line(line.project.id, line.me).owner();
        let chosen = self.chosen_line_agent();
        let threads = self
            .ports
            .store()
            .list_threads(&owner, ThreadListing::recent(None, PAGE, false))
            .await?;
        Ok(threads.into_iter().find(|thread| {
            chosen
                .as_ref()
                .is_none_or(|agent| *agent == thread.target.agent_id)
        }))
    }

    /// The caller's line in the project `id`, made by the first call.
    ///
    /// # Errors
    /// [`ProjectRefusal::Off`], [`ProjectRefusal::Forbidden`], [`ProjectRefusal::NotFound`], and what opening a thread with
    /// the line's agent refuses.
    pub async fn open_project_line(
        &self,
        who: &Principal,
        id: &str,
    ) -> Result<ThreadRecord, AppError> {
        self.projects_for_change(who).await?;
        let line = self.my_line(who, id).await?;
        if let Some(thread) = self.opened_line(&line).await? {
            return Ok(thread);
        }
        let threads = ProjectThreads::Line(line.project.id, line.me);
        let agent = match self.chosen_line_agent() {
            Some(agent) => agent,
            None => self.default_agent(who).await.ok_or(AppError::NotFound)?,
        };
        self.open_project_thread(who, threads, line.me, &agent)
            .await
    }

    /// Whether the thread owned by `owner` is the line of a person who is in its project now: the tools of a line are for
    /// it alone.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn is_project_line(&self, owner: &UserId) -> Result<bool, AppError> {
        Ok(self.line_of(owner).await?.is_some())
    }

    /// The newest chats of the project that the line's person can read, at most [`COMPARED`], the one that changed last first.
    async fn line_chats(&self, line: &Line) -> Result<Vec<LineChat>, AppError> {
        let mut chats: Vec<LineChat> = Vec::new();
        let mut cursor: Option<String> = None;
        while chats.len() < COMPARED {
            let page = self
                .project_threads_of(&line.project, line.me, None, PAGE, cursor.as_deref())
                .await?;
            chats.extend(page.items.into_iter().map(shown));
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        chats.sort_by_key(|chat| std::cmp::Reverse((chat.updated_at, chat.thread)));
        Ok(chats)
    }

    /// The chat `id`, when the line's person can read it now.
    async fn line_chat(&self, line: &Line, id: ThreadId) -> Result<Option<LineChat>, AppError> {
        let chat = self.project_thread_of(&line.project, line.me, id).await?;
        Ok(chat.map(shown))
    }

    /// The chats that fit `query` best, for the agent of the line owned by `owner`: at most 20, all ones its person can read.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when `owner` is no line, or its person left the project; the store's failures.
    pub async fn find_project_chats(
        &self,
        owner: &UserId,
        query: &str,
    ) -> Result<Vec<LineChat>, AppError> {
        let line = self.line_of(owner).await?.ok_or(AppError::NotFound)?;
        let mut chats = self.line_chats(&line).await?;
        chats.retain(|chat| takes_messages(&line.project, chat));
        Ok(best_chats(query, chats))
    }

    /// The agents and teams of the project a new chat can be with, for the agent of the line owned by `owner`.
    ///
    /// # Errors
    /// As [`find_project_chats`](Self::find_project_chats).
    pub async fn find_project_agents(
        &self,
        owner: &UserId,
    ) -> Result<Vec<ProjectAgentView>, AppError> {
        let line = self.line_of(owner).await?.ok_or(AppError::NotFound)?;
        self.agents_of(&line.project).await
    }

    /// What the agent of `line` suggests in the job `job`: `text`, and the places it drafted. A place that names no chat the
    /// person can read now, or one whose agent left the project, becomes a new chat. The answer is the proposal as it stands: said again word for word in the same
    /// job, it is the one that is there, also when the person has decided about it.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the thread is no line, or its person left the project; [`AppError::Unprocessable`] for the
    /// text; the store's failures.
    pub async fn propose_project_chat(
        &self,
        line: ThreadId,
        job: u32,
        agent: &AgentId,
        text: &str,
        places: &[DraftPlace],
    ) -> Result<ProjectProposal, AppError> {
        let text = proposal_text(text)
            .map_err(|refusal: ProposalRefusal| AppError::Unprocessable(refusal.to_string()))?;
        let thread = self
            .ports
            .store()
            .get_thread(None, line)
            .await?
            .ok_or(AppError::NotFound)?;
        let whose = self
            .line_of(&thread.owner)
            .await?
            .ok_or(AppError::NotFound)?;
        let mut known: Vec<LineChat> = Vec::new();
        for id in places.iter().filter_map(drafted_thread) {
            let chat = self.line_chat(&whose, id).await?;
            known.extend(chat.filter(|chat| takes_messages(&whose.project, chat)));
        }
        let agents = self.agents_of(&whose.project).await?;
        let lent: Vec<ProjectChatWith> = agents
            .into_iter()
            .map(|view| ProjectChatWith {
                kind: view.agent.kind,
                id: view.agent.id,
            })
            .collect();
        let mut proposal = ProjectProposal {
            id: Uuid::nil(),
            places: settle(&text, places, &known, &lent),
            text,
            state: ProposalState::Open,
            sent_to: None,
        };
        proposal.id = proposal_id(line, job, &proposal)?;
        let input = Input::ProjectProposed {
            actor: Actor::agent(agent, None),
            proposal: proposal.clone(),
        };
        let key = format!("project-proposal:{}", proposal.id);
        match self.apply(line, input, Some(key), None, None).await? {
            ApplyOutcome::Applied { .. } => Ok(proposal),
            ApplyOutcome::Duplicate => self
                .proposals_in(line)
                .await?
                .into_iter()
                .find(|there| there.id == proposal.id)
                .ok_or_else(|| AppError::internal("a proposal was written and is not in the log")),
            ApplyOutcome::Fenced => Err(AppError::internal("no lease was given for a proposal")),
        }
    }

    /// Every `project_proposal` of the line, oldest first.
    async fn proposals_in(&self, line: ThreadId) -> Result<Vec<ProjectProposal>, AppError> {
        let mut said = Vec::new();
        let mut after = 0;
        loop {
            let page = self
                .ports
                .store()
                .list_events_of_kind(line, EventKind::ProjectProposal, after, PAGE)
                .await?;
            let last = page.len() < PAGE as usize;
            after = page.last().map_or(after, |event| event.seq);
            said.extend(page.into_iter().filter_map(|event| match event.body {
                EventBody::ProjectProposal(proposal) => Some(proposal),
                _ => None,
            }));
            if last {
                return Ok(said);
            }
        }
    }

    /// What the caller's line suggested, newest first, at most 20.
    ///
    /// # Errors
    /// [`ProjectRefusal::Off`], [`ProjectRefusal::Forbidden`], [`ProjectRefusal::NotFound`], and the store's failures.
    pub async fn list_project_proposals(
        &self,
        who: &Principal,
        id: &str,
    ) -> Result<Vec<ProjectProposal>, AppError> {
        let line = self.my_line(who, id).await?;
        match self.opened_line(&line).await? {
            Some(thread) => Ok(latest_proposals(self.proposals_in(thread.id).await?)),
            None => Ok(Vec::new()),
        }
    }

    /// Notes what the caller did with a proposal: the words went to the chat `sent_to`, or nowhere.
    ///
    /// # Errors
    /// As [`list_project_proposals`](Self::list_project_proposals); [`ProjectRefusal::NotFound`] also for a `sent_to` the
    /// caller cannot read; [`ProjectRefusal::ProposalNotFound`]; [`ProjectRefusal::ProposalClosed`] when it was decided.
    pub async fn close_project_proposal(
        &self,
        who: &Principal,
        id: &str,
        proposal: &str,
        sent_to: Option<&str>,
    ) -> Result<ProjectProposal, AppError> {
        let line = self.my_line(who, id).await?;
        let thread = self
            .opened_line(&line)
            .await?
            .ok_or(ProjectRefusal::ProposalNotFound)?
            .id;
        let wanted = Uuid::parse_str(proposal).map_err(|_| ProjectRefusal::ProposalNotFound)?;
        // the last word on it, however many came after
        let open = self
            .proposals_in(thread)
            .await?
            .into_iter()
            .rfind(|there| there.id == wanted)
            .ok_or(ProjectRefusal::ProposalNotFound)?;
        if open.state != ProposalState::Open {
            return Err(ProjectRefusal::ProposalClosed.into());
        }
        let sent_to = match sent_to {
            None => None,
            Some(id) => {
                let id = Uuid::parse_str(id).map_err(|_| ProjectRefusal::NotFound)?;
                let chat = self.line_chat(&line, ThreadId(id)).await?;
                Some(chat.ok_or(ProjectRefusal::NotFound)?.thread)
            }
        };
        let ended = open.ended(sent_to);
        let input = Input::ProjectProposed {
            // the person as the project knows them, never who they are elsewhere
            actor: Actor::user(&UserId::new(&line.me.to_string())),
            proposal: ended.clone(),
        };
        let key = format!("project-proposal:{wanted}:ended");
        match self.apply(thread, input, Some(key), None, None).await? {
            ApplyOutcome::Applied { .. } => Ok(ended),
            // decided at the same moment by another of their devices
            ApplyOutcome::Duplicate => Err(ProjectRefusal::ProposalClosed.into()),
            ApplyOutcome::Fenced => Err(AppError::internal("no lease was given for a proposal")),
        }
    }
}
