//! `cargo xtask chart render-check [section]`: assertions on the rendered chart, the properties the
//! design depends on, so a careless edit to the templates or values fails CI instead of exposing the
//! deployment. With no section it runs every section in the order of [`Section`], as the deploy
//! workflow does, and fails if a check of any of them fails or a render the checks read does.
//! Needs helm, grep, awk, sed, sort and diff.
//!
//! The base render is examples/netcup.values.yaml (the values of the Application on netcup, with
//! placeholders for the model) with the mobile app links off: most cases prove an optional subsystem
//! is absent. The production default is the opposite: mobile links are live and deliberately refuse
//! a render until the owner supplies real app identities ([`Base::Netcup`] keeps that proof).
//!
//! A section is a list of [`Plan`] steps: the helm arguments, and the checks on that render. Every
//! set of arguments is rendered once, in parallel; the checks then run in the order written, and
//! print one `ok` or `FAIL` line each. A text match is a real `grep` on the same text the shell
//! script matched, so a pattern means here what it meant there.

mod account_erase;
mod agent_listener;
mod agent_names;
mod agent_registry;
mod alerts;
mod artifacts_s3;
mod backups;
mod base_path;
mod baseline;
mod bff_only;
mod binary_check;
mod browser_agent;
mod browser_tokens;
mod caddy;
mod chat_folder;
mod cloud_agents;
mod cors;
mod dac_plane;
mod database;
mod db_scaling;
mod edge_stamp;
mod external_database;
mod external_edge;
mod files_host;
mod github_link;
mod injector;
mod kill_switch;
mod leaf;
mod memory;
mod migrate;
mod mobile_links;
mod model_relay;
mod model_secret;
mod openbao;
mod own_keys;
mod person;
mod platform_api;
mod policy;
mod project_reader;
mod provisioner;
mod rate_limit;
mod redis_sessions;
mod refusals;
mod replicas;
mod report_reader;
mod run_routes;
mod sharing;
mod shipped_values;
mod signup;
mod text;
mod tool_servers;
mod user_secrets;

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::ValueEnum;

use crate::util::{Exit, TempDir, root};

