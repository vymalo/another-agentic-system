//! `cargo xtask ci <job>`: the helpers the workflows call. Add a variant to `Cmd` and a line to
//! `run`; a job with real code gets its own file under `ci/`.

mod compose_project;
mod docs_prose;

use anyhow::Result;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum Cmd {
    /// The agent guide is within its word budget and the Markdown a change touched is plain (ADR 0116)
    DocsProse {
        /// The commit or ref the change is read against (default: $BASE, then origin/main)
        base: Option<String>,
    },
    /// Two checkouts of the repository get two compose project names (compose.yaml pins none)
    ComposeProject,
}

pub fn run(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::DocsProse { base } => docs_prose::run(base.as_deref()),
        Cmd::ComposeProject => compose_project::run(),
    }
}
