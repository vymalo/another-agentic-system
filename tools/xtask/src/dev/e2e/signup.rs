//! The proof before a first run (issue #295, `signup.mode: verify`, docs/api/signup/verify.md): the
//! orchestrator asks the operator's hook about a person once, and only for an agent that needs it.
//!
//! Start the `app` profile first. The stack's own file has no `signup` section, so the scenario
//! restarts the orchestrator, and only it, on a copy of dev/orchestrator.yaml that has one, and on a
//! copy of dev/agents.yaml where `mock-researcher` declares the sandbox `none` (a compose override:
//! no build, and the state is in Postgres). However the scenario ends, a process of its own puts the
//! orchestrator back. The hook is a route of `mock-push`, the one https service of the stack
//! (dev/mock-push/first-run-hook.mjs): it checks the signature, the timestamp, the nonce and the
//! body of every question, and answers what the scenario set. It exits 77, a skip, where there is no
//! `docker compose` or no orchestrator in this project.
//!
//! The people are users of dev/mock-oidc/users.json: `newcomer@example.com` has the role `eraser`,
//! because an allow is kept until the account is erased, and the scenario starts from a person nobody
//! allowed; `admin@example.com` holds `admin`. The agents are `mock-researcher` and `mock-coder`.
//!
//! What it checks:
//! * an agent that declares the sandbox `none` answers the newcomer, and the hook is not asked;
//! * an agent that declares nothing needs the proof. A `deny` is 403 `verification_required`, a hook
//!   that fails is 503 `signup_hook_unavailable`, and neither makes a thread;
//! * a deny is not kept: the next attempt asks again, and an `allow` lets the run start;
//! * an allow is kept: the hook, which would deny now, is not asked again;
//! * once the account is erased the person is asked about again;
//! * the hook found every question signed, fresh and about the person only;
//! * a person who holds `admin` is never asked about;
//! * back on the stack's own file, nobody is asked.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `MOCK_PUSH_URL`, `MOCK_PUSH_PORT`
//! (8107), `MOCK_PUSH_CA` (the dev CA's file; unset, it is read from the `mock-push` container),
//! `TIMEOUT` (120, the seconds to wait for a thread), `OIDC_URL`, `RPC_TIMEOUT`. If the orchestrator
//! is left on the copy all the same: `docker compose --profile app up -d --no-build --no-deps
//! orchestrator`. Needs curl and jq.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};

use super::docker::Docker;
use super::notify::the_ca;
use super::rpc::{Arg, Reply, Rpc, auth_header, error_code};
use super::scene::{anonymous, curl, edge, give_up, stop, verdict};
use super::sub::{Compose, OVERRIDE, RESTART_NEEDED};
use super::tidy::{Watch, watched};
use super::{Env, Sheet, jqr, require_tools, run_message, uuid, wait_state};
use crate::util::{TempDir, root};

const NEWCOMER: &str = "newcomer@example.com";
const ADMIN: &str = "admin@example.com";
/// The agent that says it runs no commands, in the copy of the agents file.
const TALKS: &str = "mock-researcher";
/// An agent that says nothing about its sandbox.
const WORKS: &str = "mock-coder";
/// The section the copy of the configuration has and the stack's own file has not.
const SECTION: &str = "
signup:
  mode: verify
  hook:
    url: https://mock-push:8443/hooks/first-run
    secret: { env: SIGNUP_HOOK_SECRET }
";

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let docker = vec!["docker".into()];
    run_with(env, sheet, docker, watched, Duration::from_secs(1))
}

fn run_with(
    env: &Env,
    sheet: &mut Sheet,
    docker: Vec<String>,
    watch: Watch,
    second: Duration,
) -> Result<i32> {
    let body = body(env, sheet, docker, watch, second);
    verdict(sheet, body, "signup e2e")
}

/// Puts the orchestrator back on the stack's own files, once the scenario has ended.
pub(super) fn tidy(dir: &Path) -> Result<()> {
    Compose {
        program: vec!["docker".into()],
        root: root(),
        dir: dir.to_path_buf(),
    }
    .restore();
    std::fs::remove_dir_all(dir).with_context(|| format!("remove {}", dir.display()))
}

/// The hook of the stack, read and told what to answer over its admin routes.
struct Hook {
    url: String,
    /// The file of its CA; empty for a hook over plain http.
    ca: String,
}

impl Hook {
    fn call(&self, method: &str, path: &str, more: &[&str]) -> Result<(bool, String)> {
        let url = format!("{}/__admin/first-run{path}", self.url);
        let mut all = vec!["-fsS", "--max-time", "20", "--noproxy", "*", "-X", method];
        if !self.ca.is_empty() {
            all.extend(["--cacert", &self.ca]);
        }
        all.extend(more);
        all.push(&url);
        let (ok, body, _) = curl(&all)?;
        Ok((ok, body))
    }

