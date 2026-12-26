//! Who may use a person's cloud agent, and the invitations that decide it (ADR 0131, amendment 13).
//!
//! The creator invites; one person accepts an invitation and is a **member** until the creator revokes it.
//! Nobody else meets the agent, administrators included. The rows alone answer, never the platform, so a
//! process that serves no routes (a worker that fires a member's schedule) builds this too.
//!
//! Every answer about another person's agent that the caller may not use is
//! [`CloudAgentRefusal::NotFound`], the answer for an id that never existed (ADR 0039).

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use futures::future::BoxFuture;
use orch_core::{
    CloudAgentForm, CloudAgentId, CloudAgentKind, FormIssue, FormRule, Timestamp, UserId,
};
use orch_ports::{
    CloudAgentInvitation, CloudAgentInvitationId, CloudAgentSharing, CloudAgentStore,
    CloudAgentStoreError, InviteOutcome, KeyDigest, MAX_CLOUD_AGENT_INVITATIONS,
    NewCloudAgentInvitation,
};

use crate::cloud_agents::{CloudAgentMemberView, CloudAgentRefusal, store_error};
use crate::error::AppError;

/// How long an invitation can be accepted after it is made. A membership does not end with it.
pub const CLOUD_AGENT_INVITATION_DAYS: i64 = 7;
/// The most characters of an invitation's label.
pub const MAX_INVITATION_LABEL_CHARS: usize = 80;

/// What a person is to a cloud agent they may use (`getCloudAgentAccess`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudAgentAccess {
    /// The person made it.
    Owner,
    /// The person accepted an invitation that stands.
    Member,
}

impl CloudAgentAccess {
    /// The word the API writes.
    pub fn as_str(self) -> &'static str {
        match self {
            CloudAgentAccess::Owner => "owner",
            CloudAgentAccess::Member => "member",
        }
    }
}

type Answer<'a, T> = BoxFuture<'a, Result<T, CloudAgentStoreError>>;

/// The two ports of the rows, erased once.
trait Rows: Send + Sync {
    fn find<'a>(&'a self, id: &'a CloudAgentId) -> Answer<'a, Option<(UserId, CloudAgentForm)>>;
    fn invite<'a>(
        &'a self,
        owner: &'a UserId,
        agent: &'a CloudAgentId,
        invitation: &'a NewCloudAgentInvitation,
    ) -> Answer<'a, InviteOutcome>;
    fn invitations<'a>(
        &'a self,
        owner: &'a UserId,
        agent: &'a CloudAgentId,
    ) -> Answer<'a, Vec<CloudAgentInvitation>>;
    fn revoke<'a>(
        &'a self,
        owner: &'a UserId,
        agent: &'a CloudAgentId,
        id: CloudAgentInvitationId,
    ) -> Answer<'a, bool>;
    fn accept<'a>(
        &'a self,
        digest: &'a KeyDigest,
        person: &'a UserId,
        now: Timestamp,
    ) -> Answer<'a, Option<CloudAgentId>>;
    fn members<'a>(&'a self, agent: &'a CloudAgentId) -> Answer<'a, BTreeSet<UserId>>;
    fn shared_with<'a>(
        &'a self,
        person: &'a UserId,
    ) -> Answer<'a, Vec<(CloudAgentId, CloudAgentForm)>>;
    fn forget<'a>(&'a self, person: &'a UserId) -> Answer<'a, u64>;
}

impl<S: CloudAgentStore + CloudAgentSharing> Rows for S {
    fn find<'a>(&'a self, id: &'a CloudAgentId) -> Answer<'a, Option<(UserId, CloudAgentForm)>> {
        Box::pin(CloudAgentStore::find(self, id))
    }

    fn invite<'a>(
        &'a self,
        owner: &'a UserId,
        agent: &'a CloudAgentId,
        invitation: &'a NewCloudAgentInvitation,
    ) -> Answer<'a, InviteOutcome> {
        Box::pin(CloudAgentSharing::invite(
            self,
            owner,
            agent,
            invitation,
            MAX_CLOUD_AGENT_INVITATIONS,
        ))
    }

    fn invitations<'a>(
        &'a self,
        owner: &'a UserId,
        agent: &'a CloudAgentId,
    ) -> Answer<'a, Vec<CloudAgentInvitation>> {
        Box::pin(CloudAgentSharing::invitations(self, owner, agent))
    }

    fn revoke<'a>(
        &'a self,
        owner: &'a UserId,
        agent: &'a CloudAgentId,
        id: CloudAgentInvitationId,
    ) -> Answer<'a, bool> {
        Box::pin(self.revoke_invitation(owner, agent, id))
    }

    fn accept<'a>(
        &'a self,
        digest: &'a KeyDigest,
        person: &'a UserId,
        now: Timestamp,
    ) -> Answer<'a, Option<CloudAgentId>> {
        Box::pin(self.accept_invitation(digest, person, now))
    }

    fn members<'a>(&'a self, agent: &'a CloudAgentId) -> Answer<'a, BTreeSet<UserId>> {
        Box::pin(CloudAgentSharing::members(self, agent))
    }

    fn shared_with<'a>(
        &'a self,
        person: &'a UserId,
    ) -> Answer<'a, Vec<(CloudAgentId, CloudAgentForm)>> {
        Box::pin(CloudAgentSharing::shared_with(self, person))
    }

    fn forget<'a>(&'a self, person: &'a UserId) -> Answer<'a, u64> {
        Box::pin(self.forget_member(person))
    }
}

