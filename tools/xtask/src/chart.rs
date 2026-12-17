//! `cargo xtask chart <job>`: edits of the Helm chart's values file. Add a variant to `Cmd` and a
//! line to `run`; a job with real code gets its own file under `chart/`.

mod bump_tag;
mod release_pin;

use std::path::PathBuf;

use anyhow::Result;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum Cmd {
    /// Set `<component>.image.tag` in a values file to a new sha-<7> tag and show the change
    BumpTag {
        /// The values file
        file: PathBuf,
        /// orchestrator, web or webSearch
        component: String,
        /// sha-<7 hex digits>
        tag: String,
    },
    /// Pin the orchestrator and web images of a COPY of the chart by version and digest, for a release
    ReleasePin {
        /// The values file of a copy of the chart (never the file git tracks)
        file: PathBuf,
        /// X.Y.Z, without a leading v
        version: String,
        /// The orchestrator image digest, sha256:...
        orchestrator: String,
        /// The web image digest, sha256:...
        web: String,
    },
}

pub fn run(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::BumpTag {
            file,
            component,
            tag,
        } => bump_tag::run(&file, &component, &tag),
        Cmd::ReleasePin {
            file,
            version,
            orchestrator,
            web,
        } => release_pin::run(&file, &version, &orchestrator, &web),
    }
}

/// A line that starts a top-level key: it has a first character, and it is not a space or `#`.
fn is_top_level(line: &str) -> bool {
    line.chars().next().is_some_and(|c| c != ' ' && c != '#')
}

/// A line that starts a key one level down: two spaces, then a character that is not a space or `#`.
fn is_second_level(line: &str) -> bool {
    line.strip_prefix("  ")
        .and_then(|r| r.chars().next())
        .is_some_and(|c| c != ' ' && c != '#')
}

/// The lines of a file as awk reads them, split at `\n` only and without it.
fn split_lines(text: &str) -> Vec<&str> {
    text.split_terminator('\n').collect()
}

/// Lines joined as awk prints them: each ends with a newline.
fn join_lines(lines: &[String]) -> String {
    let mut out = String::new();
    for l in lines {
        out.push_str(l);
        out.push('\n');
    }
    out
}
