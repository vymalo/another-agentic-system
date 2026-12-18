//! `cargo xtask check <job>`: the small checks that guard one rule. Add a variant to `Cmd` and a
//! line to `run`; a check with real code gets its own file under `check/`.

mod commit_lint;
mod embedded_deps;
mod no_shell;
mod private_names;
mod projection_digests;
pub mod release_version;
mod sqlx_out;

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
        Cmd::PrivateNames => private_names::run(),
        Cmd::SqlxOut { lock } => sqlx_out::run(lock.as_deref()),
        Cmd::ProjectionDigests { base } => projection_digests::run(&base),
        Cmd::ReleaseVersion { version } => release_version::run(version.as_deref()),
    }
}
