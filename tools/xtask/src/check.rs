//! `cargo xtask check <job>`: the small checks that guard one rule. Add a variant to `Cmd` and a
//! line to `run`; a check with real code gets its own file under `check/`.

mod agent_mocks;
mod commit_lint;
pub mod dev_config;
mod embedded_deps;
mod mocks;
mod no_shell;
pub mod ports;
mod private_names;
mod projection_digests;
pub mod release_version;
mod schema_compat;
mod sqlx_out;
mod vendored;

use std::path::PathBuf;

use anyhow::Result;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum Cmd {
    /// No bash script that tools/xtask/shell.allow does not list; no listed script that is gone
    NoShell,
    /// A commit subject is a Conventional Commit (the commit-msg hook and the commit-lint workflow)
    CommitLint {
        /// Read the first line that is not a comment of this message file (the hook)
        #[arg(long, conflicts_with = "message", required_unless_present = "message")]
        file: Option<PathBuf>,
        /// Check this one subject line (CI: the PR title, each commit)
        #[arg(long)]
        message: Option<String>,
    },
    /// The embedded build's normal dependency tree holds no server, no Postgres driver, one SQLite driver
    EmbeddedDeps {
        /// The crate to read (default orch-embed)
        crate_name: Option<String>,
        /// Read it without its default features and with these
        features: Option<String>,
    },
    /// The dev stack's configuration: `orchestrator --check` on it, or a derived file is the default plus its marked blocks
    DevConfig {
        /// orchestrator, browser-auth or provisioner
        #[arg(value_enum)]
        which: dev_config::Which,
    },
    /// The WireMock stand-in agents of compose.yaml answer every scenario as documented (needs curl, jq and the running mocks)
    Mocks {
        /// AGENT RELEASES VERIFIER REGISTRY RESEARCHER BROWSER USAGE TIERED SESSIONS TEAM (default: the compose ports on 127.0.0.1)
        #[arg(num_args = 0..=10)]
        urls: Vec<String>,
    },
    /// The mocks of the agents' tools and models answer as documented (needs curl, jq and the running mocks)
    AgentMocks {
        /// SEARCH MODEL CODER_MODEL (default: the compose ports on 127.0.0.1)
        #[arg(num_args = 0..=3)]
        urls: Vec<String>,
    },
    /// The mocks and the agent folder under dev/coder equal another-adam-rs at the pinned commit, and compose.yaml pins its image (needs curl, jq and the network)
    Vendored,
    /// Every host port the compose files publish is free; names the variable that moves each (--suggest prints replacements)
    Ports {
        /// --profile NAME (repeatable), --suggest, and compose files relative to the repository root
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// No tracked file names a private repository or its organisation
    PrivateNames,
    /// sqlx stays out of the orchestrator's lockfile
    SqlxOut {
        /// The lockfile (default orchestrator/Cargo.lock)
        lock: Option<PathBuf>,
    },
    /// The projection's digest table changes a pinned line only when its version rises
    ProjectionDigests {
        /// The ref to compare with (CI: origin/<base branch>)
        base: String,
    },
    /// An incompatible change to the chat API schema or the AG-UI goldens needs a `BREAKING CHANGE:` footer or a `!`
    SchemaCompat {
        /// The ref to compare with (CI: origin/<base branch>)
        base: String,
        /// The PR title, read for a `!` (CI: the pull request's title)
        #[arg(long)]
        title: Option<String>,
    },
    /// Every release-please version file is listed and marked; with a version, all are that version
    ReleaseVersion {
        /// X.Y.Z, without a leading v
        version: Option<String>,
    },
}

pub fn run(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::NoShell => no_shell::run(),
        Cmd::CommitLint { file, message } => commit_lint::run(file.as_deref(), message.as_deref()),
        Cmd::EmbeddedDeps {
            crate_name,
            features,
        } => embedded_deps::run(crate_name.as_deref(), features.as_deref()),
        Cmd::DevConfig { which } => dev_config::run(which),
        Cmd::Mocks { urls } => mocks::run(&urls),
        Cmd::AgentMocks { urls } => agent_mocks::run(&urls),
        Cmd::Vendored => vendored::run(),
        Cmd::Ports { args } => ports::run(&args),
        Cmd::PrivateNames => private_names::run(),
        Cmd::SqlxOut { lock } => sqlx_out::run(lock.as_deref()),
        Cmd::ProjectionDigests { base } => projection_digests::run(&base),
        Cmd::SchemaCompat { base, title } => schema_compat::run(&base, title.as_deref()),
        Cmd::ReleaseVersion { version } => release_version::run(version.as_deref()),
    }
}