/// The sharing of cloud agents, over the rows alone. Cheap to clone.
#[derive(Clone)]
pub struct KombiSharing {
    rows: Arc<dyn Rows>,
}

impl fmt::Debug for KombiSharing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KombiSharing")
    }
}

/// An id that is no cloud agent's is an id that never existed.
fn agent_id(id: &str) -> Result<CloudAgentId, AppError> {
    CloudAgentId::parse(id).map_err(|_| CloudAgentRefusal::NotFound.into())
}

/// Whether a creator may invite people to an agent of this kind, which never changes after it is made.
///
/// A coder clones, commits and pushes with its creator's GitHub App for whoever asks: nothing the platform
/// configures makes it ask GitHub what the person may do. So a member could change the creator's repositories.
fn shareable(kind: CloudAgentKind) -> bool {
    match kind {
        CloudAgentKind::Folder => true,
        CloudAgentKind::Coder => false,
    }
}

/// Whether a creator may lend an agent to a shared project (ADR 0139): one they may invite people to, and that does not run
/// on a model key of theirs.
pub(crate) fn is_lendable(form: &CloudAgentForm) -> bool {
    shareable(form.kind) && !orch_core::is_own_model(&form.model)
}

/// The creator's note as it is kept: trimmed, one line, at most [`MAX_INVITATION_LABEL_CHARS`].
fn label_of(raw: &str) -> Result<String, AppError> {
    let label = raw.trim();
    let broken = if label.chars().count() > MAX_INVITATION_LABEL_CHARS {
        Some(FormRule::TooLong)
    } else if label.chars().any(char::is_control) {
        Some(FormRule::ControlCharacter)
    } else {
        None
    };
    match broken {
        None => Ok(label.to_owned()),
        Some(rule) => Err(CloudAgentRefusal::Invalid(vec![FormIssue {
            field: "label".to_owned(),
            rule,
        }])
        .into()),
    }
}

impl KombiSharing {
    /// The sharing over the store of cloud agents and their invitations.
    pub fn new<S: CloudAgentStore + CloudAgentSharing>(store: S) -> Self {
        KombiSharing {
            rows: Arc::new(store),
        }
    }

    /// What `person` is to the agent `id`.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::NotFound`] for anybody who is neither its creator nor a member, and the store's
    /// failures.
    pub async fn access(&self, person: &UserId, id: &str) -> Result<CloudAgentAccess, AppError> {
        let id = agent_id(id)?;
        let (owner, _) = self
            .rows
            .find(&id)
            .await
            .map_err(store_error)?
            .ok_or(CloudAgentRefusal::NotFound)?;
        if owner == *person {
            return Ok(CloudAgentAccess::Owner);
        }
        if self.members(&id).await?.contains(person) {
            return Ok(CloudAgentAccess::Member);
        }
        Err(CloudAgentRefusal::NotFound.into())
    }

    /// The form of the agent `id`, when `owner` made it.
    ///
    /// # Errors
    /// The store's failures.
    pub(crate) async fn form_of(
        &self,
        owner: &UserId,
        id: &str,
    ) -> Result<Option<CloudAgentForm>, AppError> {
        let Ok(id) = CloudAgentId::parse(id) else {
            return Ok(None);
        };
        let found = self.rows.find(&id).await.map_err(store_error)?;
        Ok(found.and_then(|(maker, form)| (maker == *owner).then_some(form)))
    }

