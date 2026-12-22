//! `cargo xtask dev system-orch`: starts the orchestrator under test (`$ORCH_BIN`) for
//! web/e2e-system and records its pid and log under `web/e2e-system/.run/`, so a spec can SIGKILL
//! it (restart.spec.ts) and CI can upload the log. The process is replaced (`exec`), so the pid
//! stays: `cargo run` replaces itself with xtask, and xtask with the orchestrator.
//! `ORCH_LOG_APPEND=1` (a restart) appends to the log instead of starting a new one.
//!
//! The orchestrator runs in `web/`, where Playwright runs, so a relative `ORCH_BIN` is read from
//! there. `cargo xtask` itself is called from the repository root.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

use crate::util::{Exit, is_leaked_var, root};

const NO_BIN: &str = "ORCH_BIN: ORCH_BIN must point at the orchestrator binary";

pub fn run() -> Result<()> {
    let web = root().join("web");
    let bin = std::env::var_os("ORCH_BIN").unwrap_or_default();
    let append = std::env::var_os("ORCH_LOG_APPEND").is_some_and(|v| v == "1");
    let (mut orchestrator, log) = prepare(&web.join("e2e-system/.run"), Path::new(&bin), append)?;
    orchestrator.current_dir(web);
    // Only returns when the orchestrator could not start.
    let error = orchestrator.exec();
    Err(cannot_start(&log, Path::new(&bin), &error))
}

/// Writes the pid file, opens the log and builds the command whose output goes to it.
fn prepare(run_dir: &Path, bin: &Path, append: bool) -> Result<(Command, File)> {
    fs::create_dir_all(run_dir).with_context(|| format!("create {}", run_dir.display()))?;
    let pid_file = run_dir.join("orchestrator.pid");
    fs::write(&pid_file, format!("{}\n", std::process::id()))
        .with_context(|| format!("write {}", pid_file.display()))?;
    if bin.as_os_str().is_empty() {
        eprintln!("{NO_BIN}");
        return Err(Exit(2).into());
    }
    let path = run_dir.join("orchestrator.log");
    let mut open = OpenOptions::new();
    open.create(true);
    if append {
        open.append(true);
    } else {
        open.write(true).truncate(true);
    }
    let log = open
        .open(&path)
        .with_context(|| format!("open {}", path.display()))?;
    let mut command = Command::new(bin);
    command.stdout(log.try_clone()?).stderr(log.try_clone()?);
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(is_leaked_var) {
            command.env_remove(name);
        }
    }
    Ok((command, log))
}

/// As a shell does it: the reason goes where the program's errors would, 127 when it is not there
/// and 126 when it cannot be run.
fn cannot_start(mut log: &File, bin: &Path, error: &std::io::Error) -> anyhow::Error {
    let _ = writeln!(log, "{}: {error}", bin.display());
    let code = if error.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    };
    Exit(code).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::scratch;

    fn start(dir: &Path, append: bool, text: &str) {
        let (mut command, _log) = prepare(dir, Path::new("sh"), append).expect("prepare");
        let script = format!("echo {text}; echo {text}-err >&2");
        assert!(command.args(["-c", &script]).status().unwrap().success());
    }

    #[test]
    fn the_pid_and_both_streams_are_recorded() {
        let dir = scratch("system-orch").join(".run");
        start(&dir, false, "one");
        assert_eq!(
            fs::read_to_string(dir.join("orchestrator.pid")).unwrap(),
            format!("{}\n", std::process::id())
        );
        let log = dir.join("orchestrator.log");
        assert_eq!(fs::read_to_string(&log).unwrap(), "one\none-err\n");
        start(&dir, true, "two");
        assert_eq!(
            fs::read_to_string(&log).unwrap(),
            "one\none-err\ntwo\ntwo-err\n"
        );
        start(&dir, false, "three");
        assert_eq!(fs::read_to_string(&log).unwrap(), "three\nthree-err\n");
    }

    #[test]
    fn no_binary_is_exit_2_and_leaves_the_log_alone() {
        let dir = scratch("system-orch-nobin");
        fs::write(dir.join("orchestrator.log"), "kept").unwrap();
        let error = prepare(&dir, Path::new(""), false).expect_err("refused");
        assert_eq!(error.downcast_ref::<Exit>().map(|e| e.0), Some(2));
        assert!(dir.join("orchestrator.pid").is_file());
        assert_eq!(
            fs::read_to_string(dir.join("orchestrator.log")).unwrap(),
            "kept"
        );
    }

    #[test]
    fn a_binary_that_cannot_start_is_127_and_the_log_says_why() {
        let dir = scratch("system-orch-missing");
        let bin = dir.join("nothing-here");
        let (mut command, log) = prepare(&dir, &bin, false).expect("prepare");
        let error = command.spawn().expect_err("no such file");
        let exit = cannot_start(&log, &bin, &error);
        assert_eq!(exit.downcast_ref::<Exit>().map(|e| e.0), Some(127));
        let text = fs::read_to_string(dir.join("orchestrator.log")).unwrap();
        assert!(text.contains("nothing-here: "), "{text}");
    }
}
