use orch_cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

use orch_core::{CloudAgentForm, CloudAgentId, Timestamp, UserId};
use tokio::sync::{Mutex, OwnedMutexGuard};

use crate::{
    CloudAgentInvitation, CloudAgentInvitationId, CloudAgentSharing, CloudAgentStore,
    CloudAgentStoreError, InviteOutcome, KeyDigest, NewCloudAgentInvitation, StoredCloudAgent,
};

/// An invitation and the person who accepted it.
#[derive(Debug)]
struct Invited {
    agent: CloudAgentId,
    digest: KeyDigest,
    member: Option<UserId>,
    seen: CloudAgentInvitation,
}

#[derive(Debug, Default)]
struct State {
    rows: BTreeMap<(UserId, CloudAgentId), (CloudAgentForm, Timestamp)>,
    invited: Vec<Invited>,
    locks: HashMap<UserId, Arc<Mutex<()>>>,
    unavailable: bool,
}

/// An in-memory [`CloudAgentStore`]: the rows in a map, the lock a mutex per owner of this process.
/// Clones share the state.
#[derive(Debug, Clone, Default)]
pub struct MemoryCloudAgentStore {
    state: Arc<Cell<State>>,
}

impl MemoryCloudAgentStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the store down (`true`) or brings it back.
    pub fn set_unavailable(&self, unavailable: bool) {
        self.state.with(|s| s.unavailable = unavailable);
    }

    /// How many rows the store holds, of everybody.
    pub fn rows(&self) -> usize {
        self.state.with(|s| s.rows.len())
    }

    fn up(&self) -> Result<(), CloudAgentStoreError> {
        if self.state.with(|s| s.unavailable) {
            Err(CloudAgentStoreError::unavailable("the store is down"))
        } else {
            Ok(())
        }
    }
}

impl CloudAgentStore for MemoryCloudAgentStore {
    type Lock = OwnedMutexGuard<()>;

    async fn lock(
        &self,
        owner: &UserId,
        wait: Duration,
    ) -> Result<Self::Lock, CloudAgentStoreError> {
        self.up()?;
        let mutex = self
            .state
            .with(|s| Arc::clone(s.locks.entry(owner.clone()).or_default()));
        tokio::time::timeout(wait, mutex.lock_owned())
            .await
            .map_err(|_| CloudAgentStoreError::Busy)
    }

    async fn insert(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
        at: Timestamp,
    ) -> Result<(), CloudAgentStoreError> {
        self.up()?;
        self.state.with(|s| {
            let key = (owner.clone(), id.clone());
            if s.rows.contains_key(&key) {
                return Err(CloudAgentStoreError::Exists);
            }
            s.rows.insert(key, (form.clone(), at));
            Ok(())
        })
    }

    async fn update(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
    ) -> Result<bool, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.rows
                .get_mut(&(owner.clone(), id.clone()))
                .map(|(kept, _)| *kept = form.clone())
                .is_some()
        }))
    }

    async fn list(&self, owner: &UserId) -> Result<Vec<StoredCloudAgent>, CloudAgentStoreError> {
        self.up()?;
        let mut rows: Vec<StoredCloudAgent> = self.state.with(|s| {
            s.rows
                .iter()
                .filter(|((o, _), _)| o == owner)
                .map(|((_, id), (form, at))| StoredCloudAgent {
                    id: id.clone(),
                    form: form.clone(),
                    created_at: *at,
                })
                .collect()
        });
        rows.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
        Ok(rows)
    }

    async fn find(
        &self,
        id: &CloudAgentId,
    ) -> Result<Option<(UserId, CloudAgentForm)>, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.rows
                .iter()
                .find(|((_, row_id), _)| row_id == id)
                .map(|((owner, _), (form, _))| (owner.clone(), form.clone()))
        }))
    }

    async fn people(&self) -> Result<Vec<UserId>, CloudAgentStoreError> {
        self.up()?;
        let mut people: Vec<UserId> = self
            .state
            .with(|s| s.rows.keys().map(|(owner, _)| owner.clone()).collect());
        people.dedup();
        Ok(people)
    }

    async fn delete(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
    ) -> Result<bool, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            let gone = s.rows.remove(&(owner.clone(), id.clone())).is_some();
            if gone {
                s.invited.retain(|i| i.agent != *id);
            }
            gone
        }))
    }
}

