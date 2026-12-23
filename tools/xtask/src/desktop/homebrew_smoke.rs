//! `cargo xtask desktop homebrew-smoke`: installs the released app from a throwaway tap and checks
//! it is there. It proves installation, checksums and executable presence, not GUI startup,
//! Gatekeeper acceptance, notarization, or authentication against a live service.
//!
//! CI: .github/workflows/homebrew-smoke.yml, on macOS and Linux runners. It reads `VERSION`,
//! `MACOS_ARM64_SHA`, `MACOS_X64_SHA`, `LINUX_X64_SHA` and `LINUX_ARM64_SHA`; a variable that is
//! not set stops it (an empty one goes on to the tap writer, which refuses it).
//!
//! apps/tauri/scripts/check-release-workflows.mjs reads this file and asserts the tap name and the
//! two install commands.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use crate::util::{Cmd, is_executable, pass_on};

// A tap's repository prefix is implicit: vymalo/homebrew-smoke would be canonicalized by Homebrew
// to vymalo/smoke, not the name passed to install.
const TAP: &str = "vymalo/release-smoke";

const VARIABLES: [&str; 5] = [
    "VERSION",
    "MACOS_ARM64_SHA",
    "MACOS_X64_SHA",
    "LINUX_X64_SHA",
    "LINUX_ARM64_SHA",
];

/// Where the runner keeps what the job looks at. Tests point both at a scratch directory.
struct Layout {
    linux_brew: PathBuf,
    applications: PathBuf,
}

impl Layout {
    fn runner() -> Self {
        Self {
            linux_brew: "/home/linuxbrew/.linuxbrew/bin/brew".into(),
            applications: "/Applications".into(),
        }
    }
}

/// The environment the children get on top of this process's own.
#[derive(Default)]
struct Env(Vec<(String, String)>);

impl Env {
    fn cmd(&self, prog: impl AsRef<std::ffi::OsStr>) -> Cmd {
        let mut cmd = Cmd::new(prog);
        for (name, value) in &self.0 {
            cmd = cmd.env(name, value);
        }
        cmd
    }

    fn get(&self, name: &str) -> Option<String> {
        self.0
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .or_else(|| std::env::var(name).ok())
    }

    /// `command -v`, on the children's `PATH`.
    fn which(&self, prog: &str) -> Option<PathBuf> {
        std::env::split_paths(&self.get("PATH")?)
            .map(|d| d.join(prog))
            .find(|p| is_executable(p))
    }

    /// Runs it with the streams on the terminal; its exit code is the job's.
    fn run(&self, prog: &str, args: &[&str]) -> Result<()> {
        pass_on(self.cmd(prog).args(args).status()?)
    }

    /// `$(prog args)`: its output without the trailing newlines.
    fn read(&self, prog: &str, args: &[&str]) -> Result<String> {
        let (code, out) = self.cmd(prog).args(args).output_code()?;
        pass_on(code)?;
        Ok(out.trim_end_matches('\n').to_string())
    }
}

/// `test -x` and `test -d`, with a line that says which failed.
fn executable(path: &Path) -> Result<()> {
    if !is_executable(path) {
        bail!("{} is not an executable file", path.display());
    }
    Ok(())
}

/// The environment `eval "$(brew shellenv)"` leaves. bash evaluates Homebrew's own lines, so no
/// shell syntax is parsed here; `env -0` hands back what it set.
fn linux_env(mut env: Env, layout: &Layout) -> Result<Env> {
    executable(&layout.linux_brew)?;
    let (code, out) = env
        .cmd("bash")
        .args([
            "-c",
            r#"set -euo pipefail; eval "$("$1" shellenv)"; env -0"#,
            "bash",
        ])
        .arg(&layout.linux_brew)
        .output_code()?;
    pass_on(code)?;
    env.0.extend(
        out.split('\0')
            .filter_map(|pair| pair.split_once('='))
            .map(|(n, v)| (n.to_string(), v.to_string())),
    );
    let found = env.which("brew");
    if found.as_deref() != Some(layout.linux_brew.as_path()) {
        bail!(
            "brew on PATH is {}, not {}",
            found.map_or_else(|| "missing".into(), |p| p.display().to_string()),
            layout.linux_brew.display()
        );
    }
    Ok(env)
}

