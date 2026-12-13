//! The `CloudAgents` port: a person's own cloud agents on the platform (ADR 0131). Create, list and
//! delete, each for one owner and never another.
//!
//! **The platform keeps the running agent; the orchestrator keeps a row.** An implementation keeps the
//! form in the agent it makes, so a list reads back the kind, the title, the description and the tool
//! servers. The orchestrator also keeps one row per agent in its own table `cloud_agents`
//! ([`CloudAgentStore`](crate::CloudAgentStore), ADR 0131, decision 3), so a row with no platform agent
//! is listed as `failed` and the person can delete it. The orchestrator never counts the agents.
//!
//! **The platform counts.** A create carries the person's limit when the deployment has one, and the
//! implementation refuses at that limit with [`CloudAgentsError::Limit`]. Without a limit it sends none;
//! the platform's own setting (none by default) then applies.
//!
//! **What an implementation owes:**
//! - an owner reaches their own agents alone: another owner's id is [`CloudAgentsError::NotFound`];
//! - a create of an id that exists is [`CloudAgentsError::Exists`], and changes nothing;
//! - a delete or an update of an absent agent is [`CloudAgentsError::NotFound`];
//! - an update keeps the id, and a form of another kind than the agent's is [`CloudAgentsError::Invalid`];
//! - nothing in an error, a log line or a `Debug` holds a person's account or the form's text.

use std::collections::BTreeSet;
use std::fmt;
use std::future::Future;

use orch_core::{
    AccountId, BoxError, Classify, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentState,
    ErrorClass,
};

use crate::AgentOwner;

/// A cloud agent as its owner's list shows it: what the platform's list of agents says, with no
/// instructions and no model (a read of one agent has them).
#[derive(Clone, PartialEq, Eq)]
pub struct CloudAgentRecord {
    /// Its id, which is its name on the platform.
    pub id: CloudAgentId,
    /// Its kind.
    pub kind: CloudAgentKind,
    /// The title it is listed with.
    pub title: String,
    /// What it does, in one line.
    pub description: String,
    /// The ids of the tool servers it has on every new thread.
    pub tool_servers: BTreeSet<String>,
    /// Where it is.
    pub state: CloudAgentState,
}

impl CloudAgentRecord {
    /// The record of a new agent made from `form`: `Starting`.
    pub fn starting(id: CloudAgentId, form: &CloudAgentForm) -> Self {
        CloudAgentRecord {
            id,
            kind: form.kind,
            title: form.title.clone(),
            description: form.description.clone(),
            tool_servers: form.tool_servers.clone(),
            state: CloudAgentState::Starting,
        }
    }
}

impl fmt::Debug for CloudAgentRecord {
    /// The id, the kind and the state; never the person's text.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloudAgentRecord")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

/// Why a call did not do what was asked.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CloudAgentsError {
    /// The owner has `in_use` agents and the limit is `limit`: no new one.
    #[error("the owner is at the limit of {limit} cloud agents")]
    Limit {
        /// The limit that applied.
        limit: u32,
        /// How many agents the owner has.
        in_use: u32,
    },
    /// No such agent of this owner.
    #[error("no such cloud agent")]
    NotFound,
    /// An agent of that id exists already.
    #[error("a cloud agent of that id exists")]
    Exists,
    /// The platform refused the orchestrator's credentials or its permission.
    #[error("the platform refused the orchestrator")]
    Refused,
    /// The platform refused the agent the form makes. Retrying cannot help.
    #[error("the platform refused the cloud agent's form")]
    Invalid,
    /// The platform could not be reached, or failed in a way that may pass.
    #[error("the platform is unavailable")]
    Unavailable {
        /// The driver's error.
        #[source]
        source: BoxError,
    },
}

impl CloudAgentsError {
    /// The platform is down or answered nonsense.
    pub fn unavailable(source: impl Into<BoxError>) -> Self {
        CloudAgentsError::Unavailable {
            source: source.into(),
        }
    }
}

impl Classify for CloudAgentsError {
    fn class(&self) -> ErrorClass {
        match self {
            CloudAgentsError::Limit { .. } => ErrorClass::Rejected,
            CloudAgentsError::NotFound => ErrorClass::NotFound,
            CloudAgentsError::Exists => ErrorClass::Conflict,
            CloudAgentsError::Refused => ErrorClass::Unauthenticated,
            CloudAgentsError::Invalid => ErrorClass::Invalid,
            CloudAgentsError::Unavailable { .. } => ErrorClass::Transient,
        }
    }
}

/// A person's own cloud agents. See the module's docs for what an implementation owes.
pub trait CloudAgents: Send + Sync + 'static {
    /// Makes the agent `id` of `owner` from `form`, charged to `account`. With `limit`, refuses when
    /// the owner already has that many. Answers at once, the agent `Starting`; it never waits.
    ///
    /// # Errors
    /// [`CloudAgentsError::Limit`], [`CloudAgentsError::Exists`], and the platform's failures.
    fn create(
        &self,
        owner: &AgentOwner,
        account: &AccountId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
        limit: Option<u32>,
    ) -> impl Future<Output = Result<CloudAgentRecord, CloudAgentsError>> + Send;

    /// The owner's agents, by id.
    ///
    /// # Errors
    /// The platform's failures.
    fn list(
        &self,
        owner: &AgentOwner,
    ) -> impl Future<Output = Result<Vec<CloudAgentRecord>, CloudAgentsError>> + Send;

    /// Changes the owner's agent `id`, charged to `account`, to `form` (ADR 0131, decision 11): the same agent, the same id,
    /// the new title, description, instructions, model and tool servers. The kind never changes: a
    /// form of another kind is [`CloudAgentsError::Invalid`]. Answers the agent as the list shows it.
    ///
    /// # Errors
    /// [`CloudAgentsError::NotFound`] when the owner has no such agent,
    /// [`CloudAgentsError::Invalid`] for another kind, and the platform's failures.
    fn update(
        &self,
        owner: &AgentOwner,
        account: &AccountId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
    ) -> impl Future<Output = Result<CloudAgentRecord, CloudAgentsError>> + Send;

    /// Deletes the owner's agent `id`. Its place under the limit is freed once it is gone.
    ///
    /// # Errors
    /// [`CloudAgentsError::NotFound`] when the owner has no such agent, and the platform's failures.
    fn delete(
        &self,
        owner: &AgentOwner,
        id: &CloudAgentId,
    ) -> impl Future<Output = Result<(), CloudAgentsError>> + Send;
}
