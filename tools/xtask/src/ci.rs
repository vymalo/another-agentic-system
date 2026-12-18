//! `cargo xtask ci <job>`: the helpers the workflows call. Add a variant to `Cmd` and a line to
//! `run`; a job with real code gets its own file under `ci/`.

mod compose_project;
mod docs_prose;
mod release_source;
mod wait_for_image;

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
    /// The commit whose image a release copies for one image workflow, printed as a full SHA
    ReleaseSource {
        /// .github/workflows/orchestrator.yml or web.yml
        workflow: String,
        /// The commit the release is cut at
        commit: String,
    },
    /// Waits for the image an image workflow pushed for a commit and prints its digest
    WaitForImage {
        /// orchestrator.yml or web.yml
        workflow: String,
        /// The image name, without a tag
        image: String,
        /// The commit whose sha-<7> tag is awaited
        commit: String,
        /// The longest wait
        #[arg(default_value_t = wait_for_image::DEFAULT_SECONDS)]
        seconds: u64,
    },
}

pub fn run(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::DocsProse { base } => docs_prose::run(base.as_deref()),
        Cmd::ComposeProject => compose_project::run(),
        Cmd::ReleaseSource { workflow, commit } => release_source::run(&workflow, &commit),
        Cmd::WaitForImage {
            workflow,
            image,
            commit,
            seconds,
        } => wait_for_image::run(&workflow, &image, &commit, seconds),
    }
}
