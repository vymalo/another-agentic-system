//! `cargo xtask dev stack-isolation`: two checkouts keep their own volumes.
//!
//! Volumes are namespaced by compose project: `docker compose down -v` in one project leaves another
//! project's volume and its data, and a project name shared by two checkouts makes one `down -v`
//! destroy both. The rule that a checkout gets its own name from its directory is `cargo xtask ci
//! compose-project`; this proves what the name buys.
//!
//! It starts only `postgres`, in throwaway copies of compose.yaml (each a "checkout", with the init
//! scripts it mounts), writes a table in each, and removes every project, volume and directory it
//! makes, on failure too. Ports are picked free, so it runs beside a stack on the defaults and beside
//! `cargo xtask check ports`. Needs Docker with Compose v2. It prints one ok or FAIL line per check
//! and exits 1 if any failed.

use std::ffi::OsStr;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::check::ports::bound;
use crate::util::{Exit, TempDir, root};

/// What the scenario asks of Docker.
trait Docker {
    /// `up -d --wait postgres` of the checkout `dir` under `project`; whether it started.
    fn up(&self, dir: &Path, project: &str, port: u16) -> bool;
    /// `down -v --remove-orphans` of the checkout `dir` under `project`.
    fn down(&self, dir: &Path, project: &str) -> Result<()>;
    /// The answer of `sql`, without spaces; empty when the query fails.
    fn psql(&self, project: &str, sql: &str) -> String;
    /// How many volumes are named `<project>_postgres-data`.
    fn volumes(&self, project: &str) -> usize;
}

struct Compose;

