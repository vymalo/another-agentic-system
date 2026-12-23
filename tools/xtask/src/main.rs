//! `cargo xtask <group> <job>`: the one entry point for people and CI.
//!
//! Each group is a module that owns its own subcommand enum, so porting a script means adding a
//! variant in that group's file (and its own file under the group's folder when it is long), and
//! nothing here. See `.agents/docs/reference/working-rules.md`.

mod chart;
mod check;
mod ci;
mod cluster;
mod desktop;
mod dev;
mod util;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "xtask",
    about = "The repository's checks and tools (.agents/docs/reference/working-rules.md)",
    version
)]
struct Cli {
    #[command(subcommand)]
    group: Group,
}

#[derive(Subcommand)]
enum Group {
    /// Edits of the Helm chart's values file
    Chart {
        #[command(subcommand)]
        job: chart::Cmd,
    },
    /// Jobs that drive a kind cluster: kagent, the Agent Router spike, the injector bridge
    Cluster {
        #[command(subcommand)]
        job: cluster::Cmd,
    },
    /// The helpers the workflows call
    Ci {
        #[command(subcommand)]
        job: ci::Cmd,
    },
    /// Small checks that guard one rule
    Check {
        #[command(subcommand)]
        job: check::Cmd,
    },
    /// The desktop app's jobs (apps/tauri)
    Desktop {
        #[command(subcommand)]
        job: desktop::Cmd,
    },
    /// Helpers that drive the local stack and the system tests
    Dev {
        #[command(subcommand)]
        job: dev::Cmd,
    },
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.group {
        Group::Chart { job } => chart::run(job),
        Group::Check { job } => check::run(job),
        Group::Cluster { job } => cluster::run(job),
        Group::Ci { job } => ci::run(job),
        Group::Desktop { job } => desktop::run(job),
        Group::Dev { job } => dev::run(job),
    };
    if let Err(err) = result {
        if let Some(util::Exit(code)) = err.downcast_ref::<util::Exit>() {
            std::process::exit(*code);
        }
        eprintln!("error: {err:#}");
        let refused = err.downcast_ref::<util::Refused>().is_some();
        std::process::exit(if refused { 2 } else { 1 });
    }
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory;

    #[test]
    fn the_command_line_is_well_formed() {
        Cli::command().debug_assert();
    }
}