    /// Sets what the hook answers about the newcomer.
    fn will(&self, sheet: &mut Sheet, answer: &str) -> Result<()> {
        let body = format!(r#"{{"answer":"{answer}"}}"#);
        let path = format!("/answers/{NEWCOMER}");
        if self.call("PUT", &path, &["--data", &body])?.0 {
            return Ok(());
        }
        give_up(sheet, &format!("the hook cannot be told to say {answer}"))
    }

    /// What `program` makes of the questions about `person`.
    fn asked(&self, person: &str, program: &str) -> Result<String> {
        let (ok, questions) = self.call("GET", &format!("?person={person}"), &[])?;
        if ok {
            jqr(program, &questions)
        } else {
            Ok("the hook does not answer".into())
        }
    }
}

struct Scene<'a> {
    sheet: &'a mut Sheet,
    compose: Compose,
    hook: Hook,
    base: String,
    newcomer: Rpc,
    admin: Rpc,
    /// Seconds to wait for a thread.
    timeout: u64,
    second: Duration,
}

fn body(
    env: &Env,
    sheet: &mut Sheet,
    docker: Vec<String>,
    watch: Watch,
    second: Duration,
) -> Result<()> {
    require_tools(&["curl", "jq"])?;
    let mut compose = Compose {
        program: docker.clone(),
        root: root(),
        dir: PathBuf::new(),
    };
    if !compose.available() {
        return stop(
            77,
            "SKIP  docker compose is not available here: this scenario restarts the orchestrator.",
        );
    }
    if compose
        .run(false, &["ps", "-q", "orchestrator"])?
        .stdout
        .is_empty()
    {
        return stop(
            77,
            "SKIP  the orchestrator is not a service of this compose project (start it: docker compose --profile app up -d --build --wait).",
        );
    }
    let base = edge(env);
    let signed_in = |email: &str| Rpc::new(env, &base, auth_header(env, email)?);
    let (newcomer, admin) = (signed_in(NEWCOMER)?, signed_in(ADMIN)?);

    let dir = TempDir::new("signup")?;
    let default = format!("https://127.0.0.1:{}", env.or("MOCK_PUSH_PORT", "8107"));
    let hook = Hook {
        url: env.url("MOCK_PUSH_URL", &default),
        ca: the_ca(env, &Docker::of(docker), &dir)?,
    };
    if !hook.call("DELETE", "", &[])?.0 {
        return stop(
            2,
            &format!(
                "no sign-up hook at {}: is mock-push of this revision up (docker compose --profile app up -d --build --wait mock-push)?",
                hook.url
            ),
        );
    }
    write_the_override(dir.path())?;
    compose.dir = dir.path().to_path_buf();
    // Declared after `dir`, so dropped before it: the stack is restored while the files are there.
    let _tidied = watch(&["signup", &dir.path().display().to_string()])?;
    let mut scene = Scene {
        sheet,
        compose,
        hook,
        base,
        newcomer,
        admin,
        timeout: env.seconds("TIMEOUT", 120)?,
        second,
    };
    // An allow of an earlier run is kept until the account is erased: 404 when there is none.
    scene.erase()?;
    scene.restart(true)?;
    scene.an_agent_that_only_talks()?;
    scene.no_proof()?;
    scene.the_proof()?;
    scene.the_account_erased()?;
    scene.the_questions()?;
    scene.an_admin()?;
    scene.restart(false)?;
    scene.nobody_is_asked()
}

/// The two copies, and the compose override that mounts them where the stack's own files are. The
/// orchestrator's container does not run as this user.
fn write_the_override(dir: &Path) -> Result<()> {
    let read = |name: &str| {
        let path = root().join("dev").join(name);
        std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))
    };
    let Some((config, agents)) = copies(&read("orchestrator.yaml")?, &read("agents.yaml")?) else {
        return stop(
            2,
            &format!(
                "dev/orchestrator.yaml has a 'signup:' section already, or dev/agents.yaml has no '- id: {TALKS}': the copies cannot be made"
            ),
        );
    };
    let mut volumes = String::new();
    for (name, text, mounted) in [
        ("orchestrator.verify.yaml", config, "config.yaml"),
        ("agents.verify.yaml", agents, "agents.yaml"),
    ] {
        let file = dir.join(name);
        std::fs::write(&file, text)?;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644))?;
        volumes.push_str(&format!(
            "      - \"{}:/etc/orchestrator/{mounted}:ro\"\n",
            file.display()
        ));
    }
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755))?;
    let text = format!(
        "# Generated by `dev e2e signup`: the orchestrator with `signup.mode: verify`.\nservices:\n  orchestrator:\n    volumes:\n{volumes}"
    );
    std::fs::write(dir.join(OVERRIDE), text)?;
    Ok(())
}

