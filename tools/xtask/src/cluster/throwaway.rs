//! What the end-to-end scenarios of the chart on a kind cluster share (`cluster backup-e2e`,
//! `pooler-e2e`, `ratelimit-e2e`): a scenario installs Helm releases, applies CRDs and deletes
//! namespaces, so it runs only on a throwaway cluster and touches only what it made.
//!
//! * kubectl's current context must be a kind cluster's (`kind-<name>`); `<VAR>_ALLOW_ANY_CONTEXT=1`
//!   says another cluster is a throwaway one too. Checked before anything is made and before the
//!   cleanup is armed.
//! * A cluster that has the CRDs the scenario brings is refused: the scenario would install over
//!   somebody's operator and delete its CRDs afterwards. So is a namespace of its names that exists.
//! * The namespaces carry the label `another-agentic-e2e/made-by=<scenario>`.
//! * The cleanup undoes what the run got as far as making, each step recorded in `made` of the work
//!   directory when it begins. It is a process of its own ([`Cleaner`]), so it also runs when the
//!   scenario is interrupted. When the scenario did not pass, it prints the state of the cluster first,
//!   without any line that holds a credential of the run.

use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use super::{Kube, Proc, parse_pins};
use crate::dev::stack_isolation::Cleaner;
use crate::util::{Exit, TempDir, root, which};

const MADE_BY: &str = "another-agentic-e2e/made-by";
/// The release of every scenario: what examples/restore-cluster.yaml assumes.
pub const RELEASE: &str = "another-agentic-system";
/// The files of the work directory the cleanup reads.
const CONTEXT: &str = "context";
const NAMESPACE: &str = "namespace";
const MADE: &str = "made";
const SECRETS: &str = "secrets";

/// What one scenario is and brings to the cluster.
pub struct Scenario {
    /// Its directory under deploy/chart/tests, its job, and the value of the label.
    pub name: &'static str,
    /// What the names of its variables start with.
    pub var: &'static str,
    /// What it does to a cluster, for the refusal of one that may be somebody's.
    pub does: &'static str,
    /// Its namespaces, as what follows the name of the first.
    pub spaces: &'static [&'static str],
    /// The API groups whose CRDs it installs, and deletes at the end.
    pub groups: &'static [&'static str],
    /// Whose CRDs these are, and why a cluster that has them is refused.
    pub whose: &'static str,
    pub refused: &'static str,
    /// How long one Helm release may take, unless HELM_TIMEOUT says.
    pub helm_timeout: &'static str,
    pub diagnostics: fn(&Lab),
    /// Deletes what must go while the Helm releases are still there.
    pub drain: fn(&Lab),
    pub run: fn(&Lab) -> Result<()>,
}

pub fn step(what: &str) {
    println!("\n== {what}");
}

pub fn ok(what: impl AsRef<str>) {
    println!("ok   {}", what.as_ref());
}

pub fn note(what: impl AsRef<str>) {
    println!("     {}", what.as_ref());
}