fn smoke(layout: &Layout, mut env: Env) -> Result<()> {
    if env.read("uname", &["-s"])? == "Linux" {
        env = linux_env(env, layout)?;
    }
    env.run("brew", &["--version"])?;

    env.run("brew", &["tap-new", "--no-git", TAP])?;
    // As the shell expanded that line: the repository first, then each variable.
    let repository = env.read("brew", &["--repository", TAP])?;
    let mut values = Vec::with_capacity(VARIABLES.len());
    for name in VARIABLES {
        match env.get(name) {
            Some(value) => values.push(value),
            None => bail!("{name}: unbound variable"),
        }
    }
    let mut write = vec!["apps/tauri/scripts/write-homebrew-tap.mjs", &repository];
    write.extend(values.iter().map(String::as_str));
    env.run("node", &write)?;

    let package = format!("{TAP}/another-agentic");
    if env.read("uname", &["-s"])? == "Darwin" {
        // Fully qualifying the Cask grants package-specific trust on Homebrew 7.
        // Do not bypass quarantine or mark the entire tap trusted.
        env.run("brew", &["install", "--cask", &package])?;
        let app = layout.applications.join("another-agentic.app");
        if !app.is_dir() {
            bail!("{} is not a directory", app.display());
        }
        executable(&app.join("Contents/MacOS/another-agentic"))
    } else {
        env.run("brew", &["install", "--formula", &package])?;
        let prefix = env.read("brew", &["--prefix"])?;
        executable(&Path::new(&prefix).join("bin/another-agentic"))
    }
}

