//! `cargo xtask ci <job>`: the helpers the workflows call. Add a variant to `Cmd` and a line to
//! `run`; a job with real code gets its own file under `ci/`.

mod apt_sources;
mod changes;
mod compose_diag;
mod compose_project;
mod dashboards;
mod docs_prose;
mod embed_targets;
mod keycloak_import;
mod release_source;
mod scan_image;
mod screens;
pub mod upload_e2e;
mod wait_for_image;
mod web_image_smoke;
#[cfg(test)]
mod workflow_rules;

use anyhow::Result;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum Cmd {
    /// Which areas of the repository a commit range changes (reads EVENT, BASE, HEAD; writes $GITHUB_OUTPUT)
    Changes,
    /// Compiles the embedded crate set for one target as staticlibs and reports their sizes
    EmbedTargets {
        /// The Rust target triple, for example aarch64-linux-android
        target: String,
    },
    /// Drops the runner image's Microsoft apt source before any apt-get (needs sudo unless root)
    AptSources,
    /// Diagnostics for the compose jobs: snapshot <label> | health | print. Never fails
    ComposeDiag {
        /// snapshot <label>, health or print
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Runs Trivy on a built image; a fixable HIGH or CRITICAL finding fails it
    ScanImage {
        /// An image saved with `docker save` (IMAGE.tar), or a reference Trivy can pull
        target: String,
    },
    /// Regenerates every dashboard of deploy/dashboards from its script (needs python3)
    Dashboards,
    /// The agent guide is within its word budget and the Markdown a change touched is plain (ADR 0116)
    DocsProse {
        /// The commit or ref the change is read against (default: $BASE, then origin/main)
        base: Option<String>,
    },
    /// Imports every Keycloak export of deploy/keycloak into a real Keycloak (KC_URL, KC_ADMIN, KC_PASSWORD) and reads back what matters
    KeycloakImportCheck,
    /// A large file by reference: the real coder shares 11 MiB through an upload slot to RustFS (needs curl, jq and the stack of dev/compose.upload.yaml)
    UploadE2e,
    /// The web image serves the static export as the chart runs it, with its headers and policy (needs docker and curl)
    WebImageSmoke {
        /// The image to run
        image: String,
    },
    /// The web screenshots, drawn in web/Dockerfile's `screens` target: check, write or update
    Screens {
        /// check (default), write or update
        #[arg(default_value = "check")]
        mode: String,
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
        Cmd::Changes => changes::run(),
        Cmd::EmbedTargets { target } => embed_targets::run(&target),
        Cmd::AptSources => apt_sources::run(),
        Cmd::ComposeDiag { args } => compose_diag::run(&args),
        Cmd::ScanImage { target } => scan_image::run(&target),
        Cmd::Dashboards => dashboards::run(),
        Cmd::DocsProse { base } => docs_prose::run(base.as_deref()),
        Cmd::KeycloakImportCheck => keycloak_import::run(),
        Cmd::UploadE2e => upload_e2e::run(),
        Cmd::WebImageSmoke { image } => web_image_smoke::run(&image),
        Cmd::Screens { mode } => screens::run(&mode),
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