/// `${NAME:-default}`.
pub fn var(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// A whole number of seconds from the variable, else `default`.
pub fn seconds(name: &str, default: u64) -> Result<u64> {
    let value = var(name, &default.to_string());
    value
        .parse()
        .with_context(|| format!("{name}={value} is not a number of seconds"))
}

/// The end of a job: a failure is one `FAIL` line on standard error and exit 1.
pub fn verdict(result: Result<()>) -> Result<()> {
    result.map_err(|e| {
        if !e.is::<Exit>() {
            eprintln!("FAIL {e:#}");
        }
        Exit(1).into()
    })
}

pub fn need(tools: &[&str]) -> Result<()> {
    for tool in tools {
        if which(tool).is_none() {
            bail!("{tool} is not installed");
        }
    }
    Ok(())
}

pub fn chart() -> PathBuf {
    root().join("deploy/chart")
}

/// The value of a `key=value` line of the UPSTREAM file of a scenario.
pub fn pin(scenario: &str, key: &str) -> Result<String> {
    let file = chart().join("tests").join(scenario).join("UPSTREAM");
    let text = fs::read_to_string(&file).with_context(|| format!("read {}", file.display()))?;
    match parse_pins(&text).remove(key) {
        Some(value) if !value.is_empty() => Ok(value),
        _ => bail!("{} has no line {key}=", file.display()),
    }
}

/// `helm template` of the chart with `args`.
pub fn render(ns: &str, args: &[String]) -> Result<String> {
    Proc::new("helm")
        .args(["template", RELEASE])
        .arg(chart())
        .args(["--namespace", ns])
        .args(args)
        .output()
}

/// Whether a line of `text` is `line`.
pub fn has(text: &str, line: &str) -> bool {
    count(text, line) > 0
}

/// How many lines of `text` are `line`.
pub fn count(text: &str, line: &str) -> usize {
    text.lines().filter(|l| *l == line).count()
}

/// The `kind:` lines of a render, joined with a space.
pub fn kinds(render: &str) -> Vec<&str> {
    render
        .lines()
        .filter_map(|l| l.strip_prefix("kind: "))
        .collect()
}

/// The quoted value of the first line `<spaces>key: "value"`, empty when there is none.
pub fn quoted<'a>(render: &'a str, key: &str) -> &'a str {
    render
        .lines()
        .find_map(|l| {
            l.trim_start()
                .strip_prefix(key)?
                .strip_prefix(": \"")?
                .strip_suffix('"')
        })
        .unwrap_or_default()
}

/// The namespace of a run: the variable's, else the scenario's name.
pub fn namespace(scenario: &Scenario) -> Result<String> {
    let name = format!("{}_NAMESPACE", scenario.var);
    let ns = var(&name, scenario.name);
    checked_namespace(&name, &ns)?;
    Ok(ns)
}

fn checked_namespace(name: &str, ns: &str) -> Result<()> {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if ns.is_empty() || ns.starts_with('-') || ns.ends_with('-') || !ns.chars().all(allowed) {
        bail!("{name}='{ns}' is not a namespace name");
    }
    if ns.len() > 40 {
        bail!("{name}='{ns}' is longer than 40 characters");
    }
    Ok(())
}

/// What `cmd` printed, without the last newlines. `Err` with `why` and what it said when it failed.
pub fn must(cmd: Proc, why: &str) -> Result<String> {
    checked(cmd.capture()?, why)
}

/// [`must`], with `input` on the command's standard input.
pub fn must_feed(cmd: Proc, input: &[u8], why: &str) -> Result<String> {
    checked(cmd.feed(input)?, why)
}

fn checked((code, out, err): (i32, String, String), why: &str) -> Result<String> {
    if code != 0 {
        bail!("{why}: {}", tail(err.trim_end(), 900));
    }
    Ok(out.trim_end_matches('\n').to_string())
}

/// What `jq -r <args>` printed over `input`, without the last newlines.
pub fn jq(args: &[&str], input: &str) -> Result<String> {
    let cmd = Proc::new("jq").arg("-r").args(args);
    must_feed(cmd, input.as_bytes(), "jq failed")
}

/// Whether `jq -e <program>` over `input` said yes.
pub fn holds(program: &str, input: &str) -> Result<bool> {
    let cmd = Proc::new("jq").args(["-e", program]);
    Ok(cmd.feed(input.as_bytes())?.0 == 0)
}

/// The last `n` bytes, as `tail -c` took them.
pub fn tail(text: &str, n: usize) -> String {
    let start = text.len().saturating_sub(n);
    String::from_utf8_lossy(&text.as_bytes()[start..]).into_owned()
}

/// The first `n` bytes, as `head -c` took them.
pub fn head(text: &str, n: usize) -> String {
    let end = text.len().min(n);
    String::from_utf8_lossy(&text.as_bytes()[..end]).into_owned()
}

