//! The `CloudAgentSharing` port: who may use another person's cloud agent (ADR 0131, amendment 13).
//!
//! The creator of an agent makes an invitation. One person accepts it and is then a **member** of the
//! agent. Revoking the invitation ends the membership. Nobody else meets the agent, administrators
//! included.
//!
//! - **One row is one invitation, and the membership it became.** A revoked row is gone: there is no
//!   state in which a revoked invitation could still be read as a grant.
//! - **The code is never kept.** The application makes it, shows it once and hands the store its SHA-256
//!   digest.
//! - **Accepting is one decision.** Of any number of callers at once, one takes an open invitation.
//! - **The rows go with the agent.** Deleting the agent deletes its invitations and its members.
//! - **Nothing in an error, a log line or a `Debug` names a person, a label or a digest.**

use std::collections::BTreeSet;
use std::fmt;
use std::future::Future;

use orch_core::{CloudAgentForm, CloudAgentId, Timestamp, UserId};
use uuid::Uuid;

use crate::{CloudAgentStoreError, KeyDigest};

/// The most invitations of one agent that are open or accepted: the most members it can have.
pub const MAX_CLOUD_AGENT_INVITATIONS: usize = 50;

/// The id of an invitation to a cloud agent. It is not secret: the creator revokes by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CloudAgentInvitationId(pub Uuid);

/// An invitation to keep.
#[derive(Clone)]
pub struct NewCloudAgentInvitation {
    /// The id to give it.
    pub id: CloudAgentInvitationId,
    /// The creator's own note of whom it is for; never shown to the member.
    pub label: String,
    /// The SHA-256 digest of the code.
    pub digest: KeyDigest,
    /// When it is made.
    pub created_at: Timestamp,
    /// When it can no longer be accepted. A membership does not end then.
    pub expires_at: Timestamp,
}

/// An invitation as its creator reads it: never the code, its digest or who accepted it.
#[derive(Clone, PartialEq, Eq)]
pub struct CloudAgentInvitation {
    /// Its id.
    pub id: CloudAgentInvitationId,
    /// The creator's own note.
    pub label: String,
    /// When it was made.
    pub created_at: Timestamp,
    /// When it can no longer be accepted.
    pub expires_at: Timestamp,
    /// When a person accepted it; that person is a member since.
    pub accepted_at: Option<Timestamp>,
}

impl fmt::Debug for NewCloudAgentInvitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewCloudAgentInvitation")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for CloudAgentInvitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloudAgentInvitation")
            .field("id", &self.id)
            .field("accepted", &self.accepted_at.is_some())
            .finish_non_exhaustive()
    }
}

/// What became of an invitation to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteOutcome {
    /// It is kept.
    Kept,
    /// The caller has no agent of that id. Nothing is kept.
    NoAgent,
    /// The agent has as many open and accepted invitations as it may. Nothing is kept.
    Full,
}

/// The invitations to people's cloud agents, and the members they made.
pub trait CloudAgentSharing: Send + Sync + 'static {
    /// Keeps `invitation` to the agent `agent` of `owner`, when fewer than `max` of the agent's
    /// invitations are open or accepted. Expired ones nobody accepted are removed first. Creators at the
    /// same instant may overshoot `max` by their number: it bounds storage and is not a security check.
    ///
    /// # Errors
    /// The store's failures.
    fn invite(
        &self,
        owner: &UserId,
        agent: &CloudAgentId,
        invitation: &NewCloudAgentInvitation,
        max: usize,
    ) -> impl Future<Output = Result<InviteOutcome, CloudAgentStoreError>> + Send;

    /// The invitations to the agent `agent` of `owner`, oldest first, then by id. Empty when the owner has
    /// no such agent.
    ///
    /// # Errors
    /// The store's failures.
    fn invitations(
        &self,
        owner: &UserId,
        agent: &CloudAgentId,
    ) -> impl Future<Output = Result<Vec<CloudAgentInvitation>, CloudAgentStoreError>> + Send;

    /// Removes the invitation `id` to the agent `agent` of `owner`; `false` when there is none. A person who
    /// accepted it is out at once, whatever other invitation to the same agent they also accepted.
    ///
    /// # Errors
    /// The store's failures.
    fn revoke_invitation(
        &self,
        owner: &UserId,
        agent: &CloudAgentId,
        id: CloudAgentInvitationId,
    ) -> impl Future<Output = Result<bool, CloudAgentStoreError>> + Send;

    /// Makes `person` a member by the invitation whose digest is `digest`, and answers its agent.
    ///
    /// A person who is a member already keeps their membership and leaves an open invitation open. `None`
    /// is one answer for a digest nobody has, an invitation that is expired or another person's, and the
    /// agent's own creator.
    ///
    /// # Errors
    /// The store's failures.
    fn accept_invitation(
        &self,
        digest: &KeyDigest,
        person: &UserId,
        now: Timestamp,
    ) -> impl Future<Output = Result<Option<CloudAgentId>, CloudAgentStoreError>> + Send;

    /// The members of the agent `agent`, without its creator.
    ///
    /// # Errors
    /// The store's failures.
    fn members(
        &self,
        agent: &CloudAgentId,
    ) -> impl Future<Output = Result<BTreeSet<UserId>, CloudAgentStoreError>> + Send;

    /// The agents of other people that `person` is a member of, by id, each once.
    ///
    /// # Errors
    /// The store's failures.
    fn shared_with(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<Vec<(CloudAgentId, CloudAgentForm)>, CloudAgentStoreError>> + Send;

    /// Ends every membership of `person` (an account erase) and says how many rows went.
    ///
    /// # Errors
    /// The store's failures.
    fn forget_member(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<u64, CloudAgentStoreError>> + Send;
}