/// The configuration with the section, and the agents file where one agent only talks.
fn copies(config: &str, agents: &str) -> Option<(String, String)> {
    let entry = format!("- id: {TALKS}\n");
    if config.lines().any(|line| line.starts_with("signup:")) || agents.matches(&entry).count() != 1
    {
        return None;
    }
    let declared = format!("{entry}  sandbox: {{ environment: none }}\n");
    Some((
        format!("{}\n{SECTION}", config.trim_end()),
        agents.replace(&entry, &declared),
    ))
}

impl Scene<'_> {
    /// The orchestrator restarted on the copies, or on the stack's own files, once it is ready.
    fn restart(&mut self, verify: bool) -> Result<()> {
        let what = if verify {
            "with signup.mode: verify"
        } else {
            "on the stack's own files"
        };
        let marker = self.compose.dir.join(RESTART_NEEDED);
        if verify {
            std::fs::write(&marker, "")?;
        }
        let up = self.compose.run(
            verify,
            &[
                "up",
                "-d",
                "--no-build",
                "--no-deps",
                "--wait",
                "--wait-timeout",
                "180",
                "orchestrator",
            ],
        )?;
        if !up.status.success() {
            let said = String::from_utf8_lossy(&up.stderr).into_owned();
            let last = said.lines().last().unwrap_or_default();
            let what = format!("the orchestrator could not be restarted {what}: {last}");
            return give_up(self.sheet, &what);
        }
        if !verify {
            std::fs::remove_file(&marker)?;
        }
        for _ in 0..120 {
            let ready = anonymous(&self.base, "GET", "/readyz", &["--max-time", "10"])?;
            if ready.status == "200" {
                self.sheet.say(format!("== the orchestrator {what}"));
                return Ok(());
            }
            std::thread::sleep(self.second);
        }
        let what = format!("the orchestrator {what} is not ready within 120 s");
        give_up(self.sheet, &what)
    }

    /// Erases the newcomer's account: the status.
    fn erase(&self) -> Result<String> {
        let args = [
            Arg::Text("account", NEWCOMER),
            Arg::Text("confirm", NEWCOMER),
        ];
        Ok(self.newcomer.call("deleteAccount", &args)?.status)
    }

    fn say(&self, who: &Rpc, agent: &str) -> Result<(String, Reply)> {
        let thread = uuid()?;
        let reply = run_message(who, agent, &thread, "hi", "{}", self.timeout)?.1;
        Ok((thread, reply))
    }

    /// A first message to `agent` is taken, and its job ends.
    fn works(&mut self, who: fn(&Self) -> &Rpc, agent: &str, name: &str) -> Result<()> {
        let (thread, reply) = self.say(who(self), agent)?;
        self.sheet.check(
            reply.ok(),
            name,
            &format!("{name}: {} {}", reply.status, reply.error),
        );
        if reply.ok() {
            let state = wait_state(who(self), &thread, self.second, self.timeout)?;
            self.sheet.expect("... and its job ends", &state, "done");
        }
        Ok(())
    }

    /// A first message to the agent that needs a proof is refused, and no thread is made.
    fn refused(&mut self, name: &str, status: &str, code: &str) -> Result<()> {
        let (thread, reply) = self.say(&self.newcomer, WORKS)?;
        let got = format!("{} {}", reply.status, error_code(&reply.body)?);
        self.sheet.expect(name, &got, &format!("{status} {code}"));
        let made = self
            .newcomer
            .call("getThread", &[Arg::Text("threadId", &thread)])?;
        self.sheet
            .expect("... and no thread was made", &made.status, "404");
        Ok(())
    }

    /// What the hook was asked about the newcomer so far, as the answers it gave.
    fn answered(&mut self, name: &str, answers: &str) -> Result<()> {
        let got = self.hook.asked(NEWCOMER, r#"[.[].answer] | join(" ")"#)?;
        self.sheet.expect(name, &got, answers);
        Ok(())
    }

    fn an_agent_that_only_talks(&mut self) -> Result<()> {
        self.works(newcomer, TALKS, "an agent that runs no commands answers")?;
        self.answered("... and the hook was not asked", "")
    }

    fn no_proof(&mut self) -> Result<()> {
        self.hook.will(self.sheet, "deny")?;
        self.refused("a deny is 403", "403", "verification_required")?;
        self.hook.will(self.sheet, "broken")?;
        self.refused("a hook that fails is 503", "503", "signup_hook_unavailable")?;
        self.answered("... each attempt asked", "deny broken")
    }

    fn the_proof(&mut self) -> Result<()> {
        self.hook.will(self.sheet, "allow")?;
        self.works(newcomer, WORKS, "an allow lets the run start")?;
        self.answered("... after one more question", "deny broken allow")?;
        self.hook.will(self.sheet, "deny")?;
        self.works(newcomer, WORKS, "the next run starts too")?;
        self.answered(
            "... and asks nothing: an allow is kept",
            "deny broken allow",
        )
    }

    fn the_account_erased(&mut self) -> Result<()> {
        let erased = self.erase()?;
        self.sheet.expect("the account is erased", &erased, "200");
        self.refused(
            "the person needs the proof again",
            "403",
            "verification_required",
        )?;
        self.answered("... which was asked for", "deny broken allow deny")
    }

    fn the_questions(&mut self) -> Result<()> {
        let bad = self
            .hook
            .asked(NEWCOMER, r#"[.[].reasons[]] | unique | join("; ")"#)?;
        self.sheet.expect(
            "the hook found every question signed, fresh and in the shape of the contract",
            &bad,
            "",
        );
        let told = self
            .hook
            .asked(NEWCOMER, "[.[].body | [.person, .email]] | unique | tojson")?;
        self.sheet.expect(
            "... and about the person",
            &told,
            &format!(r#"[["{NEWCOMER}","{NEWCOMER}"]]"#),
        );
        Ok(())
    }

    fn an_admin(&mut self) -> Result<()> {
        self.works(admin, WORKS, "an admin needs no proof")?;
        let asked = self.hook.asked(ADMIN, "length")?;
        self.sheet
            .expect("... and the hook was not asked", &asked, "0");
        Ok(())
    }

    fn nobody_is_asked(&mut self) -> Result<()> {
        self.works(newcomer, WORKS, "the person the hook denied works")?;
        self.answered("... and was not asked about", "deny broken allow deny")
    }
}

fn newcomer<'a>(scene: &'a Scene) -> &'a Rpc {
    &scene.newcomer
}