/// Tries `attempt` every `every` until it says yes or `limit` seconds passed. An attempt says whether
/// it is there and what it saw, which is what the failure shows; one that fails is not there yet.
pub fn until(
    limit: u64,
    every: Duration,
    what: &str,
    mut attempt: impl FnMut() -> Result<(bool, String)>,
) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(limit);
    loop {
        let (there, saw) = attempt().unwrap_or_else(|e| (false, format!("{e:#}")));
        if there {
            return Ok(());
        }
        if Instant::now() >= deadline {
            bail!(
                "gave up after {limit}s waiting for: {what}. The last attempt said: {}",
                tail(&saw, 900)
            );
        }
        std::thread::sleep(every);
    }
}

/// Bytes of random hex digits from openssl, twice as many digits as `bytes`.
pub fn random_hex(bytes: u8) -> Result<String> {
    let cmd = Proc::new("openssl").args(["rand", "-hex", &bytes.to_string()]);
    must(cmd, "openssl made no random value")
}

fn sha256_of(file: &Path) -> Result<String> {
    let cmd = if which("sha256sum").is_some() {
        Proc::new("sha256sum")
    } else {
        Proc::new("shasum").args(["-a", "256"])
    };
    let line = must(cmd.arg(file), "no SHA-256")?;
    Ok(line.split(' ').next().unwrap_or_default().to_string())
}

/// `text` without the lines that hold one of the run's credentials.
fn redacted(text: &str, secrets: &str) -> String {
    text.lines()
        .filter(|line| {
            !secrets
                .lines()
                .any(|secret| !secret.is_empty() && line.contains(secret))
        })
        .map(|line| format!("{line}\n"))
        .collect()
}

/// A scenario on its cluster, in the process that runs it and in the one that cleans up.
pub struct Lab {
    scenario: &'static Scenario,
    pub kube: Kube,
    pub ns: String,
    work: PathBuf,
}

impl Lab {
    fn open(scenario: &'static Scenario, work: &Path) -> Result<Self> {
        let read = |name: &str| {
            fs::read_to_string(work.join(name)).with_context(|| format!("read {name} of the run"))
        };
        Ok(Self {
            scenario,
            kube: Kube::new(read(CONTEXT)?),
            ns: read(NAMESPACE)?,
            work: work.to_path_buf(),
        })
    }

    /// The namespace whose name is the first's with `suffix`.
    pub fn space(&self, suffix: &str) -> String {
        format!("{}{suffix}", self.ns)
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.work.join(name)
    }

    pub fn write(&self, name: &str, text: &str) -> Result<PathBuf> {
        let file = self.file(name);
        fs::write(&file, text).with_context(|| format!("write {}", file.display()))?;
        Ok(file)
    }

