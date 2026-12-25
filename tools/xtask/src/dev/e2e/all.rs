//! `cargo xtask dev e2e-all [scenario...]`: every scenario of the local stack against a running
//! `app` profile, one after the other, then a summary. This is the "does my stack work" command.
//!
//!   docker compose --profile app up -d --build --wait   # once (the first build takes minutes)
//!   cargo xtask dev e2e-all                             # every scenario
//!   cargo xtask dev e2e-all verify mcp                  # only these
//!   VERBOSE=1 cargo xtask dev e2e-all                   # each scenario's own output as well
//!
//! `cargo xtask dev e2e --help` has one line per scenario. The header of `e2e/<scenario>.rs` says
//! exactly what it asserts.
//!
//! Some scenarios are SKIPPED, which is no failure:
//!
//! - `ci`, `usage-ledger` and `sub` pass once per database. `ci`: a commit belongs to the first job
//!   that pushed it. `usage-ledger`: the ledger is durable, and the scenario counts exactly its own
//!   two tasks (its child round, which counts a difference, has run by then). `sub`: it moves every
//!   owner of the database. The summary says how to start again.
//! - `folder`, `share` and `signup` restart a service, so they need `docker compose` on this machine.
//!
//! `folder` runs last: it restarts the coder, and puts it back when it ends. It does so without
//! `dev/compose.github-app.yaml`, so run it on the default stack. `share` restarts the orchestrator
//! twice, once with `sharing.mode: public`, and `signup` twice, once with `signup.mode: verify`. A
//! stack one of them was killed on is put back with
//! `docker compose --profile app up -d --no-build --no-deps orchestrator`. `person` needs docker
//! too: it reads the git server's log, and stops and starts the mock GitHub.
//!
//! Not in the list, because they need another shape of the stack: `split`, `provisioner`,
//! `browser-auth`, `chat-browser` and `kagent`. `cargo xtask dev e2e <scenario>` runs them.
//!
//! Environment: `BASE_URL`, or `EDGE_PORT` on this machine (8080); `LOG_DIR`, where each scenario's
//! output goes (default: a fresh directory under `$TMPDIR`); `AUTH_EMAIL`. What the scenarios read
//! (`MOCK_OIDC_PORT`, `TIMEOUT`, `GITHUB_AUTH`, ...) is passed on unchanged.
//!
//! Exit status: 0 when no scenario failed, 1 when one did, 2 on a usage error or when the stack is
//! not there. Needs curl, jq, git and openssl.

use std::fs::{self, DirBuilder, File};
use std::io::{Read, Write, pipe, stdout};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use anyhow::{Context, Result};
use clap::ValueEnum;

use super::rpc::{Rpc, auth_header};
use super::scene::edge;
use super::{Env, Scenario, Stop, listed_agents, require_tools, uuid};
use crate::util::root;

/// Every scenario of the default stack, in the order they run.
const ALL: &[Scenario] = &[
    Scenario::Greeting,
    Scenario::Agents,
    Scenario::Questions,
    Scenario::Cards,
    Scenario::Tools,
    Scenario::Steer,
    Scenario::Reasoning,
    Scenario::Mentions,
    Scenario::Browser,
    Scenario::Usage,
    Scenario::UsageLedger,
    Scenario::Tier,
    Scenario::TierReal,
    Scenario::Person,
    Scenario::Pick,
    Scenario::PickReal,
    Scenario::Commands,
    Scenario::Locale,
    Scenario::LocaleReal,
    Scenario::ChildSessions,
    Scenario::Team,
    Scenario::TeamLead,
    Scenario::Title,
    Scenario::Description,
    Scenario::Suggestions,
    Scenario::Fork,
    Scenario::Rail,
    Scenario::Search,
    Scenario::Prompts,
    Scenario::PromptEnvelope,
    Scenario::Schedules,
    Scenario::AgentSchedules,
    Scenario::Delete,
    Scenario::Account,
    Scenario::Share,
    Scenario::Sub,
    Scenario::Registry,
    Scenario::Rbac,
    Scenario::Block,
    Scenario::Signup,
    Scenario::UserTools,
    Scenario::UserToolsRelay,
    Scenario::Notify,
    Scenario::Windows,
    Scenario::Coder,
    Scenario::Workspace,
    Scenario::Artifact,
    Scenario::Verify,
    Scenario::Verifier,
    Scenario::Mcp,
    Scenario::Ci,
    Scenario::Folder,
];

