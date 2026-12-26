//! Runs the `ProjectPayer` testkit against the in-memory payer.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::{ProjectId, UserId};
use orch_ports::memory::MemoryProjectPayer;
use orch_ports::testkit::project_payer::ProjectPayerFixture;
use orch_ports::{PersonSpend, ProjectPayerError, SpendQuery};

struct Memory(MemoryProjectPayer);

impl ProjectPayerFixture for Memory {
    type Payer = MemoryProjectPayer;

    fn payer(&self) -> &MemoryProjectPayer {
        &self.0
    }

    fn set_spends(&self, query: SpendQuery<'_>, spends: Vec<PersonSpend>) {
        self.0.set_spends(query, spends);
    }

    fn fail_with(&self, error: Option<ProjectPayerError>) {
        self.0.fail_with(error);
    }

    fn kept(&self) -> Vec<(ProjectId, UserId, String)> {
        self.0.kept()
    }
}

async fn make() -> Option<Memory> {
    Some(Memory(MemoryProjectPayer::new()))
}

orch_ports::project_payer_conformance!(make);
