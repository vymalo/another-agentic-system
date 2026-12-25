//! The tool servers a thread may attach (ADR 0046): the listing, the checks and the commit of a thread's set.

use std::collections::BTreeSet;

use orch_core::{
    AgentId, CloudAgentId, Input, MAX_ATTACHED_SERVERS, ThreadId, ThreadRecord, ToolsError, UserId,
    check_servers,
};
use orch_ports::{AgentOwner, Ports, ThreadStore};
use orch_user_tools::{ToolServerInfo, is_own_server_id};

use super::{App, ApplyOutcome};
use crate::{AppError, Permission, Requester};

/// The most helper threads the store returns for one thread ([`ThreadStore::child_threads`]).
const CHILD_PAGE: usize = 1000;

/// Whether `agent` is a cloud agent that somebody other than `person` made. The id says whose it is, so a deleted one is
/// known too. An agent of the deployment's, or one a person added, is nobody's cloud agent.
pub(super) fn is_somebody_elses(agent: &AgentId, person: &UserId) -> bool {
    CloudAgentId::parse(agent.as_str())
        .is_ok_and(|id| id.owner() != AgentOwner::of(person).as_str())
}

impl<P: Ports> App<P> {
    /// The servers a person may attach, in the order the deployment lists them: what
    /// `GET /api/tool-servers` shows. It needs `thread.write`, as attaching does.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] for a person whose roles do not grant `thread.write`.
    pub fn list_tool_servers(&self, who: &impl Requester) -> Result<&[ToolServerInfo], AppError> {
        if !self.access(who).has(Permission::ThreadWrite) {
            return Err(AppError::missing_permission(Permission::ThreadWrite));
        }
        Ok(&self.cfg.tool_servers)
    }

    /// Sets the MCP servers attached to one of the person's threads, in any state of the thread
    /// (ADR 0024): `servers` is the whole set they want, by id. What differs from the set the
    /// thread has is logged as `tools_attached` and `tools_detached`; the same set is left as it is
    /// with no event. The set applies to the next message sent to the agent. Returns the thread as
    /// it is afterwards.
    ///
    /// Anyone who may act on the thread (`thread.write`) may attach, the servers the deployment
    /// offers for the thread's agent, and the thread **owner's own** servers (ADR 0046, `u-` ids)
    /// that are `ready`; a thread that keeps a server the deployment no longer lists, or one of the
    /// person's that needs a new key, may keep it.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not the person's, [`AppError::Forbidden`] without
    /// `thread.write`,
    /// [`AppError::Invalid`] for an id that is not one, and [`AppError::Unprocessable`] for a server
    /// that is unknown (a person's own server of somebody else's, one that does not exist and a
    /// deployment with people's servers off all read the same), not offered for the thread's agent,
    /// or more than [`MAX_ATTACHED_SERVERS`](orch_core::MAX_ATTACHED_SERVERS) servers. A server of
    /// the owner's that is not `ready` is [`UserToolRefusal::NotReady`](crate::UserToolRefusal::NotReady) (422 with a code);
    /// [`AppError::Store`] when the definitions cannot be read.
    pub async fn set_tools(
        &self,
        who: &impl Requester,
        id: ThreadId,
        servers: Vec<String>,
    ) -> Result<ThreadRecord, AppError> {
        let access = self.access(who);
        let record = self.writable_thread(&access, id).await?;
        // Attaching a server is for the agent that will use it (ADR 0045): a person who may no
        // longer use the thread's agent attaches nothing to it. Taking servers off is not
        // attaching, and a thread's owner can always do it.
        if servers
            .iter()
            .any(|server| !record.job.tools.contains(server))
        {
            self.may_invoke(&access, &record).await?;
        }
        let wanted = self
            .checked_tools(
                who,
                &record.owner,
                &record.target.agent_id,
                &record.job.tools,
                &servers,
            )
            .await?;
        if wanted == record.job.tools {
            return Ok(record);
        }
        let input = Input::SetTools {
            user: who.user().clone(),
            servers: wanted,
        };
        match self.apply(id, input, None, None, None).await? {
            ApplyOutcome::Applied { thread, .. } => Ok(thread),
            ApplyOutcome::Duplicate => Err(AppError::internal(
                "a tools change without an idempotency key was reported as a duplicate",
            )),
            ApplyOutcome::Fenced => Err(AppError::internal(
                "a commit without a lease was reported as fenced",
            )),
        }
    }

    /// Whether `agent` may reach what is its person's own from `thread`: nobody but the owner has written in it, nor in
    /// the thread its helper session came from, nor in any helper of theirs. The agent of all of them is one, and what a
    /// helper reads reaches its parent. A cloud agent somebody else made writes for its maker: where it leads the thread,
    /// an agent it asks may not. A thread the store cannot answer about may not.
    ///
    /// # Errors
    /// The store's failures.
    pub async fn is_the_owners_alone(
        &self,
        thread: &ThreadRecord,
        agent: &AgentId,
    ) -> Result<bool, AppError> {
        if *agent != thread.target.agent_id
            && is_somebody_elses(&thread.target.agent_id, &thread.owner)
        {
            return Ok(false);
        }
        let store = self.ports.store();
        let mut seen = BTreeSet::from([thread.id]);
        let mut top = thread.clone();
        while let Some(of) = &top.child_of {
            // a parent that is gone took what was known of its words with it
            let Some(parent) = store.get_thread(None, of.thread).await? else {
                return Ok(false);
            };
            if !seen.insert(parent.id) {
                break;
            }
            top = parent;
        }
        let mut read = BTreeSet::from([top.id]);
        let mut rest = vec![top];
        while let Some(next) = rest.pop() {
            if next.has_outside_words() {
                return Ok(false);
            }
            let children = store.child_threads(&next.owner, next.id).await?;
            // a full page may leave some out, and nothing is known of those
            if children.len() >= CHILD_PAGE {
                return Ok(false);
            }
            for child in children {
                if read.insert(child.id) {
                    rest.push(child);
                }
            }
        }
        Ok(true)
    }