pub fn run() -> Result<()> {
    smoke(&Layout::runner(), Env::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::{Exit, scratch};
    use std::fs;

    /// Writes a program. `install` makes the file that runs, not this process: a program another test starts holds this
    /// process's open files until it has started, and Linux does not run a file that is open for writing (ETXTBSY).
    fn stub(path: &Path, body: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text = path.with_extension("text");
        fs::write(&text, format!("#!/bin/sh\n{body}\n")).unwrap();
        let made = Cmd::new("install")
            .args(["-m", "755"])
            .arg(&text)
            .arg(path)
            .status();
        assert_eq!(made.unwrap(), 0, "install {}", path.display());
    }

    /// A runner of `os` whose brew, node and uname write their arguments to `calls`.
    struct Runner {
        dir: PathBuf,
        layout: Layout,
        vars: Vec<(String, String)>,
    }

    impl Runner {
        fn new(name: &str, os: &str) -> Self {
            let dir = scratch(&format!("brew-{name}"));
            let bin = dir.join("bin");
            let linux_brew = dir.join("linuxbrew/bin/brew");
            let applications = dir.join("Applications");
            let calls = dir.join("calls");
            stub(&bin.join("uname"), &format!("echo {os}"));
            stub(
                &bin.join("node"),
                &format!("echo \"node $*\" >> {}", calls.display()),
            );
            let brew = format!(
                r#"[ "$1" = shellenv ] && {{ echo "export PATH=\"{shims}:$PATH\";"; exit 0; }}
echo "brew $*" >> {calls}
[ "$FAIL_BREW" = "$1" ] && exit 9
case "$1 $2" in
  "--repository "*) echo {dir}/tap ;;
  "--prefix ") echo {dir}/prefix ;;
  "install --formula") [ -n "$NO_PAYLOAD" ] || {{ mkdir -p {dir}/prefix/bin; : > {dir}/prefix/bin/another-agentic; chmod 755 {dir}/prefix/bin/another-agentic; }} ;;
  "install --cask") [ -n "$NO_PAYLOAD" ] || {{ mkdir -p {app}/Contents/MacOS; : > {app}/Contents/MacOS/another-agentic; chmod 755 {app}/Contents/MacOS/another-agentic; }} ;;
esac"#,
                shims = linux_brew.parent().unwrap().display(),
                calls = calls.display(),
                dir = dir.display(),
                app = applications.join("another-agentic.app").display(),
            );
            stub(&linux_brew, &brew);
            stub(&bin.join("brew"), &brew);
            let mut vars = vec![(
                "PATH".to_string(),
                format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
            )];
            for (n, v) in VARIABLES.iter().zip(["1.2.3", "a", "b", "c", "d"]) {
                vars.push((n.to_string(), v.to_string()));
            }
            Self {
                layout: Layout {
                    linux_brew,
                    applications,
                },
                vars,
                dir,
            }
        }

        fn set(mut self, name: &str, value: &str) -> Self {
            self.vars.push((name.into(), value.into()));
            self
        }

        fn run(&self) -> Result<()> {
            smoke(&self.layout, Env(self.vars.clone()))
        }

        fn calls(&self) -> String {
            fs::read_to_string(self.dir.join("calls")).unwrap_or_default()
        }
    }

    fn code(result: Result<()>) -> i32 {
        match result {
            Ok(()) => 0,
            Err(e) => e.downcast_ref::<Exit>().map_or(1, |x| x.0),
        }
    }

    #[test]
    fn linux_installs_the_formula_from_the_throwaway_tap() {
        let r = Runner::new("linux", "Linux");
        r.run().expect("passes");
        let dir = r.dir.display();
        assert_eq!(
            r.calls(),
            format!(
                "brew --version\nbrew tap-new --no-git vymalo/release-smoke\n\
                 brew --repository vymalo/release-smoke\n\
                 node apps/tauri/scripts/write-homebrew-tap.mjs {dir}/tap 1.2.3 a b c d\n\
                 brew install --formula vymalo/release-smoke/another-agentic\nbrew --prefix\n"
            )
        );
    }

    #[test]
    fn macos_installs_the_cask_and_looks_for_the_app() {
        let r = Runner::new("darwin", "Darwin");
        r.run().expect("passes");
        assert!(
            r.calls()
                .ends_with("brew install --cask vymalo/release-smoke/another-agentic\n")
        );
    }

    #[test]
    fn a_missing_payload_fails_on_both_systems() {
        for os in ["Linux", "Darwin"] {
            let r = Runner::new(&format!("nopayload-{os}"), os).set("NO_PAYLOAD", "1");
            assert_eq!(code(r.run()), 1, "{os}");
        }
    }

    #[test]
    fn a_failing_brew_step_keeps_its_exit_code() {
        for step in ["--version", "tap-new", "install"] {
            let r = Runner::new(&format!("fail{step}"), "Linux").set("FAIL_BREW", step);
            assert_eq!(code(r.run()), 9, "{step}");
        }
    }

    #[test]
    fn linux_needs_the_linuxbrew_brew() {
        let r = Runner::new("nobrew", "Linux");
        fs::remove_file(&r.layout.linux_brew).unwrap();
        assert_eq!(code(r.run()), 1);
        assert_eq!(r.calls(), "");
    }

    /// The other tests of this process start programs all the time, so a stub must be safe to run beside them.
    #[test]
    fn a_stub_runs_while_other_threads_start_programs() {
        let dir = scratch("brew-busy");
        // as these tests do, with a PATH of its own: the child looks through it while it still has this process's files
        let path = format!("{}/usr/bin:/bin", "/none:".repeat(200));
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    while !done.load(std::sync::atomic::Ordering::Relaxed) {
                        let _ = std::process::Command::new("true")
                            .env("PATH", &path)
                            .status();
                    }
                });
            }
            let failed: Vec<String> = (0..200)
                .filter_map(|i| {
                    let program = dir.join(format!("stub-{i}"));
                    stub(&program, "exit 0");
                    let run = std::process::Command::new(&program).status();
                    run.err().map(|e| format!("{i}: {e}"))
                })
                .collect();
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            assert_eq!(failed, Vec::<String>::new());
        });
    }

    #[test]
    fn an_unset_variable_stops_it_before_the_tap_is_written() {
        let mut r = Runner::new("unset", "Linux");
        r.vars.retain(|(n, _)| n != "LINUX_X64_SHA");
        if std::env::var_os("LINUX_X64_SHA").is_none() {
            let e = r.run().expect_err("refused");
            assert_eq!(e.to_string(), "LINUX_X64_SHA: unbound variable");
            assert!(!r.calls().contains("node "));
        }
    }
}
