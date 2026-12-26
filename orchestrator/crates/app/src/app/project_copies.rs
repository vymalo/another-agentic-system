//! `copyThreadToProject`: a person puts a copy of a chat of their own into a shared project (ADR 0139). What goes along is
//! [`orch_core::copy_into_project`]'s to say. The first chat stays as it is, and the copy keeps no link to it.
//!
//! A chat of their own is one of theirs outside every project, or one only they read in this project: that is the only way
//! what is said there gets to the others.

use orch_core::{
    EventDraft, ProjectReaders, ProjectRefusal, ProjectThreads, ThreadId, UserId, copied_artifacts,
    copied_person_files, copied_until, copy_into_project,
};
use orch_ports::{ArtifactError, PersonFiles, Ports, Principal, ThreadStore};
use uuid::Uuid;

use super::App;
use super::person_files::{key_of, port_error};
use super::project_agents::ProjectOpening;
use super::project_chats::ProjectThread;
use super::projects::SeenProject;
use crate::{AppError, Permission};

/// What a chat of a project begins with when it is a copy.
#[derive(Debug, Clone)]
pub(crate) struct CopiedChat {
    /// The chat it is a copy of.
    from: ThreadId,
    /// Whose that one is.
    owner: UserId,
    /// The copy's first events.
    pub(super) log: Vec<EventDraft>,
}

impl<P: Ports> App<P> {
    /// Copies the caller's own thread `from` into the project `id`, up to and with the message `until`, all of it without. The
    /// copy is with the agent a chat starts on when nobody is named, and nothing runs until somebody writes there.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`] for a chat that is not the caller's own. [`ProjectRefusal::Invalid`] for a temporary chat, a
    /// helper's, one where nothing was said, and an `until` that is no message of it. Those of
    /// [`create_project_thread`](Self::create_project_thread), and the file stores' failures.
    pub async fn copy_thread_to_project(
        &self,
        who: &Principal,
        id: &str,
        from: &str,
        until: Option<&str>,
        readers: ProjectReaders,
    ) -> Result<ProjectThread, AppError> {
        self.projects_for_change(who).await?;
        let SeenProject { project, me, .. } = self.get_project(who, id).await?;
        if !self.access(who).has(Permission::ThreadRead) {
            return Err(AppError::missing_permission(Permission::ThreadRead));
        }
        let from = Uuid::parse_str(from).map_err(|_| ProjectRefusal::NotFound)?;
        let mine = ProjectThreads::of(project.id, me.id, ProjectReaders::OnlyMe).owner();
        let thread = self
            .ports()
            .store()
            .get_thread(None, ThreadId(from))
            .await?
            .filter(|thread| thread.owner == who.user || thread.owner == mine)
            .ok_or(ProjectRefusal::NotFound)?;
        // a temporary chat is kept nowhere else, and a helper's is a part of another chat
        if thread.temporary || thread.child_of.is_some() {
            return Err(ProjectRefusal::Invalid("threadId").into());
        }
        let events = self.read_log(thread.id, thread.last_seq).await?;
        let copied = match until {
            Some(until) => copied_until(&events, until).ok_or(ProjectRefusal::Invalid("until"))?,
            None => &events,
        };
        let log = copy_into_project(copied, &thread.title, me.id);
        if log.is_empty() {
            return Err(ProjectRefusal::Invalid("threadId").into());
        }
        let agent = self.default_agent(who).await.ok_or(AppError::NotFound)?;
        let opening = ProjectOpening {
            copied: Some(CopiedChat {
                from: thread.id,
                owner: thread.owner,
                log,
            }),
            ..ProjectOpening::with_nobody_named(agent)
        };
        let title = Some(thread.title).filter(|title| !title.is_empty());
        let threads = ProjectThreads::of(project.id, me.id, readers);
        let made = self
            .open_titled(who, threads, me.id, opening, title)
            .await?;
        tracing::info!(project = %project.id, person = %me.id, readers = ?readers, "a chat was copied into a shared project");
        Ok(made)
    }

    /// Gives the chat `to` of the project's key `owner` the files its first events name. One the stores do not have does not
    /// open in the first chat either, and is left out.
    pub(super) async fn copy_files_into_project(
        &self,
        copied: &CopiedChat,
        owner: &UserId,
        to: ThreadId,
    ) -> Result<(), AppError> {
        self.copy_artifacts(copied.from, to, copied_artifacts(&copied.log))
            .await?;
        let files = self.ports().files();
        for sha256 in copied_person_files(&copied.log) {
            let from = key_of(&copied.owner, copied.from, &sha256)?;
            // one at a time: the bytes pass through here, because the project's files are not the person's
            match files.get(&from, self.attachment_limit()).await {
                Ok(Some((meta, bytes))) => files
                    .put(&key_of(owner, to, &sha256)?, bytes, &meta)
                    .await
                    .map_err(port_error)?,
                Ok(None) | Err(ArtifactError::NotFound | ArtifactError::NotConfigured) => {
                    tracing::debug!(from = %copied.from, %to, "a copied message names a file that is not kept; not copied");
                }
                Err(error) => return Err(port_error(error)),
            }
        }
        Ok(())
    }
}