    /// Records what this run is about to make: the cleanup undoes these and nothing else.
    fn made(&self, what: &str) -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.file(MADE))?;
        Ok(writeln!(file, "{what}")?)
    }

    /// The arguments of the records that start with `kind`, the latest first.
    fn records(&self, kind: &str) -> Vec<String> {
        fs::read_to_string(self.file(MADE))
            .unwrap_or_default()
            .lines()
            .rev()
            .filter_map(|l| {
                let (first, rest) = l.split_once(' ').unwrap_or((l, ""));
                (first == kind).then(|| rest.to_string())
            })
            .collect()
    }

    /// Adds a credential of the run: no line that holds it is printed by the diagnostics.
    pub fn secret(&self, value: &str) -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.file(SECRETS))?;
        Ok(writeln!(file, "{value}")?)
    }

    pub fn secrets(&self) -> String {
        fs::read_to_string(self.file(SECRETS)).unwrap_or_default()
    }

    /// `kubectl -n <the first namespace>`.
    pub fn kubectl(&self) -> Proc {
        self.kube.kubectl().args(["-n", &self.ns])
    }

    /// What `kubectl <args>` in the first namespace printed; a failure is an error with `why`.
    pub fn k(&self, args: &[&str], why: &str) -> Result<String> {
        must(self.kubectl().args(args), why)
    }

    /// `kubectl get <what> -o json`.
    pub fn json(&self, what: &[&str]) -> Result<String> {
        let get = self.kubectl().arg("get").args(what).args(["-o", "json"]);
        must(get, &format!("cannot read {}", what.join(" ")))
    }

    /// A field of an object, empty when it is not there.
    pub fn field(&self, object: &str, path: &str) -> String {
        self.k(
            &["get", object, "-o", &format!("jsonpath={{{path}}}")],
            "no field",
        )
        .unwrap_or_default()
    }

    /// The status of a condition of an object, empty when it is not there.
    pub fn condition(&self, object: &str, kind: &str) -> String {
        self.json(&[object])
            .and_then(|json| {
                jq(
                    &[
                        "--arg",
                        "t",
                        kind,
                        r#"[.status.conditions[]? | select(.type == $t) | .status][0] // """#,
                    ],
                    &json,
                )
            })
            .unwrap_or_default()
    }

    pub fn apply(&self, files: &[&Path]) -> Result<()> {
        let mut cmd = self.kubectl().arg("apply");
        for file in files {
            cmd = cmd.arg("-f").arg(file);
        }
        must(cmd, "kubectl apply failed").map(drop)
    }

    /// Waits for a Deployment, in the namespace with this suffix.
    pub fn rollout(&self, suffix: &str, deployment: &str, seconds: u64, why: &str) -> Result<()> {
        let cmd = self
            .kube
            .kubectl()
            .args(["-n", &self.space(suffix), "rollout", "status"])
            .args([
                &format!("deployment/{deployment}"),
                &format!("--timeout={seconds}s"),
            ]);
        must(cmd, why).map(drop)
    }

    /// The image of a Deployment in the namespace with this suffix.
    pub fn image_of(&self, suffix: &str, deployment: &str) -> Result<String> {
        let cmd = self.kube.kubectl().args([
            "-n",
            &self.space(suffix),
            "get",
            "deployment",
            deployment,
            "-o",
            "jsonpath={.spec.template.spec.containers[0].image}",
        ]);
        must(cmd, &format!("no Deployment {deployment}"))
    }

    pub fn make_namespaces(&self) -> Result<()> {
        let mut names = Vec::new();
        for suffix in self.scenario.spaces {
            let name = self.space(suffix);
            let object = jq(
                &[
                    "-n",
                    "--arg",
                    "n",
                    &name,
                    "--arg",
                    "k",
                    MADE_BY,
                    "--arg",
                    "v",
                    self.scenario.name,
                    r#"{apiVersion: "v1", kind: "Namespace", metadata: {name: $n, labels: {($k): $v}}}"#,
                ],
                "",
            )?;
            let create = self.kube.kubectl().args(["create", "-f", "-"]);
            must_feed(
                create,
                object.as_bytes(),
                &format!("cannot make the namespace {name}"),
            )?;
            // Not before: a namespace this run did not make is not emptied by the cleanup.
            self.made("namespaces")?;
            names.push(name);
        }
        let last = names.pop().unwrap_or_default();
        ok(format!(
            "namespaces {} and {last} made, with the label {MADE_BY}={}",
            names.join(", "),
            self.scenario.name
        ));
        Ok(())
    }

    /// Puts the scenario's label on objects of the first namespace.
    pub fn label(&self, objects: &[&str]) -> Result<()> {
        let cmd = self
            .kubectl()
            .arg("label")
            .args(objects)
            .arg(format!("{MADE_BY}={}", self.scenario.name));
        must(cmd, "kubectl label failed").map(drop)
    }

    /// A StorageClass of the name the chart asks for: on kind, the provisioner of `standard` under it.
    pub fn storage_class(&self, class: &str) -> Result<()> {
        let kube = |args: &[&str]| self.kube.kubectl().args(args);
        if self.kube.ok(&["get", "storageclass", class]) {
            note(format!(
                "the cluster has a StorageClass {class} already: it is used, and it is not removed"
            ));
            return Ok(());
        }
        let standard = must(
            kube(&["get", "storageclass", "standard", "-o", "json"]),
            &format!(
                "the cluster has no StorageClass {class} and no StorageClass standard to copy the provisioner from"
            ),
        )?;
        let provisioner = jq(&[".provisioner // empty"], &standard)?;
        if provisioner.is_empty() {
            bail!("the StorageClass standard has no provisioner to copy for {class}");
        }
        let copy = jq(
            &[
                "--arg",
                "n",
                class,
                "--arg",
                "k",
                MADE_BY,
                "--arg",
                "v",
                self.scenario.name,
                r#"{apiVersion: "storage.k8s.io/v1", kind: "StorageClass", metadata: {name: $n, labels: {($k): $v}}, provisioner: .provisioner, reclaimPolicy: (.reclaimPolicy // "Delete"), volumeBindingMode: (.volumeBindingMode // "WaitForFirstConsumer")}"#,
            ],
            &standard,
        )?;
        self.made(&format!("storageclass {class}"))?;
        must_feed(
            kube(&["apply", "-f", "-"]),
            copy.as_bytes(),
            "cannot make the StorageClass",
        )?;
        ok(format!(
            "StorageClass {class} made with the provisioner {provisioner} (the one of standard)"
        ));
        Ok(())
    }

    /// Downloads the chart the UPSTREAM file of `scenario` pins as `<key>_url` and compares it with
    /// `<key>_sha256`.
    pub fn download(&self, scenario: &str, key: &str, name: &str) -> Result<PathBuf> {
        let url = pin(scenario, &format!("{key}_url"))?;
        let want = pin(scenario, &format!("{key}_sha256"))?;
        let file = self.file(name);
        let curl = Proc::new("curl")
            .args(["-fsSL", "--retry", "3", "--retry-delay", "3", "-o"])
            .arg(&file)
            .arg(&url);
        must(curl, &format!("cannot download {url}"))?;
        let got = sha256_of(&file)?;
        if got != want {
            bail!(
                "{url} has SHA-256 {got}, the UPSTREAM file of {scenario} pins {want} ({key}_sha256): the file moved or the pin is wrong"
            );
        }
        ok(format!("{name} is {want}"));
        Ok(file)
    }

    /// `helm install`, recorded first: its CRDs are this run's too.
    pub fn install(&self, release: &str, chart: &Path, suffix: &str, args: &[&str]) -> Result<()> {
        self.made("crds")?;
        self.made(&format!("release {release} {}", self.space(suffix)))?;
        self.helm("install", release, chart, suffix, args)
    }

    pub fn helm(
        &self,
        verb: &str,
        release: &str,
        chart: &Path,
        suffix: &str,
        args: &[&str],
    ) -> Result<()> {
        let (code, out, err) = self
            .kube
            .helm()
            .args([verb, release])
            .arg(chart)
            .args(["--namespace", &self.space(suffix)])
            .args(args)
            .args([
                "--wait",
                "--timeout",
                &var("HELM_TIMEOUT", self.scenario.helm_timeout),
            ])
            .capture()?;
        if code != 0 {
            let said = redacted(&format!("{out}{err}"), &self.secrets());
            let lines: Vec<&str> = said.lines().collect();
            println!("{}", lines[lines.len().saturating_sub(30)..].join("\n"));
            bail!("helm {verb} {release} did not finish");
        }
        Ok(())
    }

    /// Starts a command that runs beside the scenario, with these files as its standard streams; the
    /// cleanup ends it if the scenario cannot.
    pub fn beside(&self, cmd: &Proc, stdin: Stdio, out: &str, err: Option<&str>) -> Result<Beside> {
        let file = |name: &str| fs::File::create(self.file(name));
        let (prog, args) = cmd.parts();
        let child = Command::new(prog)
            .args(args)
            .stdin(stdin)
            .stdout(file(out)?)
            .stderr(err.map_or_else(|| Ok(Stdio::null()), |name| file(name).map(Stdio::from))?)
            .spawn()
            .with_context(|| format!("start {prog}"))?;
        let beside = Beside {
            child,
            made: self.file(MADE),
        };
        self.made(&format!("process {}", beside.child.id()))?;
        Ok(beside)
    }

    /// A `::group::` of what these commands say, each cut to its last lines (0: all of them).
    pub fn group(&self, title: &str, commands: Vec<(Proc, usize)>) {
        println!("::group::{title}");
        let secrets = self.secrets();
        for (cmd, keep) in commands {
            // Best effort: the diagnostics of a cluster in trouble.
            let Ok((_, out, err)) = cmd.capture() else {
                continue;
            };
            let said = redacted(&format!("{out}{err}"), &secrets);
            let lines: Vec<&str> = said.lines().collect();
            let skip = if keep == 0 {
                0
            } else {
                lines.len().saturating_sub(keep)
            };
            for line in &lines[skip..] {
                println!("{line}");
            }
        }
        println!("::endgroup::");
    }

    /// `kubectl -n <the namespace with this suffix> <args>`, for [`Lab::group`].
    pub fn asks(&self, suffix: &str, args: &[&str], keep: usize) -> (Proc, usize) {
        let cmd = self.kube.kubectl().args(["-n", &self.space(suffix)]);
        (cmd.args(args), keep)
    }

    /// Everything the pods of these namespaces logged, and these objects of the first namespace as
    /// YAML: where no credential may be. How many lines were read.
    pub fn no_credential_in(&self, suffixes: &[&str], objects: &str) -> Result<usize> {
        let mut everything = String::new();
        for suffix in suffixes {
            let ns = self.space(suffix);
            let kubectl = |args: &[&str]| self.kube.kubectl().args(["-n", &ns]).args(args);
            let (_, pods) = kubectl(&["get", "pods", "-o", "name"]).probe()?;
            for pod in pods.lines() {
                let logs = kubectl(&["logs", pod, "--all-containers", "--tail=-1"]);
                everything.push_str(&logs.probe()?.1);
            }
        }
        let yaml = self.kubectl().args(["get", objects, "-o", "yaml"]);
        everything.push_str(&yaml.probe()?.1);
        if everything.is_empty() {
            bail!("nothing was read for the credentials check");
        }
        let lines = everything.lines().count();
        if redacted(&everything, &self.secrets()).lines().count() != lines {
            bail!(
                "a credential of this run (a password, a key or a token) is in a log or an object of the namespaces (the line is not printed)"
            );
        }
        Ok(lines)
    }

    /// Deletes a namespace with the scenario's label, and waits until it is gone.
    pub fn delete_namespace(&self, name: &str) {
        let ours = self
            .kube
            .probe(&["get", "namespace", name, "-o", "json"])
            .is_ok_and(|(code, json)| {
                let program = format!(
                    r#".metadata.labels["{MADE_BY}"] == "{}""#,
                    self.scenario.name
                );
                code == 0 && holds(&program, &json).unwrap_or(false)
            });
        if ours {
            self.kube.ok(&[
                "delete",
                "namespace",
                name,
                "--ignore-not-found",
                "--wait=true",
                "--timeout=180s",
            ]);
        }
    }

    /// Deletes every object of a kind in the first namespace, waiting for them to go.
    pub fn delete_all(&self, kind: &str, seconds: u64) {
        // Best effort: the namespace goes after them.
        let _ = self
            .kubectl()
            .args(["delete", kind, "--all", "--ignore-not-found"])
            .args(["--wait=true", &format!("--timeout={seconds}s")])
            .capture();
    }

    fn crds(&self) -> Vec<String> {
        let (_, names) = self
            .kube
            .probe(&["get", "crd", "-o", "name"])
            .unwrap_or_default();
        names
            .lines()
            .filter(|name| in_groups(name, self.scenario.groups))
            .map(str::to_string)
            .collect()
    }

    fn undo(&self) {
        let ended = self.records("ended");
        for pid in self.records("process") {
            if ended.contains(&pid) {
                continue;
            }
            // The scenario was killed: the child may have gone with it.
            let _ = Proc::new("kill").arg(pid).capture();
        }
        let namespaces = !self.records("namespaces").is_empty();
        if namespaces && self.records("passed").is_empty() {
            (self.scenario.diagnostics)(self);
        }
        if namespaces {
            (self.scenario.drain)(self);
        }
        for release in self.records("release") {
            let (name, ns) = release.split_once(' ').unwrap_or_default();
            let helm = self.kube.helm().args(["uninstall", name]);
            // Best effort: its namespace goes next.
            let _ = helm
                .args(["--namespace", ns, "--timeout", "120s"])
                .capture();
        }
        if namespaces {
            for suffix in self.scenario.spaces {
                self.delete_namespace(&self.space(suffix));
            }
        }
        if !self.records("crds").is_empty() {
            // The charts keep their CRDs when they are uninstalled. None was in the cluster before this
            // run (it would have been refused), so they are this run's.
            for crd in self.crds() {
                self.kube
                    .ok(&["delete", &crd, "--ignore-not-found", "--wait=false"]);
            }
        }
        for class in self.records("storageclass") {
            self.kube
                .ok(&["delete", "storageclass", &class, "--ignore-not-found"]);
        }
    }
}

