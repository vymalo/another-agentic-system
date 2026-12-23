//! An agent configured at run time (MVP slice 1): a change to the folder the coder reads changes its
//! answer after a restart, with no rebuild.
//!
//! The coder reads its agent folder (instructions, card) once, at startup, from the directory
//! mounted at /etc/adam/agent (`ADAM_AGENT_DIR` in compose.yaml): dev/coder/agent, or the directory
//! `CODER_AGENT_DIR` names. The scenario:
//! 1. copies that folder and gives the copy another name (`display_name: Cody` in the instructions,
//!    `card.name: Cody`);
//! 2. restarts the coder on the copy: `CODER_AGENT_DIR=<copy> docker compose --profile app up -d
//!    --no-build --wait coder`. The same image, no build, only a new container;
//! 3. checks that the coder's own card (public, on `CODER_PORT`) names Cody, then runs the `greeting`
//!    scenario against the copy: a new thread says "hi" and the answer is "I'm Cody", and the system
//!    prompt the model got says "Your name is Cody.";
//! 4. puts the coder back on the folder it was on and runs `greeting` against it again: "I'm Adam"
//!    (the vendored folder's name). A process that outlives this one puts it back too when a check
//!    failed or this one was stopped.
//!
//! A greeting right after a restart can meet a connection the orchestrator still holds to the old
//! container: each is tried up to three times, five seconds apart.
//!
//! It exits 77 (a skip, see dev/e2e-all.sh) when `docker compose` is not here or the coder is not a
//! service of this compose project: it needs the Docker daemon of the machine that runs the stack,
//! because the copy is a directory of this machine. It is for the offline stack (compose.yaml):
//! restarting the coder of `-f compose.live.yaml` with this command would drop the override.
//!
//! Variables: `CODER_AGENT_DIR` (the folder the stack mounts; dev/coder/agent when unset),
//! `CODER_PORT` (8090, where the coder's card is served), `NEW_NAME` (Cody, the name of the copy) and
//! those of the `greeting` scenario, passed through. Needs curl, jq and docker compose.

use std::any::Any;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use anyhow::{Context, Result, bail};

use super::docker::Docker;
use super::talk::or_none;
use super::{Env, Sheet, Stop, fetch_ok, finished, jqr};
use crate::dev::stack_isolation::Cleaner;
use crate::util::{TempDir, chmod_tree, root};

/// Written into the work directory while the coder runs on the copy.
const RESTART_NEEDED: &str = "restart-needed";

/// What the scenario starts, and how it waits; a test puts stand-ins here.
struct Tools {
    docker: Docker,
    /// The command of the `greeting` scenario; it reads `AGENT_DIR`.
    greeting: Vec<String>,
    /// Between two tries of a greeting.
    pause: Duration,
    watch: fn(&Path) -> Result<Box<dyn Any>>,
}

fn real_docker() -> Docker {
    Docker::of(vec!["docker".into()])
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let xtask = std::env::current_exe().context("find xtask")?;
    let greeting = [&xtask.display().to_string(), "dev", "e2e", "greeting"];
    let tools = Tools {
        docker: real_docker(),
        greeting: greeting.map(String::from).to_vec(),
        pause: Duration::from_secs(5),
        watch: |dir| {
            Ok(Box::new(Cleaner::start(&[
                OsStr::new("e2e-folder-restore"),
                dir.as_os_str(),
            ])?))
        },
    };
    run_with(env, sheet, &tools)
}

fn run_with(env: &Env, sheet: &mut Sheet, tools: &Tools) -> Result<i32> {
    let body = body(env, sheet, tools);
    finished(sheet, body, "agent folder e2e")
}

/// The coder, on the folder the variables of `docker` name.
fn up(docker: &Docker) -> Result<Output> {
    docker.app(&[
        "up",
        "-d",
        "--no-build",
        "--wait",
        "--wait-timeout",
        "180",
        "coder",
    ])
}

