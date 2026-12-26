//! The procedures that share a person's cloud agent, as methods of the application (ADR 0131, amendment
//! 13), and what the registry's entries become once the members are read. See
//! [`KombiSharing`] for the rules.
//!
//! **The code of an invitation** is `kinv_` and 256 random bits. It is shown once, in the answer that made
//! it; the store keeps its SHA-256 digest.

use std::collections::BTreeSet;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orch_core::{
    AgentId, CloudAgentId, CloudAgentRole, ProjectThreads, ThreadRecord, UserId, report,
};
use orch_ports::{
    AgentAudience, AgentListing, AgentRegistry, Clock, CloudAgentInvitation,
    CloudAgentInvitationId, IdGen, Ports, Principal, RegistryEntry,
};
use secrecy::{ExposeSecret, SecretString};

use super::App;
use super::signup::digest_of;
use crate::Permission;
use crate::cloud_agent_sharing::{CloudAgentAccess, KombiSharing};
use crate::cloud_agents::{CloudAgentMemberView, CloudAgentRefusal};
use crate::error::AppError;

/// The prefix of a code, so that a leaked one can be recognised by a scanner.
const CODE_PREFIX: &str = "kinv_";
/// The characters of a code: the prefix, and 32 bytes of unpadded base64url.
const CODE_CHARS: usize = 48;

/// An invitation just made: the only value that holds its code. `Debug` shows nothing of the code.
#[derive(Debug)]
pub struct IssuedCloudAgentInvitation {
    /// What the store keeps.
    pub invitation: CloudAgentInvitation,
    code: SecretString,
}

impl IssuedCloudAgentInvitation {
    /// The code, to be written into the one answer that shows it.
    pub fn code(&self) -> &str {
        self.code.expose_secret()
    }
}

