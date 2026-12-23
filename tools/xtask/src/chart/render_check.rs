//! `cargo xtask chart render-check <section>`: assertions on the rendered chart, the properties the
//! design depends on, so a careless edit to the templates or values fails CI instead of exposing the
//! deployment. `deploy/chart/tests/render-check.sh` is the entry point: it calls this job for each
//! section that has moved here (#1120). Needs helm and grep.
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

mod baseline;
mod text;

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::{Context, Result};
use clap::ValueEnum;

use crate::util::{Exit, TempDir, root};

#[derive(Clone, Copy, Debug, PartialEq, ValueEnum)]
pub enum Section {
    /// The base render and what the values drive: secrets, configuration, exposure, images, pods, network policies
    Baseline,
}

/// The values file under every render of a [`Spec`].
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Base {
    /// examples/netcup.values.yaml with the mobile app links off.
    Netcup,
    /// examples/netcup.values.yaml as it is: the mobile app links on, with placeholders.
    NetcupAsIs,
}

/// One `helm template`: what decides its output.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Spec {
    pub release: &'static str,
    pub namespace: &'static str,
    pub base: Base,
    pub args: Vec<String>,
}

/// The base render with `args` added.
pub fn spec(args: &[&str]) -> Spec {
    Spec {
        release: "another-agentic-system",
        namespace: "another-agentic-system",
        base: Base::Netcup,
        args: args.iter().map(|a| (*a).to_string()).collect(),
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
        println!("{line}");
        self.lines.push(line);
    }
}

type Checks = Box<dyn FnOnce(&mut Sheet, &str) -> Result<()>>;

enum Step {
    /// The render must succeed (the job stops if it does not); the checks read it.
    Read(Spec, Checks),
    /// `check <name> renders ...` and `check <name> fails renders ...`.
    Exit(String, Spec, bool),
    /// A check that reads no render.
    Plain(String, Box<dyn FnOnce() -> Result<bool>>),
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

    fn specs(&self) -> Vec<Spec> {
        let mut specs: Vec<Spec> = Vec::new();
        for step in &self.steps {
            if let Step::Read(spec, _) | Step::Exit(_, spec, _) = step
                && !specs.contains(spec)
            {
                specs.push(spec.clone());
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
                Step::Plain(name, check) => {
                    let passed = check()?;
                    sheet.check(&name, passed);
                }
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
        Ok(Self {
            dir,
            netcup,
            netcup_off,
            tmp,
        })
    }

    fn render(&self, spec: &Spec) -> Result<Rendered> {
        let base = match spec.base {
            Base::Netcup => &self.netcup_off,
            Base::NetcupAsIs => &self.netcup,
        };
        let out = Command::new("helm")
            .args(["template", spec.release])
            .arg(&self.dir)
            .args(["--namespace", spec.namespace, "-f"])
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
    let mut child = Command::new("grep")
        .args(options)
        .arg("--")
        .arg(pattern)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("start grep")?;
    let mut stdin = child.stdin.take().context("no standard input")?;
    let input = input.to_owned();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let out = child.wait_with_output().context("run grep")?;
    // `grep -q` stops at the first match and closes the pipe: not an error here.
    let _ = writer.join();
    Ok((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    ))
}

pub fn run(section: Section) -> Result<()> {
    let chart = std::sync::Arc::new(Chart::new()?);
    let mut plan = Plan::default();
    match section {
        Section::Baseline => baseline::plan(&mut plan, &chart)?,
    }
    let jobs = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let sheet = plan.run(&|spec| chart.render(spec), jobs)?;
    if sheet.failed {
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

    #[test]
    fn grep_is_the_extended_dialect() {
        assert!(grep(&["-Eq"], "^a{2}(b|c)$", "x\naab\n").unwrap().0);
        assert!(!grep(&["-Eq"], "^a{2}$", "a\n").unwrap().0);
        assert!(!grep(&["-Eq"], "", "").unwrap().0);
    }
}
