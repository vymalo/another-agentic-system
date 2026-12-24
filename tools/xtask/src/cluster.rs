//! `cargo xtask cluster <job>`: the jobs that drive a kind cluster (kagent, the Platform API, the Agent
//! Router spike, the injector bridge and the end-to-end scenarios of the chart). Add a variant to `Cmd`
//! and a line to `run`; a job with real code gets its own file under `cluster/`. Cluster runs are proven by
//! CI only: the tests here cover the parsing, the commands built and the pure helpers, none of them needs a
//! cluster.

mod backup;
mod bridge;
mod journal;
mod kagent;
mod kagent_check;
mod platform;
mod pooler;
mod postgres;
mod ratelimit;
mod spike;
mod throwaway;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result};
use clap::Subcommand;

use crate::util::{Cmd as Proc, Exit, which};

#[derive(Subcommand)]
pub enum Cmd {
    /// A kind cluster with kagent and one agent, `kagent/hello`, on a scripted model (KAGENT_DIAG=0 turns the diagnostics off)
    KagentUp {
        /// 1.x (Agent Substrate, the default) or 0.10 (an agent as a Deployment)
        #[arg(default_value = "1.x")]
        version: String,
    },
    /// Deletes the kind cluster of kagent-up (KAGENT_VERSION=1.x or 0.10, default 1.x)
    KagentDown,
    /// The checks of dev/kagent that need no cluster: pins, renders, digests, manifests against the CRDs, the mock's mappings
    KagentCheck,
    /// A kind cluster with the published Platform API, for web/e2e-platform (PLATFORM_CHARTS names a folder of other charts)
    PlatformUp,
    /// Deletes the kind cluster of platform-up
    PlatformDown,
    /// The Agent Router spike's kind cluster (UPSTREAM_FILE names another pin file; BRIDGE=1 builds only what spike-bridge needs)
    SpikeUp,
    /// Deletes the spike's kind cluster
    SpikeDown,
    /// The spike's proof: the lease, the balance and the negative controls, with WireMock's journal as the witness
    Spike,
    /// The injector bridge's proof: the chart's own injector objects in the bridge mode, on the cluster's controllers
    SpikeBridge,
    /// The chart's database backups, taken and restored on the current kind cluster
    BackupE2e {
        /// render: only print the objects it would apply, and check them (needs helm, no cluster)
        mode: Option<Mode>,
    },
    /// The chart's database of three instances behind its pooler, with the orchestrator on it, on the current kind cluster
    PoolerE2e {
        /// render: only print the objects it would apply, and check them (needs helm, no cluster)
        mode: Option<Mode>,
    },
    /// The chart's limit per client address, in a real Traefik on the current kind cluster
    RatelimitE2e {
        /// render: only print the objects it would apply, and check them (needs helm, no cluster)
        mode: Option<Mode>,
    },
    /// Undoes what one of the three made, once its standard input closes
    #[command(hide = true)]
    E2eUndo { scenario: String, work: PathBuf },
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Mode {
    Render,
}

pub fn run(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::KagentUp { version } => kagent::up(&version),
        Cmd::KagentDown => kagent::down(std::env::var("KAGENT_VERSION").ok().as_deref()),
        Cmd::KagentCheck => kagent_check::run(),
        Cmd::PlatformUp => platform::up(),
        Cmd::PlatformDown => platform::down(),
        Cmd::SpikeUp => spike::up(),
        Cmd::SpikeDown => spike::down(),
        Cmd::Spike => spike::prove(),
        Cmd::SpikeBridge => bridge::run(),
        Cmd::BackupE2e { mode: None } => throwaway::run(&backup::SCENARIO),
        Cmd::BackupE2e { .. } => throwaway::verdict(backup::render_only()),
        Cmd::PoolerE2e { mode: None } => throwaway::run(&pooler::SCENARIO),
        Cmd::PoolerE2e { .. } => throwaway::verdict(pooler::render_only()),
        Cmd::RatelimitE2e { mode: None } => throwaway::run(&ratelimit::SCENARIO),
        Cmd::RatelimitE2e { .. } => throwaway::verdict(ratelimit::render_only()),
        Cmd::E2eUndo { scenario, work } => {
            let all = [&backup::SCENARIO, &pooler::SCENARIO, &ratelimit::SCENARIO];
            match all.into_iter().find(|s| s.name == scenario) {
                Some(scenario) => throwaway::undo(scenario, &work),
                None => crate::util::refuse!("no scenario {scenario}"),
            }
        }
    }
}

/// The `key=value` lines of a pin file (`dev/kagent/UPSTREAM`, `UPSTREAM.cluster`): comments and
/// blank lines are skipped, `${NAME}` in a value is the value of an earlier line, and the first
/// line of a key wins (what `sed -n 's/^key=//p' | head -n 1` read).
pub fn parse_pins(text: &str) -> BTreeMap<String, String> {
    let mut pins: BTreeMap<String, String> = BTreeMap::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let valid = !key.is_empty()
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !key.starts_with('#');
        if !valid || pins.contains_key(key) {
            continue;
        }
        let mut value = value.to_string();
        for (name, v) in &pins {
            value = value.replace(&format!("${{{name}}}"), v);
        }
        pins.insert(key.to_string(), value);
    }
    pins
}

