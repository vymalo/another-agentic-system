//! An in-memory store of sign-up invitations: the reference implementation of the conformance suite
//! (`signup_conformance!`). It keeps digests only, as the port does.

use std::sync::Arc;

use jiff::Timestamp;
use orch_cell::Cell;
use orch_core::UserId;

use crate::{
    Invitation, InvitationId, KeyDigest, MAX_LISTED_INVITATIONS, NewInvitation, SignupError,
    SignupInvites,
};

#[derive(Debug, Default)]
struct State {
    rows: Vec<(Invitation, KeyDigest)>,
    down: bool,
}

/// The in-memory [`SignupInvites`]. Cheap to clone: clones share the invitations.
#[derive(Debug, Clone, Default)]
pub struct MemorySignupInvites {
    state: Arc<Cell<State>>,
}

fn open(invitation: &Invitation, now: Timestamp) -> bool {
    invitation.redeemed.is_none() && invitation.revoked.is_none() && invitation.expires_at > now
}

impl MemorySignupInvites {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every call fail as a store that cannot be reached would until it is set up again.
    pub fn set_down(&self, down: bool) {
        self.state.with(|state| state.down = down);
    }

    fn up(&self) -> Result<&Cell<State>, SignupError> {
        if self.state.with(|state| state.down) {
            return Err(SignupError::unavailable(
                "the in-memory store was taken down",
            ));
        }
        Ok(self.state.as_ref())
    }

    /// Whether any kept digest equals `digest`: for a test that the token itself is not kept.
    pub fn holds_digest(&self, digest: &KeyDigest) -> bool {
        self.state
            .with(|state| state.rows.iter().any(|(_, d)| d == digest))
    }
}

impl SignupInvites for MemorySignupInvites {
    async fn insert(
        &self,
        invitation: &NewInvitation,
        max_open: usize,
    ) -> Result<Invitation, SignupError> {
        self.up()?.with(|state| {
            let now = invitation.issued_at;
            let count = state.rows.iter().filter(|(i, _)| open(i, now)).count();
            if count >= max_open {
                return Err(SignupError::TooMany { limit: max_open });
            }
            let made = Invitation {
                id: invitation.id,
                email: invitation.email.clone(),
                issued_by: invitation.issued_by.clone(),
                issued_at: invitation.issued_at,
                expires_at: invitation.expires_at,
                redeemed: None,
                revoked: None,
            };
            state.rows.push((made.clone(), invitation.digest.clone()));
            Ok(made)
        })
    }

    async fn digest_of(&self, id: InvitationId) -> Result<Option<KeyDigest>, SignupError> {
        Ok(self.up()?.with(|state| {
            state
                .rows
                .iter()
                .find(|(i, _)| i.id == id)
                .map(|(_, d)| d.clone())
        }))
    }

    async fn redeemable(
        &self,
        id: InvitationId,
        person: &UserId,
        now: Timestamp,
    ) -> Result<bool, SignupError> {
        Ok(self.up()?.with(|state| {
            state
                .rows
                .iter()
                .find(|(i, _)| i.id == id)
                .is_some_and(|(i, _)| open(i, now) && i.email == person.as_str())
        }))
    }

    async fn redeem(
        &self,
        id: InvitationId,
        person: &UserId,
        now: Timestamp,
    ) -> Result<bool, SignupError> {
        Ok(self.up()?.with(|state| {
            let Some((invitation, _)) = state.rows.iter_mut().find(|(i, _)| i.id == id) else {
                return false;
            };
            if !open(invitation, now) || invitation.email != person.as_str() {
                return false;
            }
            invitation.redeemed = Some((now, person.clone()));
            true
        }))
    }

    async fn is_admitted(&self, person: &UserId) -> Result<bool, SignupError> {
        Ok(self.up()?.with(|state| {
            state.rows.iter().any(|(i, _)| {
                i.revoked.is_none() && i.redeemed.as_ref().is_some_and(|(_, who)| who == person)
            })
        }))
    }

    async fn list(&self) -> Result<Vec<Invitation>, SignupError> {
        Ok(self.up()?.with(|state| {
            let mut all: Vec<Invitation> = state.rows.iter().map(|(i, _)| i.clone()).collect();
            all.sort_by(|a, b| b.issued_at.cmp(&a.issued_at).then(b.id.cmp(&a.id)));
            all.truncate(MAX_LISTED_INVITATIONS);
            all
        }))
    }

    async fn revoke(
        &self,
        id: InvitationId,
        by: &UserId,
        now: Timestamp,
    ) -> Result<bool, SignupError> {
        Ok(self.up()?.with(|state| {
            let Some((invitation, _)) = state.rows.iter_mut().find(|(i, _)| i.id == id) else {
                return false;
            };
            if invitation.revoked.is_some() {
                return false;
            }
            invitation.revoked = Some((now, by.clone()));
            true
        }))
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, SignupError> {
        Ok(self.up()?.with(|state| {
            let before = state.rows.len();
            state.rows.retain(|(i, _)| {
                i.email != person.as_str()
                    && !i.redeemed.as_ref().is_some_and(|(_, who)| who == person)
            });
            (before - state.rows.len()) as u64
        }))
    }
}
