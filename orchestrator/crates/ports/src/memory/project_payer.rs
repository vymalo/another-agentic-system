use std::collections::HashMap;
use std::sync::Arc;

use orch_cell::Cell;
use orch_core::{ProjectId, UsageMonth, UserId};

use crate::{PersonSpend, ProjectPayer, ProjectPayerError, SpendQuery};

type Bill = (ProjectId, UserId, String, UsageMonth);

#[derive(Default)]
struct State {
    spends: HashMap<Bill, Vec<PersonSpend>>,
    kept: Vec<(ProjectId, UserId, String)>,
    answer: Option<ProjectPayerError>,
}

/// An in-memory [`ProjectPayer`] a test writes as it runs. It checks no signature: a test says what it answers with
/// [`fail_with`](Self::fail_with). Clones share the same state.
#[derive(Clone, Default)]
pub struct MemoryProjectPayer {
    state: Arc<Cell<State>>,
}

impl MemoryProjectPayer {
    /// A payer nobody used anything of.
    pub fn new() -> Self {
        Self::default()
    }

    /// What each person used, for the bill `query` asks for.
    pub fn set_spends(&self, query: SpendQuery<'_>, spends: Vec<PersonSpend>) {
        self.state
            .with(|state| state.spends.insert(bill(query), spends));
    }

    /// Every call fails with `error` until `None`.
    pub fn fail_with(&self, error: Option<ProjectPayerError>) {
        self.state.with(|state| state.answer = error);
    }

    /// The statements it took, in order: the project, the owner and the statement.
    pub fn kept(&self) -> Vec<(ProjectId, UserId, String)> {
        self.state.with(|state| state.kept.clone())
    }
}

fn bill(query: SpendQuery<'_>) -> Bill {
    (
        query.project,
        query.owner.clone(),
        query.currency.to_owned(),
        query.month,
    )
}

impl ProjectPayer for MemoryProjectPayer {
    async fn keep(
        &self,
        project: ProjectId,
        owner: &UserId,
        statement: &str,
    ) -> Result<(), ProjectPayerError> {
        self.state.with(|state| {
            if let Some(error) = state.answer {
                return Err(error);
            }
            state
                .kept
                .push((project, owner.clone(), statement.to_owned()));
            Ok(())
        })
    }

    async fn usage(&self, query: SpendQuery<'_>) -> Result<Vec<PersonSpend>, ProjectPayerError> {
        self.state.with(|state| match state.answer {
            Some(_) => Err(ProjectPayerError::Unavailable),
            None => Ok(state.spends.get(&bill(query)).cloned().unwrap_or_default()),
        })
    }
}