/// The agents a scenario cannot start without, in the order they are looked for.
fn needs(scenario: Scenario) -> &'static [&'static str] {
    match scenario {
        Scenario::Greeting
        | Scenario::Questions
        | Scenario::Coder
        | Scenario::Workspace
        | Scenario::Folder => &["adam"],
        Scenario::Agents | Scenario::Rbac => &["adam", "chat", "researcher"],
        Scenario::Cards | Scenario::Share => &["researcher"],
        Scenario::Tools => &["chat", "mock-coder"],
        Scenario::Steer
        | Scenario::Reasoning
        | Scenario::Suggestions
        | Scenario::UserToolsRelay
        | Scenario::Windows
        | Scenario::Block => &["chat"],
        Scenario::Mentions => &["chat", "mock-researcher", "mock-browser", "mock-coder"],
        Scenario::Browser => &["chat", "browser"],
        Scenario::Usage => &["mock-usage", "mock-coder"],
        Scenario::UsageLedger => &["mock-usage", "mock-sessions"],
        Scenario::Tier => &["mock-tiered", "mock-coder"],
        Scenario::TierReal => &["coder-share"],
        Scenario::Person => &["coder-person"],
        Scenario::Pick => &["mock-pick", "mock-coder"],
        Scenario::PickReal | Scenario::LocaleReal => &["chat", "researcher"],
        Scenario::Commands => &["adam", "chat"],
        Scenario::Locale => &["mock-locale", "mock-coder"],
        Scenario::ChildSessions => &["mock-sessions"],
        Scenario::Team => &[
            "mock-team-planner",
            "mock-team-writer",
            "mock-team-reviewer",
        ],
        Scenario::TeamLead => &["team-lead", "mock-team-writer"],
        Scenario::Fork | Scenario::Rail | Scenario::PromptEnvelope | Scenario::Notify => {
            &["mock-coder"]
        }
        Scenario::Signup => &["mock-researcher", "mock-coder"],
        Scenario::Search => &["mock-coder", "chat"],
        Scenario::AgentSchedules => &["mock-schedules"],
        Scenario::Delete | Scenario::Artifact => &["coder-share", "chat"],
        _ => &[],
    }
}

/// The name on the command line.
fn name(scenario: Scenario) -> String {
    scenario
        .to_possible_value()
        .map_or_else(String::new, |value| value.get_name().to_string())
}

/// The scenarios to run: `asked`, or all of them. Exit 2 for one that needs another stack.
fn chosen(asked: &[Scenario]) -> Result<&[Scenario]> {
    let Some(other) = asked.iter().find(|s| !ALL.contains(s)) else {
        return Ok(if asked.is_empty() { ALL } else { asked });
    };
    let all: Vec<String> = ALL.iter().map(|s| name(*s)).collect();
    eprintln!(
        "'{}' is not a scenario of the default stack; choose from: {}",
        name(*other),
        all.join(" ")
    );
    Err(Stop(2).into())
}

/// Why `scenario` cannot start on a stack that lists `agents` (space separated).
fn missing(scenario: Scenario, agents: &str) -> Option<String> {
    let needed = needs(scenario);
    let gone = needed
        .iter()
        .find(|agent| !agents.split(' ').any(|listed| listed == **agent))?;
    let roles = if matches!(scenario, Scenario::Rbac) {
        ", and the roles of dev/orchestrator.yaml"
    } else {
        ""
    };
    Some(format!(
        "scenario {} needs {}; listAgents does not list '{gone}' (it lists: {}): is this the app profile of compose.yaml, with dev/agents.yaml{roles}?",
        name(scenario),
        needed.join(", "),
        or_none(agents)
    ))
}

fn or_none(agents: &str) -> &str {
    if agents.is_empty() { "none" } else { agents }
}

/// The agents of the stack; exit 2 when it is not there, or cannot sign anybody in.
fn stack(env: &Env, base: &str) -> Result<String> {
    let ready = Command::new("curl")
        .args(["-fsS", "--max-time", "10", &format!("{base}/readyz")])
        .output()
        .context("run curl")?;
    if !ready.status.success() {
        eprintln!(
            "Nothing answers at {base}/readyz. Start the stack first (the first build takes several minutes, and the
coder image is about 2.9 GB):

  docker compose --profile app up -d --build --wait

or point BASE_URL (or EDGE_PORT) at the edge you started. See dev/README.md, \"Test it locally\"."
        );
        return Err(Stop(2).into());
    }
    let auth = match auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com")) {
        Ok(auth) => auth,
        Err(e) => {
            eprintln!("{e:#}");
            eprintln!(
                "no token from the mock issuer: is the stack up with the mock-oidc service (docker compose --profile app up -d --build --wait)? See dev/README.md, \"Sign in\"."
            );
            return Err(Stop(2).into());
        }
    };
    listed_agents(&Rpc::new(env, base, auth)?.within(30))
}

