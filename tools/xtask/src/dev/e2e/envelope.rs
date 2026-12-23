//! The person's signed prompt (ADR 0123), as the scenarios send it.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

/// The envelope that dev/prompt-envelope.py (python3) writes for the message `msg` of `thread`, to
/// the agent `agent`; empty when it wrote none.
pub(super) fn of(root: &Path, agent: &str, thread: &str, msg: &str, text: &str) -> Result<String> {
    let out = Command::new("python3")
        .arg("-I")
        .arg(root.join("dev/prompt-envelope.py"))
        .args([agent, thread, msg, text])
        .output()
        .context("run python3")?;
    eprint!("{}", String::from_utf8_lossy(&out.stderr));
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string())
}
