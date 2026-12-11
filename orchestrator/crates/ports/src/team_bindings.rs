//! The A2A binding of each member of a team thread (ADR 0074, slice T1d).
//!
//! A thread has one binding, `a2a_bindings` keyed by `thread_id` ([`ThreadStore::get_binding`]):
//! one agent, one context, one task. A team thread has several primary agents, and **two members
//! never share an A2A context, a run or a working tree**. So a team keeps one binding **per
//! `(thread, member)`**, which says which agent the member runs and which A2A context and task its
//! turns bind to.
//!
//! # What a binding is
//!
//! It is the shape of the thread's own binding ([`AgentBinding`](crate::AgentBinding)) with a
//! member's name in its key, and it follows the same rule of adoption (ADR 0055): the first
//! message to a member names no context, and the binding **adopts, once**, the context the agent
//! answers in. A later, different context never replaces it.
//!
//! # What the store holds to
//!
//! - A binding belongs to a thread that exists; erasing the thread erases its bindings with it.
//! - A member has one agent: [`bind_member`](TeamBindingStore::bind_member) of a member that is
//!   bound to another agent is refused; the member is unbound first, which is what removing it
//!   from the team does.
//! - **No two members of a thread hold one context**: adopting a context another member of the
//!   thread already holds is refused, and nothing is written. The store keeps this, so a racing
//!   pair of turns cannot both win.
//!
//! The members' names are the core's ([`MemberName`](orch_core::MemberName)); the store keeps what
//! it is given and does not know the team's ledger. Nothing here is wired to the dispatcher yet.
//!
//! The port is not a supertrait of [`ThreadStore`](crate::ThreadStore): every adapter of the
//! three stores implements both, and a double that never holds a team need not.

use std::future::Future;

use orch_core::{AgentId, AgentTaskState, MemberName, ThreadId, Timestamp};

use crate::{BindingUpdate, StoreError};

/// The A2A binding of one member of a team thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberBinding {
    /// The thread.
    pub thread_id: ThreadId,
    /// The member.
    pub member: MemberName,
    /// The agent the member runs.
    pub agent_id: AgentId,
    /// The A2A context the member's tasks share, **as the agent assigned it**; `None` until the
    /// agent's first answer has been read (ADR 0055).
    pub context_id: Option<String>,
    /// The member's current or last task id.
    pub task_id: Option<String>,
    /// The last known state of that task.
    pub task_state: Option<AgentTaskState>,
    /// The revision of the agent that served the task.
    pub revision: Option<String>,
    /// When the binding was last written (the time the writer passed).
    pub updated_at: Timestamp,
}

/// The bindings of a team's members, one per `(thread, member)`.
///
/// Refusals use [`StoreError::NotFound`] (no such thread, or no such binding) and
/// [`StoreError::Refused`] with `member_agent_changed` or `context_taken`; the rest are the store's
/// own. The methods carry `_member` because the traits of an adapter share one namespace.
pub trait TeamBindingStore: Send + Sync + 'static {
    /// Binds `member` of `thread` to `agent`, with no context yet, written at `at`. The same member
    /// bound again to the same agent is the binding it has, unchanged.
    ///
    /// # Errors
    /// [`StoreError::NotFound`] when the thread does not exist, and
    /// [`StoreError::Refused`]`("member_agent_changed")` when the member is bound to another agent.
    fn bind_member(
        &self,
        thread: ThreadId,
        member: &MemberName,
        agent: &AgentId,
        at: Timestamp,
    ) -> impl Future<Output = Result<MemberBinding, StoreError>> + Send;

    /// The binding of `member` in `thread`.
    fn get_member_binding(
        &self,
        thread: ThreadId,
        member: &MemberName,
    ) -> impl Future<Output = Result<Option<MemberBinding>, StoreError>> + Send;

    /// Every binding of `thread`, ordered by member name (bytewise); empty for a thread that has
    /// none or does not exist.
    fn list_member_bindings(
        &self,
        thread: ThreadId,
    ) -> impl Future<Output = Result<Vec<MemberBinding>, StoreError>> + Send;

    /// Applies `update` to the binding of `member`, written at `at`: the context is **adopted once**
    /// (set only while the binding has none), and each other field that is `Some` replaces the
    /// stored one.
    ///
    /// # Errors
    /// [`StoreError::NotFound`] when the member has no binding, and
    /// [`StoreError::Refused`]`("context_taken")` when the context to adopt is held by another
    /// member of the thread; nothing is written then.
    fn update_member_binding(
        &self,
        thread: ThreadId,
        member: &MemberName,
        update: &BindingUpdate,
        at: Timestamp,
    ) -> impl Future<Output = Result<MemberBinding, StoreError>> + Send;

    /// Removes the binding of `member`, so that the name can be bound again, to any agent and with
    /// a context of its own. `true` when there was one; the second call is `false`.
    fn unbind_member(
        &self,
        thread: ThreadId,
        member: &MemberName,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send;
}

/// `Refused` text: the member is already bound to another agent.
pub const MEMBER_AGENT_CHANGED: &str = "member_agent_changed";

/// `Refused` text: another member of the thread holds the context.
pub const CONTEXT_TAKEN: &str = "context_taken";