impl Docker for Compose {
    fn up(&self, dir: &Path, project: &str, port: u16) -> bool {
        Command::new("docker")
            .args(["compose", "-p", project, "up", "-d", "--wait", "postgres"])
            .env("POSTGRES_PORT", port.to_string())
            .current_dir(dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    fn down(&self, dir: &Path, project: &str) -> Result<()> {
        let status = down_command(project)
            .current_dir(dir)
            .status()
            .context("run docker compose down")?;
        if !status.success() {
            bail!("docker compose -p {project} down failed ({status})");
        }
        Ok(())
    }

    fn psql(&self, project: &str, sql: &str) -> String {
        let out = Command::new("docker")
            .args(["compose", "-p", project, "exec", "-T", "postgres"])
            .args(["psql", "-U", "postgres", "-d", "orch", "-tAc", sql])
            .current_dir(root())
            .stderr(Stdio::null())
            .output();
        out.map_or_else(
            |_| String::new(),
            |o| {
                String::from_utf8_lossy(&o.stdout)
                    .split_whitespace()
                    .collect()
            },
        )
    }

    fn volumes(&self, project: &str) -> usize {
        let filter = format!("name=^{project}_postgres-data$");
        let out = Command::new("docker")
            .args(["volume", "ls", "-q", "--filter", &filter])
            .stderr(Stdio::inherit())
            .output();
        out.map_or(0, |o| String::from_utf8_lossy(&o.stdout).lines().count())
    }
}

fn down_command(project: &str) -> Command {
    let mut down = Command::new("docker");
    down.args(["compose", "-p", project, "down", "-v", "--remove-orphans"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    down
}

/// The first free host port at or above `base`, by the probe of `cargo xtask check ports`.
fn next_port(base: u16) -> Result<u16> {
    for port in base..u16::MAX {
        if !bound(&port.to_string())? {
            return Ok(port);
        }
    }
    bail!("no free port at or above {base}")
}

/// A directory holding compose.yaml and the files it mounts, as a clone would.
fn checkout(work: &Path, name: &str) -> Result<PathBuf> {
    let dir = work.join(name);
    std::fs::create_dir_all(dir.join("dev")).with_context(|| format!("make {}", dir.display()))?;
    std::fs::copy(root().join("compose.yaml"), dir.join("compose.yaml"))
        .context("copy compose.yaml")?;
    let status = Command::new("cp")
        .arg("-R")
        .arg(root().join("dev/postgres-init"))
        .arg(dir.join("dev"))
        .status()
        .context("run cp")?;
    if !status.success() {
        bail!("cp -R dev/postgres-init failed ({status})");
    }
    Ok(dir)
}

#[derive(Default)]
struct Sheet {
    failed: usize,
}

impl Sheet {
    fn ok(&self, name: &str) {
        println!("ok   {name}");
    }

    fn bad(&mut self, line: &str) {
        println!("FAIL {line}");
        self.failed += 1;
    }

    fn expect(&mut self, name: &str, got: &str, want: &str) {
        if got == want {
            self.ok(name);
        } else {
            self.bad(&format!("{name}: expected '{want}', got '{got}'"));
        }
    }
}

struct Projects {
    a: String,
    b: String,
    c: String,
}

impl Projects {
    fn of(pid: u32) -> Self {
        Self {
            a: format!("anr136-a-{pid}"),
            b: format!("anr136-b-{pid}"),
            c: format!("anr136-c-{pid}"),
        }
    }
}

/// Every check, and whether all passed.
fn scenario(docker: &dyn Docker, work: &Path, pid: u32) -> Result<bool> {
    let Projects { a, b, c } = Projects::of(pid);
    let mut sheet = Sheet::default();
    let has_table = |project: &str| {
        docker.psql(
            project,
            "select count(*) from information_schema.tables where table_name = 'iso'",
        )
    };

    println!("== two checkouts, two projects, one down -v");
    let da = checkout(work, &a)?;
    let db = checkout(work, &b)?;
    let base = 15432 + u16::try_from(pid % 200)?;
    let pa = next_port(base)?;
    let pb = next_port(pa + 1)?;
    if !docker.up(&da, &a, pa) || !docker.up(&db, &b, pb) {
        sheet.bad(&format!("postgres did not start (ports {pa} and {pb})"));
    } else {
        docker.psql(&a, "create table iso(x int); insert into iso values (1)");
        docker.psql(&b, "create table iso(x int); insert into iso values (2)");
        let rows = |p: &str| docker.psql(p, "select count(*) from iso");
        sheet.expect(
            "each project has its own row",
            &format!("{}{}", rows(&a), rows(&b)),
            "11",
        );
        sheet.expect(
            "each project has a volume of its own",
            &format!("{}{}", docker.volumes(&a), docker.volumes(&b)),
            "11",
        );

        docker.down(&da, &a)?;
        sheet.expect(
            "the torn-down project's volume is gone",
            &docker.volumes(&a).to_string(),
            "0",
        );
        sheet.expect(
            "the other project's volume remains",
            &docker.volumes(&b).to_string(),
            "1",
        );
        sheet.expect("and its data is still there", &rows(&b), "1");
    }

    println!("== two checkouts sharing one project name");
    let dc = checkout(work, &c)?;
    let dd = checkout(work, &format!("{c}-b"))?;
    let pc = next_port(pb + 1)?;
    if !docker.up(&dc, &c, pc) || !docker.up(&dd, &c, pc) {
        sheet.bad(&format!(
            "postgres did not start under the shared name (port {pc})"
        ));
    } else {
        docker.psql(&c, "create table iso(x int); insert into iso values (3)");
        sheet.expect("the first checkout has its table", &has_table(&c), "1");
        // the second checkout's `down -v` names the same project: it removes the first one's volume too
        docker.down(&dd, &c)?;
        docker.up(&dc, &c, pc);
        sheet.expect(
            "the second checkout's down -v took the first one's data with it",
            &has_table(&c),
            "0",
        );
    }
    Ok(sheet.failed == 0)
}

/// The verdict: the last line, and exit 1 when a check failed.
fn verdict(passed: bool) -> Result<()> {
    if passed {
        println!("stack isolation e2e passed");
        Ok(())
    } else {
        println!("stack isolation e2e FAILED");
        Err(Exit(1).into())
    }
}

/// A process of xtask's own that cleans up when this one ends, however it ends: it runs `dev <args>`,
/// which waits for its standard input to close, and it has a process group of its own, so that the
/// Ctrl-C or the kill that ends this one does not reach it.
pub(crate) struct Cleaner(Child);

impl Cleaner {
    pub(crate) fn start(args: &[&OsStr]) -> Result<Self> {
        Self::start_in("dev", args)
    }

    /// The same for a job of another group: it runs `<group> <args>`.
    pub(crate) fn start_in(group: &str, args: &[&OsStr]) -> Result<Self> {
        let child = Command::new(std::env::current_exe().context("find xtask")?)
            .arg(group)
            .args(args)
            .current_dir(root())
            .stdin(Stdio::piped())
            .process_group(0)
            .spawn()
            .context("start the cleanup process")?;
        Ok(Self(child))
    }
}

impl Drop for Cleaner {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        if let Err(e) = self.0.wait() {
            eprintln!("the cleanup process was not waited for: {e}");
        }
    }
}

/// The body of the [`Cleaner`].
pub fn cleanup(work: &Path, pid: u32) -> Result<()> {
    // Closed by the parent, or by its death.
    std::io::stdin().read_to_end(&mut Vec::new())?;
    let Projects { a, b, c } = Projects::of(pid);
    for project in [a, b, c] {
        // Best effort: a project that was never started has nothing to remove.
        let _ = down_command(&project).current_dir(root()).status();
    }
    std::fs::remove_dir_all(work).with_context(|| format!("remove {}", work.display()))
}

pub fn run() -> Result<()> {
    let work = TempDir::new("stack-isolation")?;
    let pid = std::process::id();
    let cleaner = Cleaner::start(&[
        OsStr::new("stack-isolation-cleanup"),
        work.path().as_os_str(),
        OsStr::new(&pid.to_string()),
    ])?;
    let passed = scenario(&Compose, work.path(), pid);
    drop(cleaner);
    verdict(passed?)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// A Docker whose volumes go with `down`, and, when `leaks`, stay.
    #[derive(Default)]
    struct Fake {
        leaks: bool,
        starts_not: bool,
        downs: Cell<u8>,
    }

    impl Docker for Fake {
        fn up(&self, _: &Path, _: &str, _: u16) -> bool {
            !self.starts_not
        }
        fn down(&self, _: &Path, _: &str) -> Result<()> {
            self.downs.set(self.downs.get() + 1);
            Ok(())
        }
        fn psql(&self, project: &str, sql: &str) -> String {
            let gone = project.contains("-c-") && self.downs.get() == 2;
            if sql.contains("information_schema") && gone && !self.leaks {
                "0".into()
            } else {
                "1".into()
            }
        }
        fn volumes(&self, project: &str) -> usize {
            usize::from(self.leaks || !(project.contains("-a-") && self.downs.get() > 0))
        }
    }

    fn outcome(fake: &Fake) -> Result<()> {
        let work = TempDir::new("stack-isolation-test")?;
        verdict(scenario(fake, work.path(), 7)?)
    }

    fn exit_code(result: Result<()>) -> Option<i32> {
        result
            .err()
            .and_then(|e| e.downcast_ref::<Exit>().map(|x| x.0))
    }

    #[test]
    fn volumes_that_behave_pass() {
        assert!(outcome(&Fake::default()).is_ok());
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() {
        let leaking = Fake {
            leaks: true,
            ..Fake::default()
        };
        assert_eq!(exit_code(outcome(&leaking)), Some(1));
    }

    #[test]
    fn a_postgres_that_does_not_start_exits_non_zero() {
        let stuck = Fake {
            starts_not: true,
            ..Fake::default()
        };
        assert_eq!(exit_code(outcome(&stuck)), Some(1));
    }
}
