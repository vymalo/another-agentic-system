//! The `docker` of the scenarios that look inside the stack, run where the command was started,
//! and the one check of the orchestrator's log.

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use anyhow::{Context, Result};

use super::Sheet;
use crate::util::{root, which};

pub(super) struct Docker {
    /// The command that is `docker`.
    program: Vec<String>,
    root: PathBuf,
    /// Variables of every call, beside the ones of this process.
    envs: Vec<(String, String)>,
}

impl Docker {
    pub(super) fn of(program: Vec<String>) -> Self {
        Self {
            program,
            root: root(),
            envs: Vec::new(),
        }
    }

    /// The same `docker`, called with `name` set to `value`.
    pub(super) fn with(&self, name: &str, value: &str) -> Self {
        let mut envs = self.envs.clone();
        envs.push((name.into(), value.into()));
        Self {
            program: self.program.clone(),
            root: self.root.clone(),
            envs,
        }
    }

    /// Whether there is a `docker compose` at all.
    pub(super) fn has_compose(&self) -> bool {
        self.found()
            && self
                .run(&["compose", "version"])
                .is_ok_and(|out| out.status.success())
    }

    pub(super) fn found(&self) -> bool {
        which(&self.program[0]).is_some()
    }

    pub(super) fn run(&self, args: &[&str]) -> Result<Output> {
        Command::new(&self.program[0])
            .args(&self.program[1..])
            .args(args)
            .envs(self.envs.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::null())
            .output()
            .context("run docker")
    }

    /// What it printed on stdout, without the trailing newlines, however it ended.
    pub(super) fn said(&self, args: &[&str]) -> Result<String> {
        let out = self.run(args)?;
        Ok(String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_string())
    }

    /// `docker compose -f compose.yaml --profile app <args>`.
    pub(super) fn app(&self, args: &[&str]) -> Result<Output> {
        let file = self.root.join("compose.yaml").display().to_string();
        let mut all = vec!["compose", "-f", &file, "--profile", "app"];
        all.extend_from_slice(args);
        self.run(&all)
    }

    /// No line of the service's log holds one of `words`. Where there is no such service, or its
    /// log is empty, the check is skipped and says so.
    pub(super) fn log_holds_none(
        &self,
        sheet: &mut Sheet,
        service: &str,
        words: &[&str],
    ) -> Result<()> {
        if !self.found() || self.said(&["compose", "ps", "-q", service])?.is_empty() {
            sheet.say(format!(
                "skip no docker compose service '{service}' here: the log is not read"
            ));
            return Ok(());
        }
        let out = self.run(&["compose", "logs", "--no-color", service])?;
        let log = [out.stdout, out.stderr].concat();
        let log = String::from_utf8_lossy(&log);
        if log.is_empty() {
            sheet.say(format!(
                "skip the log is empty: the service '{service}' is not the one of this stack"
            ));
            return Ok(());
        }
        // The log read is the orchestrator's own (it holds its start-up lines): at the stack's
        // level a request is not a line, so the words are looked for in all the service wrote.
        let booted = log.lines().any(|l| l.contains("orchestrator::boot"));
        sheet.expect(
            "the log is the orchestrator's",
            if booted { "some" } else { "none" },
            "some",
        );
        for word in words {
            sheet.check(
                !log.contains(word),
                &format!("'{word}' is in no line of the log"),
                &format!("'{word}' is in the orchestrator's log"),
            );
        }
        Ok(())
    }
}