fn make_code(ids: &impl IdGen) -> SecretString {
    let mut bytes = [0_u8; 32];
    bytes[..16].copy_from_slice(&ids.new_token_bytes());
    bytes[16..].copy_from_slice(&ids.new_token_bytes());
    SecretString::from(format!("{CODE_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes)))
}

impl<P: Ports> App<P> {
    fn kombi_sharing(&self) -> Result<&KombiSharing, AppError> {
        self.cfg
            .kombi_sharing
            .as_ref()
            .ok_or_else(|| CloudAgentRefusal::Off.into())
    }

    /// `getCloudAgentAccess`: what the caller is to the agent `id`, their creator or a member.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::NotFound`] for everybody else, administrators included;
    /// [`CloudAgentRefusal::Off`] with no `cloudAgents` section; the store's failures.
    pub async fn cloud_agent_access(
        &self,
        who: &Principal,
        id: &str,
    ) -> Result<CloudAgentAccess, AppError> {
        self.kombi_sharing()?.access(&who.user, id).await
    }

    /// `createCloudAgentInvitation`: an invitation to the caller's agent `id`, with its code, shown once.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] for an API key;
    /// [`CloudAgentRefusal::NotFound`], [`CloudAgentRefusal::Invalid`] (`label`),
    /// [`CloudAgentRefusal::NotShareable`] for a coder, [`CloudAgentRefusal::InvitationLimit`], [`CloudAgentRefusal::Off`], and the store's failures.
    pub async fn create_cloud_agent_invitation(
        &self,
        who: &Principal,
        id: &str,
        label: &str,
    ) -> Result<IssuedCloudAgentInvitation, AppError> {
        let sharing = self.sharing_by_a_person(who)?;
        let code = make_code(self.ports().ids());
        let invitation = sharing
            .invite(
                &who.user,
                id,
                label,
                CloudAgentInvitationId(self.ports().ids().new_id()),
                digest_of(code.expose_secret())?,
                self.ports().clock().now(),
            )
            .await?;
        Ok(IssuedCloudAgentInvitation { invitation, code })
    }

    /// `listCloudAgentInvitations`: the invitations to the caller's agent `id`, oldest first.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] for an API key;
    /// [`CloudAgentRefusal::NotFound`] for an agent that is not the caller's, a member's included;
    /// [`CloudAgentRefusal::Off`]; the store's failures.
    pub async fn list_cloud_agent_invitations(
        &self,
        who: &Principal,
        id: &str,
    ) -> Result<Vec<CloudAgentInvitation>, AppError> {
        self.sharing_by_a_person(who)?
            .invitations(&who.user, id)
            .await
    }

    /// `revokeCloudAgentInvitation`: ends an invitation to the caller's agent `id`. The person who accepted
    /// it is out at their next call.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] for an API key;
    /// [`CloudAgentRefusal::InvitationNotFound`], [`CloudAgentRefusal::Off`], and the store's failures.
    pub async fn revoke_cloud_agent_invitation(
        &self,
        who: &Principal,
        id: &str,
        invitation: &str,
    ) -> Result<(), AppError> {
        self.sharing_by_a_person(who)?
            .revoke(&who.user, id, invitation)
            .await
    }

    /// `acceptCloudAgentInvitation`: makes the caller a member by `code`.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] for an API key;
    /// [`CloudAgentRefusal::InvitationNotFound`], one answer for every code that opens nothing for the
    /// caller; [`CloudAgentRefusal::Off`]; the store's failures.
    pub async fn accept_cloud_agent_invitation(
        &self,
        who: &Principal,
        code: &str,
    ) -> Result<CloudAgentMemberView, AppError> {
        let sharing = self.sharing_by_a_person(who)?;
        if code.len() != CODE_CHARS || !code.starts_with(CODE_PREFIX) {
            return Err(CloudAgentRefusal::InvitationNotFound.into());
        }
        sharing
            .accept(&who.user, &digest_of(code)?, self.ports().clock().now())
            .await
    }

    /// `listSharedCloudAgents`: the agents other people share with the caller, as a member sees them.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::Off`], and the store's failures.
    pub async fn list_shared_cloud_agents(
        &self,
        who: &Principal,
    ) -> Result<Vec<CloudAgentMemberView>, AppError> {
        self.kombi_sharing()?.shared_with(&who.user).await
    }

    /// Who may share or accept: a person, never an API key. A membership outlives the key that made it, so a
    /// leaked key would let its holder in for good.
    fn sharing_by_a_person(&self, who: &Principal) -> Result<&KombiSharing, AppError> {
        let sharing = self.kombi_sharing()?;
        if self.access(who).is_api_key() {
            return Err(AppError::Forbidden {
                permission: Permission::AgentInvoke,
                detail: "an API key does not share a cloud agent or accept an invitation"
                    .to_owned(),
            });
        }
        Ok(sharing)
    }

    /// The person of `thread` may still use the agent `agent`, asked just before something is sent to it: a member whose
    /// invitation is revoked may have a message, a turn of a team or an ask that waits. In a chat of a shared
    /// project the project must have the agent now, its maker's own chat there included (ADR 0139). Reads the
    /// registry only for the id of a cloud agent.
    ///
    /// # Errors
    /// [`CloudAgentRefusal::NotFound`] when they may not; what [`App::resolve_agent`] fails with.
    pub(crate) async fn check_still_invited(
        &self,
        thread: &ThreadRecord,
        agent: &AgentId,
    ) -> Result<(), AppError> {
        let Ok(id) = CloudAgentId::parse(self.canonical_agent(agent).as_str()) else {
            return Ok(());
        };
        if ProjectThreads::is_key(&thread.owner) {
            return if self.is_lent(thread, &id).await? {
                Ok(())
            } else {
                Err(CloudAgentRefusal::NotFound.into())
            };
        }
        match self.resolve_agent(agent).await? {
            Some(entry) if entry.audience.shuts_out(&thread.owner) => {
                Err(CloudAgentRefusal::NotFound.into())
            }
            Some(_) | None => Ok(()),
        }
    }

    /// `entry` with the members of a cloud agent let in, as the rows say now. An entry of any other agent is
    /// as it was, and so is one of a deployment that shares none.
    pub(super) async fn with_members(
        &self,
        mut entry: RegistryEntry,
    ) -> Result<RegistryEntry, AppError> {
        let Some(sharing) = &self.cfg.kombi_sharing else {
            return Ok(entry);
        };
        if let AgentAudience::Owner(owner) = &entry.audience
            && let Ok(id) = CloudAgentId::parse(entry.endpoint.id.as_str())
        {
            let members = sharing.members(&id).await?;
            if !members.is_empty() {
                entry.audience = AgentAudience::Shared {
                    owner: owner.clone(),
                    members,
                };
            }
        }
        Ok(entry)
    }

    /// The registry's listing for `person`: the agents shared with them let them in, and the second value is
    /// the ids of those that are assistants. When the rows cannot be read nothing is let in, and the rest of
    /// the list is served.
    pub(super) async fn listing_for(&self, person: &UserId) -> (AgentListing, BTreeSet<String>) {
        let mut listing = self.ports().registry().list().await;
        let Some(sharing) = &self.cfg.kombi_sharing else {
            return (listing, BTreeSet::new());
        };
        let shared = sharing.shared_with(person).await.unwrap_or_else(|e| {
            tracing::warn!(error = %report(&e), "the cloud agents shared with the person could not be read; they are not listed");
            Vec::new()
        });
        if shared.is_empty() {
            return (listing, BTreeSet::new());
        }
        let ids: BTreeSet<&str> = shared.iter().map(|a| a.id.as_str()).collect();
        for entry in &mut listing.entries {
            if let AgentAudience::Owner(owner) = &entry.audience
                && ids.contains(entry.endpoint.id.as_str())
            {
                entry.audience = AgentAudience::Shared {
                    owner: owner.clone(),
                    members: BTreeSet::from([person.clone()]),
                };
            }
        }
        let assistants = shared
            .iter()
            .filter(|a| a.role == CloudAgentRole::Assistant)
            .map(|a| a.id.to_string())
            .collect();
        (listing, assistants)
    }

    /// Ends the memberships of `owner` for an account erase, whether or not the deployment still offers
    /// cloud agents, and says how many there were.
    pub(super) async fn erase_kombi_memberships_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let kept = self.cfg.erase_stores.as_ref().map(|s| &s.sharing);
        match kept.or(self.cfg.kombi_sharing.as_ref()) {
            Some(sharing) => sharing.forget(owner).await,
            None => Ok(0),
        }
    }
}