    /// Keeps an invitation of `owner` to their agent `agent`, whose code has the digest `digest`.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::NotFound`] for an agent that is not the caller's,
    /// [`CloudAgentRefusal::Invalid`] for a label that breaks its rule,
    /// [`CloudAgentRefusal::NotShareable`] for a coder, [`CloudAgentRefusal::InvitationLimit`], and the
    /// store's failures.
    pub(crate) async fn invite(
        &self,
        owner: &UserId,
        agent: &str,
        label: &str,
        id: CloudAgentInvitationId,
        digest: KeyDigest,
        now: Timestamp,
    ) -> Result<CloudAgentInvitation, AppError> {
        let agent = agent_id(agent)?;
        let (creator, form) = self
            .rows
            .find(&agent)
            .await
            .map_err(store_error)?
            .ok_or(CloudAgentRefusal::NotFound)?;
        if creator != *owner {
            return Err(CloudAgentRefusal::NotFound.into());
        }
        if !shareable(form.kind) {
            return Err(CloudAgentRefusal::NotShareable.into());
        }
        let expires_at = now
            .checked_add(jiff::SignedDuration::from_hours(
                CLOUD_AGENT_INVITATION_DAYS * 24,
            ))
            .map_err(|_| AppError::internal("the end of an invitation is out of range"))?;
        let new = NewCloudAgentInvitation {
            id,
            label: label_of(label)?,
            digest,
            created_at: now,
            expires_at,
        };
        match self
            .rows
            .invite(owner, &agent, &new)
            .await
            .map_err(store_error)?
        {
            InviteOutcome::Kept => Ok(CloudAgentInvitation {
                id: new.id,
                label: new.label,
                created_at: new.created_at,
                expires_at: new.expires_at,
                accepted_at: None,
            }),
            InviteOutcome::NoAgent => Err(CloudAgentRefusal::NotFound.into()),
            InviteOutcome::Full => Err(CloudAgentRefusal::InvitationLimit.into()),
        }
    }

    /// The invitations of `owner` to their agent `agent`, oldest first.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::NotFound`] for an agent that is not the caller's, and the store's failures.
    pub(crate) async fn invitations(
        &self,
        owner: &UserId,
        agent: &str,
    ) -> Result<Vec<CloudAgentInvitation>, AppError> {
        // a member may use the agent, and does not see who else was invited
        if self.access(owner, agent).await? != CloudAgentAccess::Owner {
            return Err(CloudAgentRefusal::NotFound.into());
        }
        self.rows
            .invitations(owner, &agent_id(agent)?)
            .await
            .map_err(store_error)
    }

    /// Revokes the invitation `id` of `owner` to their agent `agent`. Who accepted it is out at once.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::InvitationNotFound`] when the caller has none of that id, and the store's
    /// failures.
    pub(crate) async fn revoke(
        &self,
        owner: &UserId,
        agent: &str,
        id: &str,
    ) -> Result<(), AppError> {
        let id = uuid::Uuid::parse_str(id).map_err(|_| CloudAgentRefusal::InvitationNotFound)?;
        let gone = self
            .rows
            .revoke(owner, &agent_id(agent)?, CloudAgentInvitationId(id))
            .await
            .map_err(store_error)?;
        if gone {
            Ok(())
        } else {
            Err(CloudAgentRefusal::InvitationNotFound.into())
        }
    }

    /// Makes `person` a member by the code whose digest is `digest`, and answers the agent as a member sees
    /// it.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::InvitationNotFound`], one answer for a code nobody made, one that is expired,
    /// revoked or taken, and the creator's own; and the store's failures.
    pub(crate) async fn accept(
        &self,
        person: &UserId,
        digest: &KeyDigest,
        now: Timestamp,
    ) -> Result<CloudAgentMemberView, AppError> {
        let id = self
            .rows
            .accept(digest, person, now)
            .await
            .map_err(store_error)?
            .ok_or(CloudAgentRefusal::InvitationNotFound)?;
        let (_, form) = self
            .rows
            .find(&id)
            .await
            .map_err(store_error)?
            .ok_or(CloudAgentRefusal::InvitationNotFound)?;
        Ok(CloudAgentMemberView::of(id, &form))
    }

    /// The agents other people share with `person`, as a member sees them, by id.
    ///
    /// # Errors
    /// The store's failures.
    pub(crate) async fn shared_with(
        &self,
        person: &UserId,
    ) -> Result<Vec<CloudAgentMemberView>, AppError> {
        Ok(self
            .rows
            .shared_with(person)
            .await
            .map_err(store_error)?
            .into_iter()
            .map(|(id, form)| CloudAgentMemberView::of(id, &form))
            .collect())
    }

    /// The members of the agent `id`, without its creator.
    pub(crate) async fn members(&self, id: &CloudAgentId) -> Result<BTreeSet<UserId>, AppError> {
        self.rows.members(id).await.map_err(store_error)
    }

    /// Ends every membership of `person` and says how many there were (an account erase).
    pub(crate) async fn forget(&self, person: &UserId) -> Result<u64, AppError> {
        self.rows.forget(person).await.map_err(store_error)
    }
}
