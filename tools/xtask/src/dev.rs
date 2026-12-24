//! `cargo xtask dev <job>`: helpers that drive the local stack and the system tests. Add a variant
//! to `Cmd` and a line to `run`; a job with real code gets its own file under `dev/`.

mod ci_webhook;
pub(crate) mod e2e;
mod export_thread;
mod load;
pub(crate) mod stack_isolation;
mod system_orch;
mod try_thread;

use anyhow::Result;
use clap::Subcommand;
use std::path::PathBuf;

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
    /// Signs and posts one CI report to the orchestrator's webhook; --help lists the options (needs curl, jq and openssl)
    #[command(disable_help_flag = true)]
    CiWebhook {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// One scenario of the local stack, against a running `app` profile (needs curl and jq)
    E2e {
        #[arg(value_enum)]
        scenario: e2e::Scenario,
    },
    /// Every scenario of the local stack, or the ones named, then a summary (needs curl, jq, git and openssl)
    E2eAll {
        #[arg(value_enum)]
        scenarios: Vec<e2e::Scenario>,
    },
    /// Prints the header line that signs a user of the mock issuer in (needs curl and jq)
    AuthHeader {
        /// The user, of dev/mock-oidc/users.json [default: $AUTH_EMAIL, else dev@example.com]
        email: Option<String>,
    },
    /// Calls one procedure of the chat API as $AUTH_EMAIL and prints the answer (needs curl and jq)
    Rpc {
        /// The procedure is a stream: print its events, one JSON per line
        #[arg(long)]
        events: bool,
        /// As orchestrator/schema/chat.cstack names it: getMe, listAgents, ...
        procedure: String,
        /// name=text, name:=JSON or name:=@FILE, one word each
        args: Vec<String>,
    },
    /// Proves that two compose projects keep their own volumes (needs Docker with Compose v2)
    StackIsolation,
    /// Removes what stack-isolation made, once its standard input closes
    #[command(hide = true)]
    StackIsolationCleanup { work: PathBuf, pid: u32 },
    /// Puts the orchestrator back after `e2e sub`, once its standard input closes
    #[command(hide = true)]
    E2eSubRestore { dir: PathBuf },
    /// Puts away what a scenario of `e2e` left, once its standard input closes
    #[command(hide = true)]
    E2eTidy { args: Vec<String> },
    /// Puts the coder back after `e2e folder`, once its standard input closes
    #[command(hide = true)]
    E2eFolderRestore { dir: PathBuf },
    /// Becomes the orchestrator of $ORCH_BIN for web/e2e-system, with its pid and log under web/e2e-system/.run
    SystemOrch,
}

pub fn run(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::TryThread { words } => try_thread::run(&words),
        Cmd::ExportThread { args } => export_thread::run(&args),
        Cmd::CiWebhook { args } => ci_webhook::run(&args),
        Cmd::E2e { scenario } => e2e::run(scenario),
        Cmd::E2eAll { scenarios } => e2e::run_all(&scenarios),
        Cmd::AuthHeader { email } => e2e::print_auth_header(email),
        Cmd::Rpc {
            events,
            procedure,
            args,
        } => e2e::call(&procedure, &args, events),
        Cmd::StackIsolation => stack_isolation::run(),
        Cmd::StackIsolationCleanup { work, pid } => stack_isolation::cleanup(&work, pid),
        Cmd::E2eSubRestore { dir } => e2e::restore_sub(&dir),
        Cmd::E2eTidy { args } => e2e::tidy(&args),
        Cmd::E2eFolderRestore { dir } => e2e::restore_folder(&dir),
        Cmd::Load => load::run(),
        Cmd::SystemOrch => system_orch::run(),
    }
}