#[derive(Clone, Copy, Debug, PartialEq, ValueEnum)]
pub enum Section {
    /// The base render and what the values drive: secrets, configuration, exposure, images, pods, network policies
    Baseline,
    /// The model's address from the AWS secret (`model.baseUrlFromSecret`)
    ModelSecret,
    /// Web search and the tool servers
    ToolServers,
    /// What `_validate.tpl` stops
    Refusals,
    /// One database cluster, the coders' roles and databases, and their goldens
    Database,
    /// Sharing a thread (ADR 0040)
    Sharing,
    /// oauth2-proxy's sessions in Redis
    RedisSessions,
    /// Tokens in the browser (ADR 0054)
    BrowserTokens,
    /// The browser agent (ADR 0057)
    BrowserAgent,
    /// Artifacts in S3, and RustFS (ADR 0032)
    ArtifactsS3,
    /// The public files host of RustFS (ADR 0058)
    FilesHost,
    /// The Job that moves the directory store's files into the bucket (ADR 0058)
    Migrate,
    /// The keys of the stored secrets (ADR 0046)
    UserSecrets,
    /// Calls from the apps: `orchestrator.cors.allowedOrigins` (ADR 0047)
    Cors,
    /// The claimed Android/iOS HTTPS link (ADR 0047)
    MobileLinks,
    /// Backups of the database cluster (`backup.enabled`)
    Backups,
    /// The chat agent's folder is the dev stack's
    ChatFolder,
    /// Agents with other names (ADR 0049)
    AgentNames,
    /// A limit per client address at the Ingress (`ingress.rateLimit`)
    RateLimit,
    /// Example alert rules (`alerts.enabled`)
    Alerts,
    /// Scaling the database and the connection pooler
    DbScaling,
    /// The run routes' internal listener and the operator's pod-minute meter
    RunRoutes,
    /// The platform's agent registry (`orchestrator.agents.registry`)
    AgentRegistry,
    /// A person's own agents on the platform, and the provisioner's pod identity
    Provisioner,
    /// A person's own cloud agents
    CloudAgents,
    /// A person's own model keys (ADR 0137)
    OwnKeys,
    /// The orchestrator's service account and signing leaf, and the wire of each agent
    Leaf,
    /// A person's own coder on dac-plane
    DacPlane,
    /// The OpenBao secret store (`orchestrator.secrets.store`)
    Openbao,
    /// The model-credential injector and its bridge mode
    Injector,
    /// The BFF-only shape: the web and the edge off
    BffOnly,
    /// `orchestrator.basePath` and `networkPolicy.callers`
    BasePath,
    /// An external database (`database.external`)
    ExternalDatabase,
    /// Several orchestrator replicas, and its pool and statement bound
    Replicas,
    /// The edge's identity stamp (`auth.mode`), its NetworkPolicy and the agent verify
    EdgeStamp,
    /// The agents' listener
    AgentListener,
    /// The shipped values.yaml, signing clients and follow roles
    ShippedValues,
    /// The web behind an external edge (`web.apiOrigin`)
    ExternalEdge,
    /// The GitHub link (`orchestrator.links.github`)
    GithubLink,
    /// The lease Redis CA and the `person` section
    Person,
    /// Erasing an account, and the one service that may ask for it (ADR 0098)
    AccountErase,
    /// The kill switch, and the one service through which staff block a person
    KillSwitch,
    ModelRelay,
    /// The one service through which support staff list the answer reports
    ReportReader,
    /// Shared projects, and the one service that counts their work
    ProjectReader,
    Memory,
    /// The sign-up gate and the hook it asks
    Signup,
    /// The Platform API under /v1
    PlatformApi,
    /// The configuration the orchestrator binary accepts (needs `ORCH_BIN`; skipped without it)
    BinaryCheck,
}

/// The values that put the search pod on.
const WS_ON: [&str; 8] = [
    "--set",
    "webSearch.enabled=true",
    "--set",
    "webSearch.image.tag=sha-abc1234",
    "--set",
    "webSearch.searxngUrl=http://searxng.search.svc:8080",
    "--set",
    "webSearch.searxngTo[0].podSelector.matchLabels.app=searxng",
];

/// The values file under every render of a [`Spec`].
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Base {
    /// examples/netcup.values.yaml with the mobile app links off.
    Netcup,
    /// examples/netcup.values.yaml as it is: the mobile app links on, with placeholders.
    NetcupAsIs,
    /// A values file with an issuer and no host.
    NoHost,
}

/// One `helm template`: what decides its output.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Spec {
    pub release: &'static str,
    pub namespace: &'static str,
    pub base: Base,
    pub args: Vec<String>,
    /// A second render of the same arguments ([`again`]).
    pub second: bool,
}

/// The base render with `args` added.
pub fn spec(args: &[&str]) -> Spec {
    Spec {
        release: "another-agentic-system",
        namespace: "another-agentic-system",
        base: Base::Netcup,
        args: args.iter().map(|a| (*a).to_string()).collect(),
        second: false,
    }
}

/// The same render, run a second time. A check that two renders are the same byte for byte must not
/// read one render twice: it would pass on a template that renders something new each time.
pub fn again(spec: Spec) -> Spec {
    Spec {
        second: true,
        ..spec
    }
}

/// `helm template <release> <chart> --namespace <namespace>` on the base values, with `args` added.
/// An empty namespace is left to helm.
pub fn bare(release: &'static str, namespace: &'static str, args: &[&str]) -> Spec {
    Spec {
        release,
        namespace,
        ..spec(args)
    }
}

/// What one `helm template` answered.
pub struct Rendered {
    pub ok: bool,
    pub out: String,
    pub err: String,
}

/// The `ok` and `FAIL` lines.
#[derive(Default)]
pub struct Sheet {
    pub failed: bool,
    lines: Vec<String>,
}

