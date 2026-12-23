//! `cargo xtask dev <job>`: helpers that drive the local stack and the system tests. Add a variant
//! to `Cmd` and a line to `run`; a job with real code gets its own file under `dev/`.

mod export_thread;
mod load;
mod system_orch;
mod try_thread;

use anyhow::Result;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum Cmd {
    /// Sends TEXT to an agent in one chat thread of a running stack and prints its events (needs curl and jq)
    TryThread {
        /// The message; the words are joined with spaces
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        words: Vec<String>,
    },
    /// Saves one chat thread of a running stack as a JSON file (needs curl and jq)
    ExportThread {
        /// THREAD_ID [OUT_FILE | -]
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// The load test of the dev stack, dev/load/load.mjs (mocks only; needs node 22 or later)
    Load,
    /// Becomes the orchestrator of $ORCH_BIN for web/e2e-system, with its pid and log under web/e2e-system/.run
    SystemOrch,
}

pub fn run(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::TryThread { words } => try_thread::run(&words),
        Cmd::ExportThread { args } => export_thread::run(&args),
        Cmd::Load => load::run(),
        Cmd::SystemOrch => system_orch::run(),
    }
}