    /// Whether the server `id` may be attached for `agent`: the deployment offers it for that
    /// agent, or does not list it at all (a thread keeps what it has).
    fn may_attach(&self, id: &str, agent: &AgentId) -> bool {
        self.cfg
            .tool_servers
            .iter()
            .find(|s| s.id == id)
            .is_none_or(|s| s.allows(agent))
    }

    /// `servers` as a thread's set, checked for a thread of `owner` talking to `agent` that has
    /// `current` attached: sorted and unique, each id of the right shape, no more than
    /// [`MAX_ATTACHED_SERVERS`], and every server that is **new** one the deployment lists for
    /// `agent`, or one of `owner`'s own that is `ready` (ADR 0046, decision 4: the thread's
    /// **owner** must own it, whoever asks). A server the thread has already is not checked again:
    /// a deployment that stopped listing it, or a server of the person's that needs a new key,
    /// leaves the thread its attachment, and a person can still detach it.
    ///
    /// The deployment's list is looked at first, so a deployment server whose id starts with `u-`
    /// (which the startup refuses while people's servers are on) is still its own with them off.
    /// A person's server has no list of agents: the restriction a deployment puts on one of its
    /// servers does not apply to it.
    pub(super) async fn checked_tools(
        &self,
        who: &impl Requester,
        owner: &UserId,
        agent: &AgentId,
        current: &[String],
        servers: &[String],
    ) -> Result<Vec<String>, AppError> {
        let set = check_servers(servers).map_err(|e| match e {
            ToolsError::BadId(_) => AppError::Invalid(e.to_string()),
            ToolsError::TooMany => AppError::Unprocessable(e.to_string()),
        })?;
        for id in set.iter().filter(|id| !current.contains(id)) {
            match self.cfg.tool_servers.iter().find(|s| &s.id == id) {
                None if is_own_server_id(id) => {
                    self.check_own_attach(who, owner, id).await?;
                }
                None => {
                    return Err(AppError::Unprocessable(format!(
                        "no server `{id}` is offered for attaching"
                    )));
                }
                Some(server) if server.per_agent => {
                    return Err(AppError::Unprocessable(format!(
                        "the server `{id}` belongs to the cloud agent that names it and is not attached to a thread"
                    )));
                }
                Some(server) if !server.allows(agent) => {
                    return Err(AppError::Unprocessable(format!(
                        "the server `{id}` is not offered for the agent {agent}"
                    )));
                }
                Some(_) => {}
            }
        }
        Ok(set)
    }

    /// The servers of `tools` a fork made for `owner`, talking to `agent`, carries (ADR 0046,
    /// decision 4): those `agent` may use (`may_attach`), and of a person's own servers those
    /// `owner` owns. The rest are detached in the fork's first events, so the fork's log and its
    /// thread agree. A server the deployment no longer lists is kept: a thread keeps its
    /// attachments.
    pub(super) async fn carried_tools(
        &self,
        owner: &UserId,
        agent: &AgentId,
        tools: &[String],
        may_use_own: bool,
    ) -> Result<Vec<String>, AppError> {
        let mut kept = Vec::with_capacity(tools.len());
        for id in tools.iter().filter(|id| self.may_attach(id, agent)) {
            let listed = self.cfg.tool_servers.iter().any(|s| &s.id == id);
            if !listed && is_own_server_id(id) {
                // a person's own server goes with the fork only if its new owner owns it and may
                // still use servers of their own (`tools.user.add`, ADR 0046 decision 4)
                if !may_use_own || !self.owns_user_tool_server(owner, id).await? {
                    continue;
                }
            }
            kept.push(id.clone());
        }
        Ok(kept)
    }

    /// The servers of `ids` that `agent` is told are attached (`attached` of the `thread-tools/v1`
    /// message): those the deployment lists and offers for `agent`, in the order of their ids, at
    /// most [`MAX_ATTACHED_SERVERS`]. A server the deployment no longer lists is not told.
    pub fn attached_for(&self, agent: &AgentId, ids: &[String]) -> Vec<orch_core::AttachedServer> {
        let mut told: Vec<orch_core::AttachedServer> = self
            .cfg
            .tool_servers
            .iter()
            .filter(|s| ids.contains(&s.id) && s.allows(agent))
            .map(ToolServerInfo::told)
            .collect();
        told.sort_by(|a, b| a.id.cmp(&b.id));
        told.truncate(MAX_ATTACHED_SERVERS);
        told
    }

    /// The servers of `tools` that stay on a thread whose owner may not use servers of their own:
    /// the deployment's, whatever their ids look like, and nothing else. `None` when that is all
    /// of them.
    pub(super) fn without_own_servers(&self, tools: &[String]) -> Option<Vec<String>> {
        let kept: Vec<String> = tools
            .iter()
            .filter(|id| {
                !is_own_server_id(id) || self.cfg.tool_servers.iter().any(|s| &s.id == *id)
            })
            .cloned()
            .collect();
        (kept.len() != tools.len()).then_some(kept)
    }
}