impl Sheet {
    pub fn check(&mut self, name: &str, passed: bool) {
        let line = if passed {
            format!("ok   {name}")
        } else {
            self.failed = true;
            format!("FAIL {name}")
        };
        self.say(&line);
    }

    fn say(&mut self, line: &str) {
        println!("{line}");
        self.lines.push(line.to_string());
    }
}

type Checks = Box<dyn FnOnce(&mut Sheet, &str) -> Result<()>>;
type RunsCheck = Box<dyn FnOnce(&[&Rendered]) -> Result<bool>>;

enum Step {
    /// The render must succeed (the job stops if it does not); the checks read it.
    Read(Spec, Checks),
    /// `check <name> renders ...` and `check <name> fails renders ...`.
    Exit(String, Spec, bool),
    /// A check that reads how several renders ended; a failed one does not stop the job.
    Runs(String, Vec<Spec>, RunsCheck),
    /// As [`Step::Says`], with the other line the script prints: it says how the render ended.
    Saying(&'static str, &'static str, Spec),
    /// The render is refused, and what it says on stderr holds the fixed text.
    Says(&'static str, &'static str, Spec),
    /// A check that reads no render.
    Plain(String, Box<dyn FnOnce() -> Result<bool>>),
    /// A line that says what was not checked.
    Note(&'static str),
}

/// The steps of a section, in the order their lines are printed.
#[derive(Default)]
pub struct Plan {
    steps: Vec<Step>,
}

impl Plan {
    pub fn read(
        &mut self,
        spec: Spec,
        checks: impl FnOnce(&mut Sheet, &str) -> Result<()> + 'static,
    ) {
        self.steps.push(Step::Read(spec, Box::new(checks)));
    }

    /// The render must succeed; nothing reads it (yet).
    pub fn require(&mut self, spec: Spec) {
        self.read(spec, |_, _| Ok(()));
    }

    /// One check on the render, which must succeed.
    pub fn check(
        &mut self,
        name: &'static str,
        spec: Spec,
        check: impl FnOnce(&str) -> Result<bool> + 'static,
    ) {
        self.read(spec, move |sheet, out| {
            let passed = check(out)?;
            sheet.check(name, passed);
            Ok(())
        });
    }

    pub fn runs(
        &mut self,
        name: impl Into<String>,
        specs: Vec<Spec>,
        check: impl FnOnce(&[&Rendered]) -> Result<bool> + 'static,
    ) {
        self.steps
            .push(Step::Runs(name.into(), specs, Box::new(check)));
    }

    /// The render is refused AND the refusal says `pattern`, so a render that fails for another
    /// reason does not pass for this one.
    pub fn refused_says(&mut self, pattern: &'static str, desc: &'static str, spec: Spec) {
        self.steps.push(Step::Says(pattern, desc, spec));
    }

    /// The render fails, and with that reason (not another check's).
    pub fn refused_saying(&mut self, words: &'static str, desc: &'static str, spec: Spec) {
        self.steps.push(Step::Saying(words, desc, spec));
    }

    /// The render is refused.
    pub fn refuses(&mut self, name: impl Into<String>, spec: Spec) {
        self.steps.push(Step::Exit(name.into(), spec, false));
    }

    /// The render succeeds.
    pub fn accepts(&mut self, name: impl Into<String>, spec: Spec) {
        self.steps.push(Step::Exit(name.into(), spec, true));
    }

    pub fn plain(
        &mut self,
        name: impl Into<String>,
        check: impl FnOnce() -> Result<bool> + 'static,
    ) {
        self.steps.push(Step::Plain(name.into(), Box::new(check)));
    }

    pub fn note(&mut self, line: &'static str) {
        self.steps.push(Step::Note(line));
    }