/// A process of [`Lab::beside`], ended when this is dropped.
pub struct Beside {
    child: Child,
    made: PathBuf,
}

impl Drop for Beside {
    fn drop(&mut self) {
        // Both fail only when it ended by itself.
        let _ = self.child.kill();
        let _ = self.child.wait();
        // Its number may be another process's from now on: the cleanup must not end that one.
        if let Ok(mut file) = fs::OpenOptions::new().append(true).open(&self.made) {
            let _ = writeln!(file, "ended {}", self.child.id());
        }
    }
}

/// Whether the CRD `customresourcedefinition.../<plural>.<group>` is of one of the groups.
fn in_groups(name: &str, groups: &[&str]) -> bool {
    groups.iter().any(|group| {
        name.strip_suffix(group)
            .is_some_and(|plural| plural.ends_with('.'))
    })
}

/// Refuses a cluster that may be somebody's: its context, its CRDs, its namespaces.
fn a_throwaway_cluster(scenario: &'static Scenario, ns: &str) -> Result<Kube> {
    let (_, context) = Proc::new("kubectl")
        .args(["config", "current-context"])
        .probe()?;
    let context = context.trim_end();
    if context.is_empty() {
        bail!("kubectl has no current context");
    }
    let variable = format!("{}_ALLOW_ANY_CONTEXT", scenario.var);
    if !context.starts_with("kind-") {
        if var(&variable, "") != "1" {
            bail!(
                "kubectl's current context is '{context}', not a kind cluster's (kind-<name>): this scenario {}, so it will not run against it. {variable}=1 says it is a throwaway cluster",
                scenario.does
            );
        }
        println!(
            "::warning::kubectl's context '{context}' is not a kind cluster's: {variable}=1 says it is a throwaway one"
        );
    }
    let kube = Kube::new(context);
    if !kube.ok(&["get", "--raw=/readyz"]) {
        bail!("the cluster of the context '{context}' does not answer");
    }
    let lab = Lab {
        scenario,
        kube,
        ns: ns.to_string(),
        work: PathBuf::new(),
    };
    let there = lab.crds();
    if !there.is_empty() {
        let some = &there[..there.len().min(3)];
        bail!(
            "the cluster has CRDs of {} already ({} ...): {}",
            scenario.whose,
            some.join(" "),
            scenario.refused
        );
    }
    for suffix in scenario.spaces {
        let name = lab.space(suffix);
        if lab.kube.ok(&["get", "namespace", &name]) {
            bail!(
                "the namespace {name} exists: a leftover of an earlier run (kubectl delete namespace {name}, if it has the label {MADE_BY}={}) or somebody's",
                scenario.name
            );
        }
    }
    Ok(lab.kube)
}

