//! An in-memory store of the people who proved who they are: the reference implementation of the conformance
//! suite (`signup_proofs_conformance!`).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use orch_cell::Cell;
use orch_core::UserId;

use crate::{SignupError, SignupProofs};

#[derive(Default)]
struct State {
    proven: BTreeMap<UserId, Timestamp>,
    down: bool,
}

/// The in-memory [`SignupProofs`]. Cheap to clone: clones share the people.
#[derive(Clone, Default)]
pub struct MemorySignupProofs {
    state: Arc<Cell<State>>,
}

impl fmt::Debug for MemorySignupProofs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemorySignupProofs").finish_non_exhaustive()
    }
}

impl MemorySignupProofs {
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
}

impl SignupProofs for MemorySignupProofs {
    async fn is_proven(&self, person: &UserId) -> Result<bool, SignupError> {
        Ok(self.up()?.with(|state| state.proven.contains_key(person)))
    }

    async fn record(&self, person: &UserId, at: Timestamp) -> Result<(), SignupError> {
        self.up()?.with(|state| {
            state.proven.entry(person.clone()).or_insert(at);
        });
        Ok(())
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, SignupError> {
        Ok(self
            .up()?
            .with(|state| u64::from(state.proven.remove(person).is_some())))
    }
}