/// The last five lines of what a command said.
fn tail(out: &Output) -> String {
    let all = [out.stdout.as_slice(), out.stderr.as_slice()].concat();
    let all = String::from_utf8_lossy(&all);
    let lines: Vec<&str> = all.lines().collect();
    lines[lines.len().saturating_sub(5)..].join("\n")
}

/// Puts the coder back on the folder it was on, if it was moved off it: the variables of this
/// process are the caller's, so an unset `CODER_AGENT_DIR` gives the default mount again.
fn put_back(docker: &Docker, dir: &Path) {
    if dir.join(RESTART_NEEDED).exists() && !up(docker).is_ok_and(|out| out.status.success()) {
        eprintln!(
            "could not put the coder back on its folder: run: docker compose --profile app up -d coder"
        );
    }
}

/// The body of the process that restores the stack: it waits for the scenario to end.
pub(in super::super) fn restore(dir: &Path) -> Result<()> {
    // Closed by the parent, or by its death.
    std::io::stdin().read_to_end(&mut Vec::new())?;
    put_back(&real_docker(), dir);
    std::fs::remove_dir_all(dir).with_context(|| format!("remove {}", dir.display()))
}

/// The `display_name` of a folder's instructions, empty when there is none.
fn display_name(instructions: &str) -> &str {
    instructions
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("display_name:"))
        .map_or("", str::trim_start)
}

/// The instructions with another name: `display_name` (the var the body renders) and `card.name`,
/// which the folder keeps in step (the indented `name:`).
fn renamed(instructions: &str, old: &str, new: &str) -> String {
    let line = |line: &str| {
        let text = line.trim_start();
        let indent = &line[..line.len() - text.len()];
        if text.starts_with("display_name:") {
            return format!("{indent}display_name: {new}\n");
        }
        match text.strip_prefix("name:") {
            Some(name) if !indent.is_empty() && name.trim() == old => {
                format!("{indent}name: {new}\n")
            }
            _ => format!("{line}\n"),
        }
    };
    instructions.lines().map(line).collect()
}

struct Stack<'a> {
    tools: &'a Tools,
    coder: String,
}

impl Stack<'_> {
    fn card_name(&self) -> Result<String> {
        jqr(
            ".name // empty",
            &fetch_ok(&format!("{}/.well-known/agent-card.json", self.coder))?,
        )
    }

    /// The `greeting` scenario against the folder the coder runs on, up to three tries.
    fn greet(&self, sheet: &mut Sheet, folder: &Path) -> Result<bool> {
        let folder = std::path::absolute(folder)?;
        for attempt in 1.. {
            let out = Command::new(&self.tools.greeting[0])
                .args(&self.tools.greeting[1..])
                .env("AGENT_DIR", &folder)
                .current_dir(root())
                .output()
                .context("run the greeting scenario")?;
            let said = [out.stdout, out.stderr].concat();
            for line in String::from_utf8_lossy(&said).lines() {
                sheet.say(format!("     {line}"));
            }
            if out.status.success() {
                return Ok(true);
            }
            if attempt >= 3 {
                break;
            }
            sheet.say(format!("     try {attempt} failed; again in 5 s"));
            std::thread::sleep(self.tools.pause);
        }
        Ok(false)
    }
}

