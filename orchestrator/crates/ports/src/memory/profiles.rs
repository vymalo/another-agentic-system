//! An in-memory store of profile assignments: the reference implementation of the conformance suite
//! (`profiles_conformance!`).

use std::sync::Arc;

use orch_cell::Cell;
use orch_core::UserId;

use crate::{Assignment, MAX_LISTED_ASSIGNMENTS, NewAssignment, ProfileAssignments, ProfileError};

#[derive(Debug, Default)]
struct State {
    rows: Vec<Assignment>,
    down: bool,
}

/// The in-memory [`ProfileAssignments`]. Cheap to clone: clones share the rows.
#[derive(Debug, Clone, Default)]
pub struct MemoryProfileAssignments {
    state: Arc<Cell<State>>,
}

impl MemoryProfileAssignments {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every call fail as a store that cannot be reached would until it is set up again.
    pub fn set_down(&self, down: bool) {
        self.state.with(|state| state.down = down);
    }

    fn up(&self) -> Result<&Cell<State>, ProfileError> {
        if self.state.with(|state| state.down) {
            return Err(ProfileError::unavailable(
                "the in-memory store was taken down",
            ));
        }
        Ok(self.state.as_ref())
    }
}

impl ProfileAssignments for MemoryProfileAssignments {
    async fn assign(&self, assignment: &NewAssignment) -> Result<(), ProfileError> {
        self.up()?.with(|state| {
            state.rows.retain(|r| r.person != assignment.person);
            state.rows.push(Assignment {
                person: assignment.person.clone(),
                profile: assignment.profile.clone(),
                assigned_by: assignment.by.clone(),
                assigned_at: assignment.at,
            });
        });
        Ok(())
    }

    async fn get(&self, person: &UserId) -> Result<Option<String>, ProfileError> {
        Ok(self.up()?.with(|state| {
            state
                .rows
                .iter()
                .find(|r| &r.person == person)
                .map(|r| r.profile.clone())
        }))
    }

    async fn unassign(&self, person: &UserId) -> Result<bool, ProfileError> {
        Ok(self.up()?.with(|state| {
            let before = state.rows.len();
            state.rows.retain(|r| &r.person != person);
            before != state.rows.len()
        }))
    }

    async fn list(&self) -> Result<Vec<Assignment>, ProfileError> {
        Ok(self.up()?.with(|state| {
            let mut all = state.rows.clone();
            all.sort_by(|a, b| {
                b.assigned_at
                    .cmp(&a.assigned_at)
                    .then_with(|| b.person.cmp(&a.person))
            });
            all.truncate(MAX_LISTED_ASSIGNMENTS);
            all
        }))
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, ProfileError> {
        Ok(self.up()?.with(|state| {
            let before = state.rows.len();
            state.rows.retain(|r| &r.person != person);
            (before - state.rows.len()) as u64
        }))
    }
}