/// A pin that must be there: the message names the file, as the scripts did.
pub fn pin<'a>(pins: &'a BTreeMap<String, String>, key: &str, file: &str) -> Result<&'a str> {
    match pins.get(key) {
        Some(v) if !v.is_empty() => Ok(v),
        _ => Err(die(format!("{file} has no line {key}="))),
    }
}

/// The digest `helm pull` prints (`Digest: sha256:...`), from its output.
pub fn digest_of(output: &str) -> Option<String> {
    output
        .lines()
        .find_map(|l| l.strip_prefix("Digest: "))
        .map(str::to_string)
}

/// The file `helm pull oci://REF --version VERSION --destination DIR` writes.
pub fn chart_file(dir: &Path, reference: &str, version: &str) -> PathBuf {
    let name = reference.rsplit('/').next().unwrap_or(reference);
    dir.join(format!("{name}-{version}.tgz"))
}

/// Every `sha256:` followed by 64 hex digits in a text, each once, in order of first appearance.
pub fn digests_in(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("sha256:") {
        let tail = &rest[i + 7..];
        let hex: String = tail
            .chars()
            .take_while(|c| matches!(c, '0'..='9' | 'a'..='f'))
            .collect();
        if hex.len() >= 64 {
            let d = format!("sha256:{}", &hex[..64]);
            if !found.contains(&d) {
                found.push(d);
            }
        }
        rest = &rest[i + 7..];
    }
    found
}

/// Prints a message to standard error and returns the error that exits 1 without printing it
/// again (what `echo ... >&2; exit 1` did).
pub fn die(message: impl AsRef<str>) -> anyhow::Error {
    if !message.as_ref().is_empty() {
        eprintln!("{}", message.as_ref());
    }
    Exit(1).into()
}

/// Every tool is on the PATH, or exit 2 with the script's message.
pub fn require_tools(job: &str, tools: &[&str]) -> Result<()> {
    for tool in tools {
        if which(tool).is_none() {
            return Err(crate::util::Refused(format!(
                "{job}: {tool} is required and was not found on the PATH"
            ))
            .into());
        }
    }
    Ok(())
}

/// Runs a command with its streams on the terminal; any exit code but 0 is an error that
/// exits with that code.
pub fn must(cmd: Proc) -> Result<()> {
    crate::util::pass_on(cmd.status()?)
}

/// Sleeps for whole seconds.
pub fn sleep(secs: u64) {
    std::thread::sleep(Duration::from_secs(secs));
}

/// Tries `attempt` up to `times` times, sleeping `secs` between tries; the first `Some` wins.
pub fn poll<T>(times: u32, secs: u64, mut attempt: impl FnMut() -> Option<T>) -> Option<T> {
    for i in 0..times {
        if let Some(v) = attempt() {
            return Some(v);
        }
        if i + 1 < times {
            sleep(secs);
        }
    }
    None
}

/// kubectl and helm pointed at one cluster's context.
#[derive(Clone)]
pub struct Kube {
    pub ctx: String,
}

impl Kube {
    pub fn new(ctx: impl Into<String>) -> Self {
        Self { ctx: ctx.into() }
    }

    pub fn kubectl(&self) -> Proc {
        Proc::new("kubectl").args(["--context", &self.ctx])
    }

    pub fn helm(&self) -> Proc {
        Proc::new("helm").args(["--kube-context", &self.ctx])
    }

    /// `kubectl ARGS`, streams on the terminal; a failure is an error.
    pub fn run(&self, args: &[&str]) -> Result<()> {
        must(self.kubectl().args(args))
    }

    /// `kubectl ARGS`, standard output returned; a failure is an error.
    pub fn out(&self, args: &[&str]) -> Result<String> {
        self.kubectl().args(args).output()
    }

    /// `kubectl ARGS`, its exit code and standard output (standard error thrown away).
    pub fn probe(&self, args: &[&str]) -> Result<(i32, String)> {
        self.kubectl().args(args).probe()
    }

    /// Whether `kubectl ARGS` succeeded, with all output thrown away.
    pub fn ok(&self, args: &[&str]) -> bool {
        self.probe(args).is_ok_and(|(code, _)| code == 0)
    }

    /// `kubectl apply -f FILE`, where the file holds `yaml`.
    pub fn apply_text(&self, dir: &Path, yaml: &str) -> Result<()> {
        let file = dir.join("apply.yaml");
        std::fs::write(&file, yaml).with_context(|| format!("write {}", file.display()))?;
        must(self.kubectl().args(["apply", "-f"]).arg(&file))
    }
}

/// `helm pull URL --version VERSION --destination DIR`: whether it worked, and what it printed
/// (both streams, as `2>&1` read them).
pub fn helm_pull(url: &str, version: &str, dir: &Path, short: bool) -> Result<(bool, String)> {
    let (code, out, err) = Proc::new("helm")
        .args(["pull", url, "--version", version])
        .arg(if short { "-d" } else { "--destination" })
        .arg(dir)
        .capture()?;
    Ok((code == 0, format!("{out}{err}")))
}