/// `LOG_DIR`, or a fresh directory that only this user reads.
fn log_dir(env: &Env) -> Result<PathBuf> {
    let (dir, fresh) = match env.get("LOG_DIR") {
        Some(dir) => (PathBuf::from(dir), false),
        None => {
            let name = format!("e2e-all.{}", uuid()?);
            (std::env::temp_dir().join(name), true)
        }
    };
    let made = if fresh {
        DirBuilder::new().mode(0o700).create(&dir)
    } else {
        fs::create_dir_all(&dir)
    };
    made.with_context(|| format!("make {}", dir.display()))?;
    // The scenarios run in the repository's root, and the summary names the logs.
    fs::canonicalize(&dir).with_context(|| format!("find {}", dir.display()))
}

/// Runs `command` to its end with both its outputs in `log`, and on stdout too when `verbose`; its
/// exit code, 1 when a signal ended it.
fn logged(mut command: Command, log: &Path, verbose: bool) -> Result<i32> {
    let mut file = File::create(log).with_context(|| format!("write {}", log.display()))?;
    let status = if verbose {
        let (mut reader, writer) = pipe().context("make a pipe")?;
        command.stdout(writer.try_clone()?).stderr(writer);
        let mut child = command.spawn().context("start the scenario")?;
        // The command holds the writing ends: the pipe ends once they and the scenario's are gone.
        drop(command);
        let mut chunk = [0; 8192];
        loop {
            let n = reader.read(&mut chunk).context("read the scenario")?;
            if n == 0 {
                break;
            }
            file.write_all(&chunk[..n])?;
            stdout().write_all(&chunk[..n])?;
            stdout().flush()?;
        }
        child.wait()
    } else {
        command.stdout(file.try_clone()?).stderr(file).status()
    };
    Ok(status.context("run the scenario")?.code().unwrap_or(1))
}

/// What the runs so far came to.
#[derive(Default)]
struct Tally {
    passed: usize,
    failed: usize,
    skipped: usize,
    /// One line per scenario.
    summary: Vec<String>,
    /// One of the scenarios that pass once per database was skipped.
    spent: bool,
}

impl Tally {
    /// Counts one run; what to print for it.
    fn add(&mut self, name: &str, code: i32, took: u64, log: &Path, verbose: bool) -> Vec<String> {
        let text = fs::read(log).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let mut more = Vec::new();
        let line = match code {
            0 => {
                self.passed += 1;
                format!("ok    {name:<18} {took:>4}s")
            }
            77 => {
                self.skipped += 1;
                self.spent |= ["ci", "usage-ledger", "sub"].contains(&name);
                more.extend(
                    text.lines()
                        .filter(|l| l.starts_with("      "))
                        .take(2)
                        .map(String::from),
                );
                let why = text.lines().find_map(|l| l.strip_prefix("SKIP "));
                let why: String = why.unwrap_or("").trim_start().chars().take(100).collect();
                format!("SKIP  {name:<18} {took:>4}s  ({why})")
            }
            _ => {
                self.failed += 1;
                if !verbose {
                    let lines: Vec<&str> = text.lines().collect();
                    more.push("  --- the last lines of its output".into());
                    more.extend(
                        lines[lines.len().saturating_sub(25)..]
                            .iter()
                            .map(|l| format!("  | {l}")),
                    );
                }
                format!("FAIL  {name:<18} {took:>4}s  log: {}", log.display())
            }
        };
        self.summary.push(line.clone());
        more.insert(0, line);
        more
    }

    fn close(&self, base: &str, logs: &Path) -> Vec<String> {
        let mut lines = vec![String::new(), format!("== summary ({base})")];
        lines.extend(self.summary.iter().cloned());
        lines.push(format!(
            "{} passed, {} failed, {} skipped; logs in {}",
            self.passed,
            self.failed,
            self.skipped,
            logs.display()
        ));
        if self.spent {
            lines.push("ci, usage-ledger or sub passed in an earlier run of this database; to run it again from scratch:".into());
            lines.push("  docker compose --profile app down -v && docker compose --profile app up -d --build --wait".into());
        }
        if self.failed > 0 {
            lines.push("the logs of the stack: docker compose --profile app logs --no-color --tail 100 orchestrator mock-ci adam chat researcher browser browser-obscura".into());
        }
        lines
    }
}