/// Runs a scenario on the current cluster, and undoes what it made however it ends.
pub fn run(scenario: &'static Scenario) -> Result<()> {
    verdict(guarded(scenario))
}

fn guarded(scenario: &'static Scenario) -> Result<()> {
    let ns = namespace(scenario)?;
    need(&["kubectl", "helm", "jq", "curl", "openssl", "tar"])?;
    if which("sha256sum").is_none() && which("shasum").is_none() {
        bail!("neither sha256sum nor shasum is installed");
    }
    let kube = a_throwaway_cluster(scenario, &ns)?;
    let work = TempDir::new(scenario.name)?;
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(work.path(), fs::Permissions::from_mode(0o700))?;
    }
    fs::write(work.path().join(CONTEXT), &kube.ctx)?;
    fs::write(work.path().join(NAMESPACE), &ns)?;
    let cleaner = Cleaner::start_in(
        "cluster",
        &[
            OsStr::new("e2e-undo"),
            OsStr::new(scenario.name),
            work.path().as_os_str(),
        ],
    )?;
    let lab = Lab::open(scenario, work.path())?;
    // Said before the diagnostics, which the cleanup prints.
    let result = verdict((scenario.run)(&lab));
    if result.is_ok() {
        lab.made("passed")?;
    }
    drop(cleaner);
    result
}

