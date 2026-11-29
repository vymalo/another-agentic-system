//! The subcommand `orchestrator openapi --out <file>` (ANR-1120, slice 1 of ANR-870): writes the
//! OpenAPI document that [`orch_api::openapi`] derives from the axum handlers carrying
//! `#[utoipa::path]`. The routes not annotated yet are still the hand-written
//! `docs/api/chat-api.yaml`'s; this command writes what is annotated, and nothing else.
//!
//! No configuration, database, agent or log is read: the document is a function of the compiled
//! handlers alone, so the command runs anywhere the binary does. The file is overwritten when it
//! exists; a write that fails exits 1.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context as _;
use clap::ArgMatches;
use clap::Args as ClapArgs;

/// `orchestrator openapi ...`
#[derive(Debug, ClapArgs)]
pub struct OpenapiArgs {
    /// The file to write the document to. Overwritten when it exists.
    #[arg(long, value_name = "FILE")]
    pub out: PathBuf,
}

/// Writes the document of the annotated routes to `--out`.
pub fn run_command(command: OpenapiArgs, matches: &ArgMatches) -> ExitCode {
    crate::migrate::refuse_service_flags(matches, "openapi");
    match write(&command.out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn write(path: &Path) -> anyhow::Result<()> {
    let mut text = serde_json::to_string_pretty(&orch_api::openapi::document())
        .context("serialising the OpenAPI document")?;
    text.push('\n');
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use clap::{CommandFactory as _, FromArgMatches as _};

    use super::*;
    use crate::config::Args;
    use crate::migrate::Command;

    fn parse(args: &[&str]) -> Result<Args, clap::Error> {
        let matches = Args::command().try_get_matches_from(args)?;
        Args::from_arg_matches(&matches)
    }

    /// The command is `openapi --out <file>`, and `--out` is required: a missing one is a usage
    /// error (exit 2), not a document on stdout.
    #[test]
    fn the_command_writes_the_file_it_is_given() {
        let args = parse(&["orchestrator", "openapi", "--out", "openapi.json"]).unwrap();
        let Some(Command::Openapi(openapi)) = args.command else {
            panic!("not the openapi command: {:?}", args.command);
        };
        assert_eq!(openapi.out, PathBuf::from("openapi.json"));
        assert_eq!(
            parse(&["orchestrator", "openapi"]).unwrap_err().exit_code(),
            2
        );
    }
}