    fn specs(&self) -> Vec<Spec> {
        let mut specs: Vec<Spec> = Vec::new();
        for step in &self.steps {
            let of_step = match step {
                Step::Read(spec, _)
                | Step::Exit(_, spec, _)
                | Step::Says(_, _, spec)
                | Step::Saying(_, _, spec) => std::slice::from_ref(spec),
                Step::Runs(_, specs, _) => specs,
                Step::Plain(..) | Step::Note(_) => &[],
            };
            for spec in of_step {
                if !specs.contains(spec) {
                    specs.push(spec.clone());
                }
            }
        }
        specs
    }

    /// Renders each distinct [`Spec`] once, then runs the steps in order.
    fn run(
        self,
        render: &(dyn Fn(&Spec) -> Result<Rendered> + Sync),
        jobs: usize,
    ) -> Result<Sheet> {
        let renders = render_all(&self.specs(), render, jobs)?;
        let mut sheet = Sheet::default();
        for step in self.steps {
            match step {
                Step::Read(spec, checks) => {
                    let rendered = &renders[&spec];
                    if !rendered.ok {
                        eprint!("{}", rendered.err);
                        eprintln!(
                            "the render that the next checks read failed: {:?}",
                            spec.args
                        );
                        return Err(Exit(1).into());
                    }
                    checks(&mut sheet, &rendered.out)?;
                }
                Step::Exit(name, spec, want) => sheet.check(&name, renders[&spec].ok == want),
                Step::Runs(name, specs, check) => {
                    let ended: Vec<&Rendered> = specs.iter().map(|s| &renders[s]).collect();
                    let passed = check(&ended)?;
                    sheet.check(&name, passed);
                }
                Step::Says(pattern, desc, spec) => {
                    if grep(&["-Fq"], pattern, &renders[&spec].err)?.0 {
                        sheet.check(&format!("refused: {desc}"), true);
                    } else {
                        let why = format!("not refused, or not for the reason '{pattern}'");
                        sheet.check(&format!("refused: {desc} ({why})"), false);
                    }
                }
                Step::Saying(words, desc, spec) => {
                    let rendered = &renders[&spec];
                    let why = rendered.err.trim_end_matches('\n');
                    if rendered.ok {
                        sheet.check(&format!("refused: {desc}"), false);
                    } else if grep(&["-Fq"], words, why)?.0 {
                        sheet.check(&format!("refused: {desc}"), true);
                    } else {
                        let last = why.lines().last().unwrap_or_default();
                        sheet.check(
                            &format!("refused: {desc}, but not for that reason: {last}"),
                            false,
                        );
                    }
                }
                Step::Plain(name, check) => {
                    let passed = check()?;
                    sheet.check(&name, passed);
                }
                Step::Note(line) => sheet.say(line),
            }
        }
        Ok(sheet)
    }
}

/// Renders `specs` on up to `jobs` threads.
fn render_all(
    specs: &[Spec],
    render: &(dyn Fn(&Spec) -> Result<Rendered> + Sync),
    jobs: usize,
) -> Result<HashMap<Spec, Rendered>> {
    let chunk = specs.len().div_ceil(jobs.max(1)).max(1);
    std::thread::scope(|scope| {
        let workers: Vec<_> = specs
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|spec| Ok((spec.clone(), render(spec)?)))
                        .collect::<Result<Vec<_>>>()
                })
            })
            .collect();
        let mut all = HashMap::new();
        for worker in workers {
            let part = worker
                .join()
                .map_err(|_| anyhow::anyhow!("a render thread panicked"))?;
            all.extend(part?);
        }
        Ok(all)
    })
}

/// The chart and the two base values files.
pub struct Chart {
    pub dir: PathBuf,
    netcup: PathBuf,
    netcup_off: PathBuf,
    no_host: PathBuf,
    /// Where a section writes a values file of its own.
    pub tmp: TempDir,
}

