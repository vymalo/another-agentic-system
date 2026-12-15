//! An in-memory store of seen roles: the reference implementation of the conformance suite
//! (`person_roles_conformance!`).

use std::collections::HashMap;
use std::sync::Arc;

use jiff::Timestamp;
use orch_cell::Cell;
use orch_core::UserId;

use crate::{PersonRoles, PersonRolesError, SeenRoles, normalise_roles};

#[derive(Debug, Default)]
struct State {
    rows: HashMap<UserId, (Vec<String>, Timestamp)>,
    down: bool,
}

/// The in-memory [`PersonRoles`]. Cheap to clone: clones share the rows.
#[derive(Debug, Clone, Default)]
pub struct MemoryPersonRoles {
    state: Arc<Cell<State>>,
}

impl MemoryPersonRoles {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every call fail as a store that cannot be reached would until it is set up again.
    pub fn set_down(&self, down: bool) {
        self.state.with(|state| state.down = down);
    }

    fn up(&self) -> Result<&Cell<State>, PersonRolesError> {
        if self.state.with(|state| state.down) {
            return Err(PersonRolesError::unavailable(
                "the in-memory store was taken down",
            ));
        }
        Ok(self.state.as_ref())
    }
}

impl PersonRoles for MemoryPersonRoles {
    async fn record(
        &self,
        person: &UserId,
        roles: &[String],
        now: Timestamp,
        stale_before: Timestamp,
    ) -> Result<bool, PersonRolesError> {
        let roles = normalise_roles(roles);
        Ok(self.up()?.with(|state| {
            if roles.is_empty() {
                return false;
            }
            if let Some((kept, at)) = state.rows.get(person)
                && *kept == roles
                && *at > stale_before
            {
                return false;
            }
            state.rows.insert(person.clone(), (roles, now));
            true
        }))
    }

    async fn current(&self, person: &UserId) -> Result<Option<SeenRoles>, PersonRolesError> {
        Ok(self.up()?.with(|state| {
            state.rows.get(person).map(|(roles, at)| SeenRoles {
                roles: roles.clone(),
                seen_at: *at,
            })
        }))
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, PersonRolesError> {
        Ok(self
            .up()?
            .with(|state| u64::from(state.rows.remove(person).is_some())))
    }
}
