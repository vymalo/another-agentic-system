//! `cargo xtask desktop <job>`: the desktop app's jobs. Add a variant to `Cmd` and a line to
//! `run`; a job with real code gets its own file under `desktop/`.

mod homebrew_smoke;

use anyhow::Result;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum Cmd {
    /// Installs the published release from a throwaway Homebrew tap and checks the files (reads VERSION and the four *_SHA)
    HomebrewSmoke,
}

pub fn run(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::HomebrewSmoke => homebrew_smoke::run(),
    }
}