fn body(env: &Env, sheet: &mut Sheet, tools: &Tools) -> Result<()> {
    let docker = &tools.docker;
    if !docker.has_compose() {
        eprintln!(
            "SKIP  docker compose is not available here: this scenario restarts the coder on another folder."
        );
        return Err(Stop(77).into());
    }
    let service = docker.app(&["ps", "-q", "coder"])?;
    if service.stdout.trim_ascii().is_empty() {
        eprintln!(
            "SKIP  the coder is not a service of this compose project (start it: docker compose --profile app up -d --build --wait)."
        );
        return Err(Stop(77).into());
    }
    let original = env
        .get("CODER_AGENT_DIR")
        .map_or_else(|| root().join("dev/coder/agent"), PathBuf::from);
    let instructions = original.join("instructions.md");
    if !instructions.is_file() {
        sheet.bad(&format!(
            "{} does not exist (CODER_AGENT_DIR is the folder that holds instructions.md)",
            instructions.display()
        ));
        return Err(Stop(1).into());
    }
    let stack = Stack {
        tools,
        coder: format!("http://127.0.0.1:{}", env.or("CODER_PORT", "8090")),
    };
    let new_name = env.or("NEW_NAME", "Cody");

    // 0. The coder as it is.
    let text = std::fs::read_to_string(&instructions)
        .with_context(|| format!("read {}", instructions.display()))?;
    let old_name = display_name(&text);
    sheet.say(format!(
        "the coder runs on {} ({old_name}); a copy will be called {new_name}",
        original.display()
    ));
    if old_name == new_name {
        sheet.bad(&format!(
            "the folder is already called {new_name}: set NEW_NAME to another name"
        ));
        return Ok(());
    }
    let before = stack.card_name()?;
    sheet.check(
        !before.is_empty(),
        &format!("the coder's card says: {before}"),
        &format!(
            "cannot read the coder's card at {}/.well-known/agent-card.json",
            stack.coder
        ),
    );

    // 1. A copy with another name.
    let work = TempDir::new("agent-folder")?;
    let copy = work.path().join("agent");
    copy_folder(&original, &copy)?;
    let copied = renamed(&text, old_name, &new_name);
    std::fs::write(copy.join("instructions.md"), &copied)?;
    // The container runs as uid 10001: the copy must be readable by others.
    chmod_tree(work.path(), 0o444, true);
    if display_name(&copied) != new_name {
        sheet.bad(&format!("the copy has no 'display_name: {new_name}' line"));
        return Ok(());
    }
    sheet.ok(&format!("the copy {} is called {new_name}", copy.display()));

    // 2. Restart the coder on it, with no build. Declared after `work`, so dropped before it: the
    // coder is put back while the marker is there.
    let _restore = (tools.watch)(work.path())?;
    let marker = work.path().join(RESTART_NEEDED);
    std::fs::write(&marker, "")?;
    let moved = up(&docker.with("CODER_AGENT_DIR", &copy.display().to_string()))?;
    if !moved.status.success() {
        sheet.bad(&format!(
            "the coder did not come back with CODER_AGENT_DIR={}: {}",
            copy.display(),
            tail(&moved)
        ));
        return Ok(());
    }
    sheet.ok("the coder restarted on the copy (up -d --no-build: the same image)");

    // 3. The new name.
    let after = stack.card_name()?;
    sheet.check(
        after == new_name,
        &format!("the coder's card now says: {after}"),
        &format!(
            "the coder's card says '{}', want {new_name}",
            or_none(&after, "nothing")
        ),
    );
    let greeted = stack.greet(sheet, &copy)?;
    sheet.check(
        greeted,
        &format!("a new thread: \"hi\" gets \"I'm {new_name}\" (cargo xtask dev e2e greeting)"),
        "the greeting after the restart on the copy failed (output above)",
    );

    // 4. Put it back.
    let back = up(docker)?;
    if !back.status.success() {
        sheet.bad(&format!(
            "the coder did not come back on its own folder: {}",
            tail(&back)
        ));
        return Ok(());
    }
    std::fs::remove_file(&marker)?;
    sheet.ok("the coder restarted on its own folder again");
    let again = stack.card_name()?;
    sheet.check(
        again == before,
        &format!("the coder's card says: {again}"),
        &format!(
            "the coder's card says '{}', want {}",
            or_none(&again, "nothing"),
            or_none(&before, "the first name")
        ),
    );
    let greeted = stack.greet(sheet, &original)?;
    sheet.check(
        greeted,
        &format!("a new thread: \"hi\" gets \"I'm {old_name}\" again"),
        "the greeting after the restart on its own folder failed (output above)",
    );
    Ok(())
}