impl CloudAgentSharing for MemoryCloudAgentStore {
    async fn invite(
        &self,
        owner: &UserId,
        agent: &CloudAgentId,
        invitation: &NewCloudAgentInvitation,
        max: usize,
    ) -> Result<InviteOutcome, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            if !s.rows.contains_key(&(owner.clone(), agent.clone())) {
                return InviteOutcome::NoAgent;
            }
            s.invited.retain(|i| {
                i.agent != *agent || i.member.is_some() || i.seen.expires_at > invitation.created_at
            });
            if s.invited.iter().filter(|i| i.agent == *agent).count() >= max {
                return InviteOutcome::Full;
            }
            s.invited.push(Invited {
                agent: agent.clone(),
                digest: invitation.digest.clone(),
                member: None,
                seen: CloudAgentInvitation {
                    id: invitation.id,
                    label: invitation.label.clone(),
                    created_at: invitation.created_at,
                    expires_at: invitation.expires_at,
                    accepted_at: None,
                },
            });
            InviteOutcome::Kept
        }))
    }

    async fn invitations(
        &self,
        owner: &UserId,
        agent: &CloudAgentId,
    ) -> Result<Vec<CloudAgentInvitation>, CloudAgentStoreError> {
        self.up()?;
        let mut listed: Vec<CloudAgentInvitation> = self.state.with(|s| {
            if !s.rows.contains_key(&(owner.clone(), agent.clone())) {
                return Vec::new();
            }
            s.invited
                .iter()
                .filter(|i| i.agent == *agent)
                .map(|i| i.seen.clone())
                .collect()
        });
        listed.sort_by_key(|i| (i.created_at, i.id));
        Ok(listed)
    }

    async fn revoke_invitation(
        &self,
        owner: &UserId,
        agent: &CloudAgentId,
        id: CloudAgentInvitationId,
    ) -> Result<bool, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            if !s.rows.contains_key(&(owner.clone(), agent.clone())) {
                return false;
            }
            let Some(member) = s
                .invited
                .iter()
                .find(|i| i.agent == *agent && i.seen.id == id)
                .map(|i| i.member.clone())
            else {
                return false;
            };
            s.invited.retain(|i| {
                i.agent != *agent || (i.seen.id != id && (member.is_none() || i.member != member))
            });
            true
        }))
    }

    async fn accept_invitation(
        &self,
        digest: &KeyDigest,
        person: &UserId,
        now: Timestamp,
    ) -> Result<Option<CloudAgentId>, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            let at = s.invited.iter().position(|i| i.digest == *digest)?;
            let agent = s.invited[at].agent.clone();
            if s.rows.contains_key(&(person.clone(), agent.clone())) {
                return None;
            }
            let member = s
                .invited
                .iter()
                .any(|i| i.agent == agent && i.member.as_ref() == Some(person));
            let row = &mut s.invited[at];
            if row.member.as_ref() == Some(person) {
                return Some(agent);
            }
            if row.member.is_some() || row.seen.expires_at <= now {
                return None;
            }
            if !member {
                row.member = Some(person.clone());
                row.seen.accepted_at = Some(now);
            }
            Some(agent)
        }))
    }

    async fn members(
        &self,
        agent: &CloudAgentId,
    ) -> Result<BTreeSet<UserId>, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            s.invited
                .iter()
                .filter(|i| i.agent == *agent)
                .filter_map(|i| i.member.clone())
                .collect()
        }))
    }

    async fn shared_with(
        &self,
        person: &UserId,
    ) -> Result<Vec<(CloudAgentId, CloudAgentForm)>, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            let agents: BTreeSet<&CloudAgentId> = s
                .invited
                .iter()
                .filter(|i| i.member.as_ref() == Some(person))
                .map(|i| &i.agent)
                .collect();
            agents
                .into_iter()
                .filter_map(|agent| {
                    s.rows
                        .iter()
                        .find(|((_, id), _)| id == agent)
                        .map(|((_, id), (form, _))| (id.clone(), form.clone()))
                })
                .collect()
        }))
    }

    async fn forget_member(&self, person: &UserId) -> Result<u64, CloudAgentStoreError> {
        self.up()?;
        Ok(self.state.with(|s| {
            let before = s.invited.len();
            s.invited.retain(|i| i.member.as_ref() != Some(person));
            (before - s.invited.len()) as u64
        }))
    }
}
