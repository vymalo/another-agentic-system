//! `cargo xtask dev load`: the load test of the dev stack, one command (mocks only, no secret).
//! It becomes `node dev/load/load.mjs`, which reads its settings from the environment.
//!
//! Ramp: `STEPS=10,50,100,200` concurrent runs; the first CI-sized run is
//! `STEPS=10 HOLD_SECS=10`.

use std::os::unix::process::CommandExt;
use std::process::Command;

use anyhow::{Context, Result};

use crate::util::{Exit, is_leaked_var, root, which};

pub fn run() -> Result<()> {
    if which("node").is_none() {
        eprintln!("FAIL node (22 or later) is needed");
        return Err(Exit(2).into());
    }
    let mut node = Command::new("node");
    node.arg(root().join("dev/load/load.mjs"));
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(is_leaked_var) {
            node.env_remove(name);
        }
    }
    // Only returns when node could not start.
    Err(node.exec()).context("start node")
}