impl Chart {
    fn new() -> Result<Self> {
        let dir = root().join("deploy/chart");
        let netcup = dir.join("examples/netcup.values.yaml");
        let tmp = TempDir::new("render-check")?;
        let netcup_off = tmp.path().join("base.values.yaml");
        let mut base = std::fs::read(&netcup).context("read the netcup values")?;
        base.extend_from_slice(b"\nmobileAppLinks:\n  enabled: false\n");
        std::fs::write(&netcup_off, base)?;
        let no_host = tmp.path().join("no-host.values.yaml");
        std::fs::write(
            &no_host,
            "auth:\n  issuer: https://auth.example.org/realms/x\n",
        )?;
        Ok(Self {
            dir,
            netcup,
            netcup_off,
            no_host,
            tmp,
        })
    }

    /// The path of a file of the chart, as a helm argument.
    pub fn file(&self, path: &str) -> String {
        self.dir.join(path).display().to_string()
    }

    fn render(&self, spec: &Spec) -> Result<Rendered> {
        let base = match spec.base {
            Base::Netcup => &self.netcup_off,
            Base::NetcupAsIs => &self.netcup,
            Base::NoHost => &self.no_host,
        };
        let mut helm = Command::new("helm");
        helm.args(["template", spec.release]).arg(&self.dir);
        if !spec.namespace.is_empty() {
            helm.args(["--namespace", spec.namespace]);
        }
        let out = helm
            .arg("-f")
            .arg(base)
            .args(&spec.args)
            // deploy.yml wraps Helm to give positive CI renders test-only mobile identities. These
            // checks deliberately prove that a deployment without them is refused, so every
            // invocation here must reach Helm directly.
            .env("AGENTIC_SKIP_MOBILE_LINK_FIXTURE", "1")
            .current_dir(root())
            .stdin(Stdio::null())
            .output()
            .context("run helm")?;
        Ok(Rendered {
            ok: out.status.success(),
            out: String::from_utf8_lossy(&out.stdout).into_owned(),
            err: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

/// `grep <options> -- <pattern>` over `input`: whether it matched, and what it printed.
pub fn grep(options: &[&str], pattern: &str, input: &str) -> Result<(bool, String)> {
    let mut grep = Command::new("grep");
    grep.args(options).arg("--").arg(pattern);
    filter(grep, pattern, input)
}

/// `awk <program>` over `input`: whether it left with 0, and what it printed.
pub fn awk(program: &str, input: &str) -> Result<(bool, String)> {
    let mut awk = Command::new("awk");
    awk.arg(program);
    filter(awk, program, input)
}

/// `awk -v <name>=<value>... <program>` over `input`.
pub fn awk_with(vars: &[(&str, &str)], program: &str, input: &str) -> Result<(bool, String)> {
    let mut awk = Command::new("awk");
    for (name, value) in vars {
        awk.arg("-v").arg(format!("{name}={value}"));
    }
    awk.arg(program);
    filter(awk, program, input)
}

/// `awk <program>` over `input`, with variables of the environment (`ENVIRON`).
pub fn awk_env(env: &[(&str, &str)], program: &str, input: &str) -> Result<(bool, String)> {
    let mut awk = Command::new("awk");
    awk.envs(env.iter().copied()).arg(program);
    filter(awk, program, input)
}

/// What `diff` prints for the two texts.
pub fn diff(one: &str, two: &str) -> Result<String> {
    let tmp = TempDir::new("render-check-diff")?;
    let (a, b) = (tmp.path().join("one"), tmp.path().join("two"));
    std::fs::write(&a, one)?;
    std::fs::write(&b, two)?;
    let mut diff = Command::new("diff");
    diff.arg(a).arg(b);
    Ok(filter(diff, "diff", "")?.1)
}

/// `<program> <args>` over `input`, with variables added to the environment.
pub fn tool(
    program: &str,
    args: &[&str],
    env: &[(&str, &str)],
    input: &str,
) -> Result<(bool, String)> {
    let mut command = Command::new(program);
    command.args(args).envs(env.iter().copied());
    filter(command, program, input)
}

/// What `program` prints for `input` (`sort`).
pub fn pipe(program: &str, input: &str) -> Result<String> {
    Ok(filter(Command::new(program), program, input)?.1)
}

/// Runs a `grep` or an `awk`: status 0 is a match, 1 is none, and anything else is an error of the
/// tool (a broken pattern, for one), never "no match": a `lacks` would pass on it. A 1 with a message
/// is an error too: GNU awk leaves with 1 on a program it cannot read, where mawk leaves with 2.
fn filter(mut command: Command, pattern: &str, input: &str) -> Result<(bool, String)> {
    let tool = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("start {tool}"))?;
    let mut stdin = child.stdin.take().context("no standard input")?;
    let input = input.to_owned();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let out = child
        .wait_with_output()
        .with_context(|| format!("run {tool}"))?;
    // `grep -q` stops at the first match and closes the pipe: not an error here.
    let _ = writer.join();
    let said = String::from_utf8_lossy(&out.stderr);
    let matched = match out.status.code() {
        Some(0) => true,
        Some(1) if said.is_empty() => false,
        _ => anyhow::bail!(
            "{tool} failed ({}) on the pattern {pattern:?}: {}",
            out.status,
            said.trim_end()
        ),
    };
    eprint!("{said}");
    Ok((matched, String::from_utf8_lossy(&out.stdout).into_owned()))
}

/// The steps of one section.
fn plan_of(section: Section, plan: &mut Plan, chart: &Arc<Chart>) -> Result<()> {
    match section {
        Section::Baseline => baseline::plan(plan, chart)?,
        Section::ModelSecret => model_secret::plan(plan, chart),
        Section::ToolServers => tool_servers::plan(plan, chart),
        Section::Refusals => refusals::plan(plan, chart),
        Section::Database => database::plan(plan, chart),
        Section::Sharing => sharing::plan(plan, chart),
        Section::RedisSessions => redis_sessions::plan(plan, chart),
        Section::BrowserTokens => browser_tokens::plan(plan, chart),
        Section::BrowserAgent => browser_agent::plan(plan, chart),
        Section::ArtifactsS3 => artifacts_s3::plan(plan, chart),
        Section::FilesHost => files_host::plan(plan, chart),
        Section::Migrate => migrate::plan(plan, chart),
        Section::UserSecrets => user_secrets::plan(plan, chart),
        Section::Cors => cors::plan(plan, chart),
        Section::MobileLinks => mobile_links::plan(plan, chart),
        Section::Backups => backups::plan(plan, chart),
        Section::ChatFolder => chat_folder::plan(plan, chart),
        Section::AgentNames => agent_names::plan(plan, chart),
        Section::RateLimit => rate_limit::plan(plan, chart),
        Section::Alerts => alerts::plan(plan, chart),
        Section::DbScaling => db_scaling::plan(plan, chart),
        Section::RunRoutes => run_routes::plan(plan, chart),
        Section::AgentRegistry => agent_registry::plan(plan, chart),
        Section::Provisioner => provisioner::plan(plan, chart),
        Section::CloudAgents => cloud_agents::plan(plan, chart),
        Section::OwnKeys => own_keys::plan(plan, chart),
        Section::Leaf => leaf::plan(plan, chart),
        Section::DacPlane => dac_plane::plan(plan, chart),
        Section::Openbao => openbao::plan(plan, chart),
        Section::Injector => injector::plan(plan, chart),
        Section::BffOnly => bff_only::plan(plan, chart),
        Section::BasePath => base_path::plan(plan, chart),
        Section::ExternalDatabase => external_database::plan(plan, chart),
        Section::Replicas => replicas::plan(plan, chart),
        Section::EdgeStamp => edge_stamp::plan(plan, chart),
        Section::AgentListener => agent_listener::plan(plan, chart),
        Section::ShippedValues => shipped_values::plan(plan, chart),
        Section::ExternalEdge => external_edge::plan(plan, chart),
        Section::GithubLink => github_link::plan(plan, chart),
        Section::Person => person::plan(plan, chart),
        Section::AccountErase => account_erase::plan(plan, chart),
        Section::KillSwitch => kill_switch::plan(plan, chart),
        Section::ModelRelay => model_relay::plan(plan, chart),
        Section::ReportReader => report_reader::plan(plan, chart),
        Section::ProjectReader => project_reader::plan(plan, chart),
        Section::Memory => memory::plan(plan),
        Section::Signup => signup::plan(plan, chart),
        Section::PlatformApi => platform_api::plan(plan, chart),
        Section::BinaryCheck => binary_check::plan(plan, chart),
    }
    Ok(())
}

/// Runs the sections one after the other, each to its end whatever became of the others, and says
/// whether any failed: a check, or a render that checks read (which ends its own section).
fn run_sections(
    sections: &[Section],
    jobs: usize,
    plan_of: impl Fn(Section, &mut Plan) -> Result<()>,
    render: &(dyn Fn(&Spec) -> Result<Rendered> + Sync),
) -> bool {
    let mut failed = false;
    for &section in sections {
        let mut plan = Plan::default();
        match plan_of(section, &mut plan).and_then(|()| plan.run(render, jobs)) {
            Ok(sheet) => failed |= sheet.failed,
            Err(error) => {
                // `Exit` has said why already.
                if !error.is::<Exit>() {
                    eprintln!("Error: {error:?}");
                }
                failed = true;
            }
        }
    }
    failed
}

pub fn run(section: Option<Section>) -> Result<()> {
    let chart = Arc::new(Chart::new()?);
    let sections = match &section {
        Some(one) => std::slice::from_ref(one),
        None => Section::value_variants(),
    };
    let jobs = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let failed = run_sections(
        sections,
        jobs,
        |section, plan| plan_of(section, plan, &chart),
        &|spec| chart.render(spec),
    );
    if section.is_none() {
        println!("render checks {}", if failed { "FAILED" } else { "passed" });
    }
    if failed {
        return Err(Exit(1).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_spec_is_rendered_once_and_the_lines_keep_their_order() {
        let renders = AtomicUsize::new(0);
        let mut plan = Plan::default();
        plan.read(spec(&[]), |s, out| {
            s.check("reads", out == "[]");
            Ok(())
        });
        plan.refuses("refused", spec(&["bad"]));
        plan.accepts("accepted", spec(&["bad"]));
        plan.plain("plain", || Ok(true));
        plan.read(spec(&[]), |s, _| {
            s.check("again", false);
            Ok(())
        });
        let sheet = plan
            .run(
                &|s| {
                    renders.fetch_add(1, Ordering::Relaxed);
                    Ok(Rendered {
                        ok: s.args.is_empty(),
                        out: format!("{:?}", s.args),
                        err: String::new(),
                    })
                },
                4,
            )
            .unwrap();
        assert_eq!(renders.load(Ordering::Relaxed), 2);
        assert!(sheet.failed);
        assert_eq!(
            sheet.lines,
            [
                "ok   reads",
                "ok   refused",
                "FAIL accepted",
                "ok   plain",
                "FAIL again"
            ]
        );
    }

    #[test]
    fn a_render_asked_for_again_is_run_again() {
        let renders = AtomicUsize::new(0);
        let mut plan = Plan::default();
        plan.runs("same", vec![spec(&[]), again(spec(&[]))], |r| {
            Ok(r[0].out == r[1].out)
        });
        let sheet = plan
            .run(
                &|_| {
                    let n = renders.fetch_add(1, Ordering::Relaxed);
                    Ok(Rendered {
                        ok: true,
                        out: n.to_string(),
                        err: String::new(),
                    })
                },
                1,
            )
            .unwrap();
        assert_eq!(sheet.lines, ["FAIL same"]);
    }

    #[test]
    fn a_failed_render_that_is_read_stops_the_job() {
        let mut plan = Plan::default();
        plan.read(spec(&[]), |_, _| Ok(()));
        let failed = plan.run(
            &|_| {
                Ok(Rendered {
                    ok: false,
                    out: String::new(),
                    err: String::new(),
                })
            },
            1,
        );
        assert!(failed.is_err());
    }

    /// A section whose one render is read by one check.
    fn reading(section: Section, plan: &mut Plan) -> Result<()> {
        let args = match section {
            Section::Baseline => "broken",
            Section::Sharing => "fails-the-check",
            _ => "fine",
        };
        plan.read(spec(&[args]), move |sheet, out| {
            sheet.check(args, out != "fails-the-check");
            Ok(())
        });
        Ok(())
    }

    /// Runs [`reading`] over `sections`: whether it failed, and the sections it planned.
    fn run_reading(sections: &[Section]) -> (bool, Vec<Section>) {
        let planned = std::cell::RefCell::new(Vec::new());
        let failed = run_sections(
            sections,
            2,
            |section, plan| {
                planned.borrow_mut().push(section);
                reading(section, plan)
            },
            &|s| {
                Ok(Rendered {
                    ok: s.args != ["broken"],
                    out: s.args.concat(),
                    err: String::new(),
                })
            },
        );
        (failed, planned.into_inner())
    }

    #[test]
    fn sections_that_all_pass_do_not_fail() {
        let sections = [Section::Cors, Section::Alerts];
        assert_eq!(run_reading(&sections), (false, sections.to_vec()));
    }

    #[test]
    fn a_failed_check_fails_the_run_and_the_later_sections_still_run() {
        let sections = [Section::Cors, Section::Sharing, Section::Alerts];
        assert_eq!(run_reading(&sections), (true, sections.to_vec()));
    }

    #[test]
    fn a_failed_render_that_is_read_fails_the_run_and_the_later_sections_still_run() {
        let sections = [Section::Cors, Section::Baseline, Section::Alerts];
        assert_eq!(run_reading(&sections), (true, sections.to_vec()));
    }

    #[test]
    fn a_section_that_cannot_be_planned_fails_the_run() {
        let failed = run_sections(
            &[Section::Cors],
            1,
            |_, _| anyhow::bail!("no chart"),
            &|_| unreachable!(),
        );
        assert!(failed);
    }

    #[test]
    fn every_section_runs_in_the_order_the_script_had() {
        let names: Vec<String> = Section::value_variants()
            .iter()
            .filter_map(|s| s.to_possible_value())
            .map(|v| v.get_name().to_string())
            .collect();
        assert_eq!(
            names.join(" "),
            "baseline model-secret tool-servers refusals database sharing redis-sessions \
             browser-tokens browser-agent artifacts-s3 files-host migrate user-secrets cors \
             mobile-links backups chat-folder agent-names rate-limit alerts db-scaling run-routes \
             agent-registry provisioner cloud-agents own-keys leaf dac-plane openbao injector bff-only \
             base-path external-database replicas edge-stamp agent-listener shipped-values \
             external-edge github-link person account-erase kill-switch model-relay report-reader project-reader memory signup platform-api binary-check"
        );
    }

    #[test]
    fn grep_is_the_extended_dialect() {
        assert!(grep(&["-Eq"], "^a{2}(b|c)$", "x\naab\n").unwrap().0);
        assert!(!grep(&["-Eq"], "^a{2}$", "a\n").unwrap().0);
        assert!(!grep(&["-Eq"], "", "").unwrap().0);
    }

    #[test]
    fn a_broken_pattern_is_an_error_that_names_it_and_not_a_missing_match() {
        let broken = grep(&["-Eq"], "(unclosed", "x\n").unwrap_err();
        assert!(broken.to_string().contains("(unclosed"), "{broken}");
        let broken = awk("/(/ {", "x\n").unwrap_err();
        assert!(broken.to_string().contains("awk failed"), "{broken}");
        assert!(!awk("END { exit 1 }", "").unwrap().0);
    }

    #[test]
    fn a_tool_that_leaves_with_1_and_a_message_is_an_error() {
        // what GNU awk does with a program it cannot read
        let mut tool = Command::new("sh");
        tool.args(["-c", "echo 'syntax error' >&2; exit 1"]);
        let broken = filter(tool, "/(/ {", "x\n").unwrap_err();
        assert!(broken.to_string().contains("syntax error"), "{broken}");
    }
}
