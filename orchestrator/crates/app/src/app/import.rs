//! Importing a conversation from a file (`docs/api/thread-import-v1.md`, slice I1): the person's own
//! Export JSON becomes a new thread, `done`, that an agent continues with the person's next message.
//!
//! The file is data (`orch_core::read_export` keeps only the words and bounds them). The checks are
//! those of making a thread: `thread.write`, `agent.invoke` for the agent, the kill switch and the
//! sign-up gate. No message is sent, so no run, token or `messages` rule is spent.

use orch_core::{
    AgentId, AgentTarget, ImportError, SOURCE_EXPORT, ThreadId, ThreadImportedData, import_commit,
    read_export,
};
use orch_ports::{Clock, IdGen, NewThreadRecord, Ports, ThreadStore, Topic};

use super::App;
use crate::{AppError, Permission, Requester, Resource};

/// What an import made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedThread {
    /// The new thread.
    pub thread_id: ThreadId,
    /// The turns it holds.
    pub turns: u32,
    /// Older turns left out, because the file held more than the bound.
    pub omitted: u32,
    /// Turns cut to the bound of one turn.
    pub cut: u32,
    /// The file said its log was cut short when it was exported.
    pub truncated: bool,
}

impl From<ImportError> for AppError {
    fn from(e: ImportError) -> Self {
        AppError::Invalid(e.to_string())
    }
}

impl<P: Ports> App<P> {
    /// Makes a new thread of the conversation in `file` (an export of a thread), addressed to `agent`.
    ///
    /// # Errors
    /// [`AppError::Invalid`] for a file that is not an export, is over `MAX_IMPORT_BYTES` or holds
    /// no message; [`AppError::Forbidden`] and [`AppError::NotFound`] as for making a thread.
    pub async fn import_thread(
        &self,
        who: &impl Requester,
        agent: &AgentId,
        title: Option<&str>,
        file: &[u8],
    ) -> Result<ImportedThread, AppError> {
        let user = who.user();
        let access = self.access(who);
        access
            .check(Permission::ThreadWrite, &Resource::Anything)
            .map_err(|_| AppError::missing_permission(Permission::ThreadWrite))?;
        let read = read_export(file)?;
        let target = AgentTarget {
            agent_id: self.agents.canonical(agent),
            release: None,
        };
        self.validate_target(&access, &target).await?;
        self.check_block(&access, who).await?;
        self.check_signup(&access, who).await?;
        let title = match title.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) if t.chars().count() > super::MAX_TITLE_CHARS => {
                return Err(AppError::Invalid(format!(
                    "title must be at most {} characters",
                    super::MAX_TITLE_CHARS
                )));
            }
            Some(t) => t.to_owned(),
            None => read
                .title
                .clone()
                .unwrap_or_else(|| "Imported conversation".to_owned()),
        };
        let gate = self.resolve_gate(&target.agent_id, None)?;
        self.check_own_agent_proof(&access, who, &target.agent_id)
            .await?;
        let route = self.ensure_own_agent(user, &target.agent_id).await?;
        let started = self
            .check_sandbox(&access, who, &target.agent_id, route.as_ref())
            .await?;
        let id = ThreadId(self.ports.ids().new_id());
        let now = self.ports.clock().now();
        let turns = u32::try_from(read.turns.len()).unwrap_or(u32::MAX);
        let data = ThreadImportedData {
            source: SOURCE_EXPORT.to_owned(),
            title: title.clone(),
            turns: read.turns,
            omitted: read.omitted,
            cut: read.cut,
            truncated: read.truncated,
        };
        let (mut next, cmds) = import_commit(user, data, gate);
        next.job.route = route;
        started.keep_on(&mut next.job);
        // the file is not signed: whoever made it may have written anything in it
        next.job.outside_words = true;
        let job = (next.job != orch_core::Job::default()).then_some(next.job);
        let commit = self.build_commit(&target, next.state, job, cmds, None, None, now);
        let new = NewThreadRecord {
            id,
            owner: user.clone(),
            title,
            description: None,
            target,
            context_id: None,
            rail_parent: None,
            child_of: None,
            // an imported conversation is kept like any other thread (docs/api/temporary-chat-v1.md)
            temporary: false,
            main: false,
            hook: None,
            now,
        };
        let (thread, events) = self.ports.store().create_thread(new, commit).await?;
        self.count_clients(Some(who.edge_client().and_then(|c| c.kind)), &events);
        self.notify(Topic::Thread(id)).await;
        Ok(ImportedThread {
            thread_id: thread.id,
            turns,
            omitted: read.omitted,
            cut: read.cut,
            truncated: read.truncated,
        })
    }
}