/// The body of the process that cleans up: it waits for the scenario to end.
pub fn undo(scenario: &'static Scenario, work: &Path) -> Result<()> {
    // Closed by the parent, or by its death.
    std::io::stdin().read_to_end(&mut Vec::new())?;
    Lab::open(scenario, work)?.undo();
    fs::remove_dir_all(work).with_context(|| format!("remove {}", work.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_namespace_name_of_forty_characters_is_taken() {
        let taken = |ns: &str| checked_namespace("X", ns).is_ok();
        assert!(taken("backup-e2e"));
        assert!(taken(&"a".repeat(40)));
        for bad in ["", "-a", "a-", "A", "a_b", &"a".repeat(41)] {
            assert!(!taken(bad), "{bad}");
        }
    }

    #[test]
    fn a_line_with_a_credential_is_not_printed() {
        assert_eq!(
            redacted("a\nkey=s3cret\nb\n", "\ns3cret\nother\n"),
            "a\nb\n"
        );
        assert_eq!(redacted("a\nb\n", ""), "a\nb\n");
    }

    #[test]
    fn a_crd_is_told_by_its_whole_group() {
        let groups = ["traefik.io", "cert-manager.io"];
        let crd = |name: &str| in_groups(&format!("customresourcedefinition/{name}"), &groups);
        assert!(crd("middlewares.traefik.io"));
        assert!(!crd("orders.acme.cert-manager.io.example.org"));
        assert!(!crd("x.nottraefik.io"));
    }

    #[test]
    fn a_wait_ends_with_what_the_last_attempt_saw() {
        let mut n = 0;
        let counted = until(5, Duration::ZERO, "three", || {
            n += 1;
            Ok((n == 3, String::new()))
        });
        assert!(counted.is_ok() && n == 3);
        let gave_up = until(0, Duration::ZERO, "never", || bail!("not yet")).unwrap_err();
        assert_eq!(
            gave_up.to_string(),
            "gave up after 0s waiting for: never. The last attempt said: not yet"
        );
    }

    #[test]
    fn a_quoted_value_is_the_first_of_its_key() {
        let render = "a:\n  size: \"10Gi\"\n  size: \"2Gi\"\n  resize: \"1\"\n";
        assert_eq!(quoted(render, "size"), "10Gi");
        assert_eq!(quoted(render, "none"), "");
    }
}