pub(super) fn run(env: &Env, asked: &[Scenario]) -> Result<i32> {
    let scenarios = chosen(asked)?;
    require_tools(&["curl", "jq", "git", "openssl"])?;
    let base = edge(env);
    let agents = stack(env, &base)?;
    println!("stack: {base}, agents: {}", or_none(&agents));
    if let Some(why) = scenarios.iter().find_map(|s| missing(*s, &agents)) {
        eprintln!("{why}");
        return Err(Stop(2).into());
    }
    let logs = log_dir(env)?;
    let verbose = env.get("VERBOSE").as_deref() == Some("1");
    let xtask = std::env::current_exe().context("find this program")?;
    let mut tally = Tally::default();
    for scenario in scenarios {
        let name = name(*scenario);
        println!("== {name}");
        let log = logs.join(format!("{name}.log"));
        let started = Instant::now();
        let mut command = Command::new(&xtask);
        command
            .args(["dev", "e2e", &name])
            .env("BASE_URL", &base)
            .current_dir(root());
        let code = logged(command, &log, verbose)?;
        for line in tally.add(&name, code, started.elapsed().as_secs(), &log, verbose) {
            println!("{line}");
        }
    }
    for line in tally.close(&base, &logs) {
        println!("{line}");
    }
    Ok(i32::from(tally.failed > 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::TempDir;

    fn sh(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn nothing_asked_is_every_scenario_and_another_stack_is_refused() -> Result<()> {
        assert_eq!(chosen(&[])?.len(), ALL.len());
        assert_eq!(chosen(&[Scenario::Mcp])?.len(), 1);
        let refused = chosen(&[Scenario::Mcp, Scenario::Split]).unwrap_err();
        assert_eq!(refused.downcast_ref::<Stop>().map(|s| s.0), Some(2));
        Ok(())
    }

    /// A scenario added to the enum is in the list, or is named here as one of another stack.
    #[test]
    fn every_scenario_is_in_the_list_or_needs_another_stack() {
        let left: Vec<String> = Scenario::value_variants()
            .iter()
            .filter(|s| !ALL.contains(s))
            .map(|s| name(*s))
            .collect();
        assert_eq!(
            left,
            [
                "provisioner",
                "split",
                "browser-auth",
                "chat-browser",
                "kagent"
            ]
        );
    }

    #[test]
    fn a_missing_agent_is_named() {
        assert_eq!(missing(Scenario::Search, "chat mock-coder"), None);
        let why = missing(Scenario::Search, "chat mock-coder-releases").unwrap_or_default();
        assert!(
            why.contains("does not list 'mock-coder' (it lists: chat"),
            "{why}"
        );
        let why = missing(Scenario::Greeting, "").unwrap_or_default();
        assert!(why.contains("(it lists: none)"), "{why}");
        assert_eq!(missing(Scenario::Verify, ""), None);
        let why = missing(Scenario::Person, "adam coder-share").unwrap_or_default();
        assert!(why.contains("does not list 'coder-person'"), "{why}");
    }

    #[test]
    fn a_run_leaves_its_code_and_both_outputs() -> Result<()> {
        let tmp = TempDir::new("e2e-all-test")?;
        let log = tmp.path().join("x.log");
        for verbose in [false, true] {
            let code = logged(sh("echo out; echo err >&2; exit 7"), &log, verbose)?;
            assert_eq!(code, 7);
            assert_eq!(fs::read_to_string(&log)?, "out\nerr\n");
        }
        Ok(())
    }

    #[test]
    fn the_summary_counts_and_says_why() -> Result<()> {
        let tmp = TempDir::new("e2e-all-test")?;
        let log = tmp.path().join("x.log");
        let mut tally = Tally::default();
        fs::write(&log, "ok   a\n")?;
        assert_eq!(
            tally.add("verify", 0, 12, &log, false),
            ["ok    verify               12s"]
        );
        fs::write(&log, "SKIP  it ran before\n      reset it\n")?;
        assert_eq!(
            tally.add("ci", 77, 1, &log, false),
            [
                "SKIP  ci                    1s  (it ran before)",
                "      reset it"
            ]
        );
        let many: String = (0..30).map(|n| format!("line {n}\n")).collect();
        fs::write(&log, many)?;
        let said = tally.add("mcp", 1, 3, &log, false);
        assert_eq!(said.len(), 27);
        assert_eq!(said[2], "  | line 5");
        assert_eq!(tally.add("mcp", 1, 3, &log, true).len(), 1);
        let close = tally.close("http://e", Path::new("/l")).join("\n");
        assert!(close.contains("1 passed, 2 failed, 1 skipped; logs in /l"));
        assert!(close.contains("down -v"));
        assert!(close.contains("the logs of the stack"));
        Ok(())
    }
}