/// A child kept running in the background (a `kubectl port-forward`), killed when dropped.
pub struct Background(Option<Child>);

impl Background {
    /// Nothing running yet.
    pub fn none() -> Self {
        Self(None)
    }

    /// Starts `prog args` with standard output thrown away and standard error appended to `log`
    /// (or thrown away).
    pub fn start(cmd: &Proc, log: Option<&Path>) -> Result<Self> {
        let (prog, args) = cmd.parts();
        let stderr = match log {
            Some(p) => Stdio::from(
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(p)
                    .with_context(|| format!("open {}", p.display()))?,
            ),
            None => Stdio::null(),
        };
        let child = Command::new(prog)
            .args(args)
            .stdout(Stdio::null())
            .stderr(stderr)
            .spawn()
            .with_context(|| format!("start {prog}"))?;
        Ok(Self(Some(child)))
    }

    /// Whether the child still runs (`kill -0`).
    pub fn alive(&mut self) -> bool {
        match &mut self.0 {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut c) = self.0.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Prints what a diagnostic command says to standard error, cut to its first `head` lines or its
/// last `tail` lines when asked. Never fails.
pub fn show(title: &str, cmd: Proc, keep: Keep) {
    eprintln!("--- {title}");
    if let Ok((_, out, err)) = cmd.capture() {
        let text = format!("{out}{err}");
        let lines: Vec<&str> = text.lines().collect();
        let shown: &[&str] = match keep {
            Keep::All => &lines,
            Keep::Head(n) => &lines[..lines.len().min(n)],
            Keep::Tail(n) => &lines[lines.len().saturating_sub(n)..],
        };
        for l in shown {
            eprintln!("{l}");
        }
    }
}

#[derive(Clone, Copy)]
pub enum Keep {
    All,
    Head(usize),
    Tail(usize),
}

#[cfg(test)]
mod tests {
    use super::*;

    const D1: &str = "sha256:6ced2268d62f60a3a4347e080d0f33af08a413894845fbfe6b561b1a304764a2";
    const D2: &str = "sha256:10ef1350786b5d21bc002ed54833fd0272ea7cd8182a92977686b7bafa7f67d3";

    #[test]
    fn pins_skip_comments_and_the_first_line_of_a_key_wins() {
        let p = parse_pins("# c\n\na=1\nb=two words\na=2\n#x=3\n");
        assert_eq!(p.get("a").map(String::as_str), Some("1"));
        assert_eq!(p.get("b").map(String::as_str), Some("two words"));
        assert_eq!(p.get("x"), None);
    }

    #[test]
    fn a_pin_expands_the_names_of_earlier_lines() {
        let p = parse_pins("V=0.24.0\nURL=https://h/c-${V}.tgz\n");
        assert_eq!(p["URL"], "https://h/c-0.24.0.tgz");
    }

    #[test]
    fn a_missing_pin_names_the_file_and_the_key() {
        let p = parse_pins("a=1\n");
        assert_eq!(pin(&p, "a", "F").unwrap(), "1");
        assert!(
            pin(&p, "b", "dev/kagent/UPSTREAM").is_err_and(|e| e.downcast_ref::<Exit>().is_some())
        );
    }

    #[test]
    fn the_digest_is_the_line_helm_prints() {
        let out = format!("Pulled: ghcr.io/x/y:1\nDigest: {D1}\n");
        assert_eq!(digest_of(&out).as_deref(), Some(D1));
        assert_eq!(digest_of("Pulled: x\n"), None);
    }

    #[test]
    fn the_chart_file_is_named_after_the_last_path_segment() {
        let f = chart_file(
            Path::new("/t"),
            "ghcr.io/kagent-dev/kagent/helm/kagent-crds",
            "1.0.0-alpha8",
        );
        assert_eq!(f, Path::new("/t/kagent-crds-1.0.0-alpha8.tgz"));
    }

    #[test]
    fn digests_are_found_once_each() {
        let text = format!("a: {D1}\nb: {D2}\nc: {D1}\nd: sha256:short\n");
        assert_eq!(digests_in(&text), [D1, D2]);
    }

    #[test]
    fn kubectl_and_helm_name_their_context() {
        let k = Kube::new("kind-x");
        assert_eq!(
            k.kubectl().args(["get", "pods"]).line(),
            "+ kubectl --context kind-x get pods"
        );
        assert_eq!(
            k.helm().args(["list"]).line(),
            "+ helm --kube-context kind-x list"
        );
    }

    #[test]
    fn polling_stops_at_the_first_answer() {
        let mut n = 0;
        let got = poll(5, 0, || {
            n += 1;
            (n == 3).then_some(n)
        });
        assert_eq!(got, Some(3));
        assert_eq!(poll(2, 0, || None::<u8>), None);
    }

    #[test]
    fn a_missing_tool_is_refused() {
        let err = require_tools("up.sh", &["no-such-tool-xtask"]).unwrap_err();
        assert!(err.downcast_ref::<crate::util::Refused>().is_some());
    }
}