fn admin<'a>(scene: &'a Scene) -> &'a Rpc {
    &scene.admin
}

#[cfg(test)]
mod tests {
    use super::super::testing::answering;
    use super::*;

    /// A stack that takes every message, and a hook that is never asked.
    fn stack() -> Result<String> {
        answering(|_, path| {
            let body = if path.contains("/__admin/") || path.ends_with("runAgent") {
                "[]"
            } else {
                r#"{"state":"done"}"#
            };
            (200, body.into())
        })
    }

    fn scenario(base: &str, hook: &str, docker: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("MOCK_PUSH_URL", hook),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "2"),
        ]);
        let docker = ["sh", "-c", docker, "docker"].map(String::from).to_vec();
        let quick = Duration::from_millis(1);
        run_with(&env, sheet, docker, |_| Ok(Box::new(())), quick)
    }

    #[test]
    fn a_gate_that_lets_everybody_through_exits_non_zero() -> Result<()> {
        let mut sheet = Sheet::new();
        let base = stack()?;
        assert_eq!(scenario(&base, &base, "echo id", &mut sheet)?, 1);
        let said = |line: &str| sheet.lines.iter().any(|l| l.contains(line));
        assert!(said("FAIL a deny is 403"), "{:?}", sheet.lines);
        assert!(said("FAIL a hook that fails is 503"));
        assert!(said("FAIL ... and no thread was made: expected '404'"));
        assert!(said("FAIL ... after one more question"));
        assert!(said("signup e2e FAILED"));
        Ok(())
    }

    #[test]
    fn a_stack_without_docker_is_skipped() -> Result<()> {
        let base = stack()?;
        for docker in ["exit 1", "true"] {
            assert_eq!(scenario(&base, &base, docker, &mut Sheet::new())?, 77);
        }
        Ok(())
    }

    #[test]
    fn a_stack_without_the_hook_stops_the_scenario() -> Result<()> {
        let nobody = "http://127.0.0.1:1";
        assert_eq!(
            scenario(&stack()?, nobody, "echo id", &mut Sheet::new())?,
            2
        );
        Ok(())
    }

    #[test]
    fn the_stacks_own_files_can_be_copied() -> Result<()> {
        let read = |name: &str| std::fs::read_to_string(root().join("dev").join(name));
        let (config, agents) = (read("orchestrator.yaml")?, read("agents.yaml")?);
        let (verify, declared) = copies(&config, &agents).context("no copies")?;
        assert!(verify.ends_with(SECTION));
        assert_eq!(declared.lines().count(), agents.lines().count() + 1);
        assert!(copies(&verify, &agents).is_none());
        assert!(copies(&config, "- id: chat\n").is_none());
        Ok(())
    }
}
