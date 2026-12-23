//! The configuration the binary accepts (ANR-959).
//!
//! What the chart renders is a file the orchestrator loads: `cargo xtask chart config-check` writes it
//! out with the Secret volume's files replaced by dummies and runs `--check`. It needs a binary, which
//! this job does not build (the deploy workflow builds no orchestrator): without `ORCH_BIN` it is
//! skipped, and the Orchestrator workflow runs it with one.

use std::process::{Command, Stdio};

use anyhow::{Context, Result};

use super::{Chart, Plan};
use crate::util::root;

pub(super) fn plan(plan: &mut Plan, _chart: &Chart) {
    if std::env::var_os("ORCH_BIN").is_some_and(|v| !v.is_empty()) {
        plan.plain(
            "the rendered configuration passes the binary's --check",
            config_check,
        );
    } else {
        plan.note(
            "skip  ORCH_BIN is not set: the rendered configuration was not checked by the binary",
        );
    }
}

/// `cargo xtask chart config-check`, as a process of its own: what it prints is not shown, and it
/// reaches helm itself.
fn config_check() -> Result<bool> {
    let status = Command::new(std::env::current_exe().context("find xtask")?)
        .args(["chart", "config-check"])
        .env("AGENTIC_SKIP_MOBILE_LINK_FIXTURE", "1")
        .current_dir(root())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("run chart config-check")?;
    Ok(status.success())
}