/// `cp -R <from>/. <to>/`.
fn copy_folder(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir(to)?;
    let copied = Command::new("cp")
        .arg("-R")
        .arg(from.join("."))
        .arg(to)
        .status()
        .context("run cp")?;
    if !copied.success() {
        bail!("cp of {} failed", from.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::answering;
    use super::*;

    /// A `docker` that has one service and writes each `up` with its folder to `$0/ups`.
    const DOCKER: &str = r#"case "$*" in
  *" ps "*) echo id ;;
  *" up "*) echo "${CODER_AGENT_DIR:-default}" >> "$0/ups" ;;
esac"#;

    /// A restore that runs in this process, where there is no xtask to start.
    struct Here(Docker, PathBuf);

    impl Drop for Here {
        fn drop(&mut self) {
            put_back(&self.0, &self.1);
        }
    }

    fn shell(script: &str, dir: &Path) -> Vec<String> {
        ["sh", "-c", script, &dir.display().to_string()]
            .map(String::from)
            .to_vec()
    }

    fn nothing(_: &Path) -> Result<Box<dyn Any>> {
        Ok(Box::new(()))
    }

    fn tools(docker: &str, greeting: &str, dir: &Path) -> Tools {
        Tools {
            docker: Docker::of(shell(docker, dir)),
            greeting: shell(greeting, dir),
            pause: Duration::ZERO,
            watch: nothing,
        }
    }

    fn port_of(base: &str) -> &str {
        base.rsplit(':').next().unwrap_or_default()
    }

    #[test]
    fn a_coder_that_keeps_its_name_fails_and_is_put_back() -> Result<()> {
        let dir = TempDir::new("folder-test")?;
        let base = answering(|_, _| (200, r#"{"name":"Adam"}"#.into()))?;
        let mut sheet = Sheet::new();
        let env = Env::of(&[("CODER_PORT", port_of(&base))]);
        let tools = tools(DOCKER, "echo greeted; false", dir.path());
        assert_eq!(run_with(&env, &mut sheet, &tools)?, 1);
        let has = |line: &str| sheet.lines.iter().filter(|l| *l == line).count();
        assert_eq!(has("FAIL the coder's card says 'Adam', want Cody"), 1);
        assert_eq!(has("     greeted"), 6, "{:?}", sheet.lines);
        assert_eq!(has("agent folder e2e FAILED"), 1);
        let ups = std::fs::read_to_string(dir.path().join("ups"))?;
        let ups: Vec<&str> = ups.lines().collect();
        assert_eq!(ups.len(), 2, "{ups:?}");
        assert!(ups[0].ends_with("/agent"), "{ups:?}");
        assert_eq!(ups[1], "default");
        Ok(())
    }

    #[test]
    fn a_coder_that_was_moved_is_put_back_and_no_other() -> Result<()> {
        let dir = TempDir::new("folder-test")?;
        let docker = || Docker::of(shell(DOCKER, dir.path()));
        drop(Here(docker(), dir.path().to_path_buf()));
        assert!(!dir.path().join("ups").exists());
        std::fs::write(dir.path().join(RESTART_NEEDED), "")?;
        drop(Here(docker(), dir.path().to_path_buf()));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("ups"))?,
            "default\n"
        );
        Ok(())
    }

    #[test]
    fn without_docker_compose_or_the_coder_it_is_a_skip() -> Result<()> {
        let dir = TempDir::new("folder-test")?;
        for docker in ["exit 1", "true"] {
            let mut sheet = Sheet::new();
            let tools = tools(docker, "true", dir.path());
            assert_eq!(run_with(&Env::of(&[]), &mut sheet, &tools)?, 77);
            assert!(sheet.lines.is_empty(), "{:?}", sheet.lines);
        }
        Ok(())
    }

    #[test]
    fn only_the_two_names_change() {
        let text = "name: Adam\ncard:\n  name: Adam\n  other: Adam\nvars:\n  display_name: Adam\n";
        assert_eq!(
            renamed(text, "Adam", "Cody"),
            "name: Adam\ncard:\n  name: Cody\n  other: Adam\nvars:\n  display_name: Cody\n"
        );
    }
}
