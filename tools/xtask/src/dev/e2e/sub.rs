//! The owner-key move on the API (ANR-1525, ANR-1517, ANR-Q181 "Migrate to sub"): a person's data is
//! created under the e-mail claim, the map is loaded, `orchestrator owners migrate` moves every owner
//! to the identity provider's `sub`, the orchestrator is restarted with `auth.jwt.userClaim: sub`,
//! and the same person finds their threads, prompt library, MCP servers and usage ledger, while
//! another person sees none of it.
//!
//! The mock issuer (`dev/mock-oidc`) gives every user a stable `sub` (`mock-` and the first 16 hex of
//! the SHA-256 of the e-mail, `server.mjs`'s `subjectOf`), and its token carries both the `sub` and
//! the `email`, so the same token authenticates the person before and after the claim changes.
//!
//! It needs `docker compose` on the machine that runs the stack (it stops the orchestrator, runs the
//! move, restarts it on a copy of the stack's own configuration, and puts it back), and python3 for
//! the `sub`: it exits 77, a skip, when there is no compose. A process of its own puts the
//! orchestrator back however this one ends. It passes once per database: when an owner is already a
//! mock `sub`, an earlier run moved the owners, and it exits 77
//! (`docker compose --profile app down -v` starts again).
//!
//! What it checks: the people's data is made and read back under the e-mail claim; the map holds
//! every owner; `owners report` says the map is complete and `owners migrate` moves the rows; after
//! the restart each person finds their own thread, prompt, server and usage, and not another's; the
//! title and messages of the thread are unchanged.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `TIMEOUT` (120, the seconds to wait
//! for a thread to stop), `RPC_TIMEOUT` (60).

use std::any::Any;
use std::ffi::OsStr;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::super::stack_isolation::Cleaner;
use super::rpc::{Arg, Reply, Rpc, auth_header};
use super::{Env, Sheet, Stop, finished, head, jq, jq_or, jqr, run_message, uuid, wait_stopped};
use crate::util::{TempDir, root, which};

const SECOND: Duration = Duration::from_secs(1);
/// The compose override in the work directory.
pub(super) const OVERRIDE: &str = "compose.override.yaml";
/// Written into the work directory before the orchestrator is restarted on the copy.
pub(super) const RESTART_NEEDED: &str = "restart-needed";

/// `docker compose` on the stack, and the work directory of this run.
#[derive(Clone)]
pub(super) struct Compose {
    /// The command that is `docker`.
    pub(super) program: Vec<String>,
    pub(super) root: PathBuf,
    pub(super) dir: PathBuf,
}

impl Compose {
    fn command(&self) -> Command {
        let mut command = Command::new(&self.program[0]);
        command.args(&self.program[1..]).arg("compose");
        command
    }

    /// `docker compose -f compose.yaml [-f the override] --profile app <args>`.
    pub(super) fn run(&self, with_override: bool, args: &[&str]) -> Result<Output> {
        let mut command = self.command();
        command.arg("-f").arg(self.root.join("compose.yaml"));
        if with_override {
            command.arg("-f").arg(self.dir.join(OVERRIDE));
        }
        command
            .args(["--profile", "app"])
            .args(args)
            .stdin(Stdio::null())
            .output()
            .context("run docker compose")
    }

    /// Whether there is a `docker compose` at all.
    pub(super) fn available(&self) -> bool {
        which(&self.program[0]).is_some()
            && self
                .command()
                .arg("version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
    }

    /// Puts the orchestrator back on its own configuration, if it was moved off it.
    pub(super) fn restore(&self) {
        if !self.dir.join(RESTART_NEEDED).exists() {
            return;
        }
        let up = self.run(
            false,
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
        );
        if !up.is_ok_and(|o| o.status.success()) {
            eprintln!(
                "could not put the orchestrator back on its own configuration: run: docker compose --profile app up -d --no-build --no-deps orchestrator"
            );
        }
    }
}

/// The body of the process that restores the stack: it waits for the scenario to end.
pub(in super::super) fn restore(dir: &Path) -> Result<()> {
    // Closed by the parent, or by its death.
    std::io::stdin().read_to_end(&mut Vec::new())?;
    Compose {
        program: vec!["docker".into()],
        root: root(),
        dir: dir.to_path_buf(),
    }
    .restore();
    std::fs::remove_dir_all(dir).with_context(|| format!("remove {}", dir.display()))
}

/// Starts that process; what is returned restores the stack when it is dropped.
fn watched(compose: &Compose) -> Result<Box<dyn Any>> {
    Ok(Box::new(Cleaner::start(&[
        OsStr::new("e2e-sub-restore"),
        compose.dir.as_os_str(),
    ])?))
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, &root(), sheet, vec!["docker".into()], watched)
}

fn run_with(
    env: &Env,
    root: &Path,
    sheet: &mut Sheet,
    docker: Vec<String>,
    watch: fn(&Compose) -> Result<Box<dyn Any>>,
) -> Result<i32> {
    let body = body(env, root, sheet, docker, watch);
    finished(sheet, body, "sub e2e")
}

/// A file the orchestrator's container mounts: it does not run as this user.
fn mounted(path: &Path, text: &str) -> Result<()> {
    std::fs::write(path, text).with_context(|| format!("write {}", path.display()))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644))?;
    Ok(())
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_end_matches('\n')
        .to_string()
}

/// The mock issuer's stable `sub` for an address (`dev/mock-oidc/server.mjs`, `subjectOf`).
fn subject_of(email: &str) -> Result<String> {
    let out = Command::new("python3")
        .args(["-I", "-c", r#"import hashlib,sys;print("mock-"+hashlib.sha256(sys.argv[1].encode()).hexdigest()[:16])"#, email])
        .stderr(Stdio::null())
        .output();
    match out {
        Ok(out) if out.status.success() => Ok(text_of(&out.stdout)),
        _ => {
            eprintln!("subject_of: python3 is required");
            Err(Stop(2).into())
        }
    }
}

/// One person of this scenario, as the web.
struct Person {
    rpc: Rpc,
    timeout: u64,
}

impl Person {
    fn of(env: &Env, base: &str, email: &str) -> Result<Self> {
        Ok(Self {
            rpc: Rpc::new(env, base, auth_header(env, email)?)?,
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }

    /// One message to the chat, and the two checks of its run; the thread.
    fn says_hi(&self, sheet: &mut Sheet, who: &str) -> Result<String> {
        let thread = uuid()?;
        let (status, _) = run_message(&self.rpc, "chat", &thread, "hi", "{}", self.timeout)?;
        sheet.expect(&format!("{who}: runAgent chat answers 200"), &status, "200");
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        let state = wait_stopped(&self.rpc, &thread, SECOND, deadline)?;
        sheet.expect(&format!("{who}: the thread ends done"), &state, "done");
        Ok(thread)
    }

    fn title(&self, thread: &str) -> Result<String> {
        let reply = self
            .rpc
            .call("getThread", &[Arg::Text("threadId", thread)])?;
        jqr(".title // empty", &reply.body)
    }

    /// What the agent said in the thread, from its export; empty when it is not read.
    fn messages(&self, thread: &str) -> Result<String> {
        jqr(
            r#"[.events[] | select(.kind == "agent_message") | .data.text] | join("\n")"#,
            &self.rpc.export(thread)?.body,
        )
    }

    /// A call that is checked to answer 200.
    fn answers(
        &self,
        sheet: &mut Sheet,
        name: &str,
        procedure: &str,
        args: &[Arg],
    ) -> Result<Reply> {
        let reply = self.rpc.call(procedure, args)?;
        sheet.expect(name, &reply.status, "200");
        Ok(reply)
    }
}

fn field(reply: &Reply, program: &str) -> Result<String> {
    jq_or(program, &reply.body, "unreadable")
}

struct People {
    dev: Person,
    other: Person,
    prompts: Person,
    tool: Person,
}

/// What the people had under the e-mail claim.
struct Before {
    dev_thread: String,
    other_thread: String,
    title: String,
    messages: String,
    prompt_id: String,
    server_id: String,
    tasks: String,
}

fn body(
    env: &Env,
    root: &Path,
    sheet: &mut Sheet,
    docker: Vec<String>,
    watch: fn(&Compose) -> Result<Box<dyn Any>>,
) -> Result<()> {
    let mut compose = Compose {
        program: docker,
        root: root.to_path_buf(),
        dir: PathBuf::new(),
    };
    if !compose.available() {
        eprintln!(
            "SKIP  docker compose is not available here: this scenario restarts the orchestrator under another claim."
        );
        return Err(Stop(77).into());
    }
    let dir = TempDir::new("sub")?;
    // The override mounts a file of it into the orchestrator's container.
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755))?;
    compose.dir = dir.path().to_path_buf();
    // Declared after `dir`, so dropped before it: the stack is restored while the files are there.
    let _restore = watch(&compose)?;

    // An owner that is already a `sub` must not be mapped again (that would move it to the `sub` of a
    // `sub`), and the move refuses a map that leaves it out: so a second run on one database stops
    // here, before it writes anything.
    let report = compose.run(false, &OWNERS_REPORT)?;
    if jq(
        &[
            "-e",
            r#"[.unmapped[]?.owner | select(test("^mock-[0-9a-f]{16}$"))] | length > 0"#,
        ],
        &text_of(&report.stdout),
    )?
    .0 && !report.stdout.is_empty()
    {
        eprintln!(
            "SKIP  the owners of this database are already subs (an earlier run moved them): docker compose --profile app down -v"
        );
        return Err(Stop(77).into());
    }

    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let base = env.url("BASE_URL", &edge);
    let people = People {
        dev: Person::of(env, &base, "dev@example.com")?,
        other: Person::of(env, &base, "someone-else@example.com")?,
        prompts: Person::of(env, &base, "prompts@example.com")?,
        tool: Person::of(env, &base, "tool-maker@example.com")?,
    };
    let before = under_the_email(&people, sheet)?;
    move_the_owners(&compose, sheet)?;
    under_the_sub(&people, sheet, &before)
}

const OWNERS_REPORT: [&str; 6] = [
    "run",
    "--rm",
    "--no-deps",
    "orchestrator",
    "owners",
    "report",
];

fn under_the_email(people: &People, sheet: &mut Sheet) -> Result<Before> {
    let dev_thread = people.dev.says_hi(sheet, "dev")?;
    let title = people.dev.title(&dev_thread)?;
    let messages = people.dev.messages(&dev_thread)?;
    sheet.check(
        !title.is_empty(),
        "dev: the thread has a title",
        "dev: the thread has no title",
    );
    let other_thread = people.other.says_hi(sheet, "someone-else")?;

    let name = format!("owner-move-{}", head(&uuid()?, 8));
    let prompt = jq(
        &[
            "-n",
            "--arg",
            "name",
            &name,
            r#"{
  name: $name, title: "Review", description: "Review a pull request",
  body: "Review this PR for {{focus}} at depth {{depth}}.",
  variables: [
    {id: "focus", question: "Focus?", type: "select", options: [{value: "security", label: "Security"}, {value: "speed", label: "Speed"}]},
    {id: "depth", question: "Depth?", type: "scale", to: 5}
  ]}"#,
        ],
        "",
    )?
    .1;
    // A success is 200 whatever the route answered (createPrompt and createUserToolServer were 201).
    let reply = people.prompts.answers(
        sheet,
        "prompts: createPrompt answers 200 (201 on the route)",
        "createPrompt",
        &[Arg::Json("body", &prompt)],
    )?;
    let prompt_id = field(&reply, ".id")?;
    sheet.check(
        prompt_id.starts_with("p-"),
        "prompts: the prompt is created",
        &format!(
            "prompts: no prompt id (the answer was: {})",
            head(&reply.body, 200)
        ),
    );

    let server = jq(
        &[
            "-n",
            r#"{name: "Owner move", url: "http://mock-mcp-search:8080/mcp", auth: {kind: "none"}}"#,
        ],
        "",
    )?
    .1;
    let reply = people.tool.answers(
        sheet,
        "tool-maker: createUserToolServer answers 200 (201 on the route)",
        "createUserToolServer",
        &[Arg::Json("body", &server)],
    )?;
    let server_id = field(&reply, ".id")?;
    sheet.check(
        server_id.starts_with("u-"),
        "tool-maker: the server is created",
        &format!(
            "tool-maker: no server id (the answer was: {})",
            head(&reply.body, 200)
        ),
    );

    let reply = people
        .dev
        .answers(sheet, "dev: getMyUsage answers 200", "getMyUsage", &[])?;
    let tasks = field(&reply, ".tasks")?;
    sheet.check(
        !tasks.is_empty(),
        &format!("dev: the usage ledger counts {tasks} task(s) before the move"),
        "dev: no usage before the move",
    );
    Ok(Before {
        dev_thread,
        other_thread,
        title,
        messages,
        prompt_id,
        server_id,
        tasks,
    })
}

/// The map, the move, and the restart on the copy that reads the sub.
fn move_the_owners(compose: &Compose, sheet: &mut Sheet) -> Result<()> {
    // The database may hold the people of every scenario that ran before this one (dev/e2e-all.sh
    // runs them on one stack), and the move refuses an incomplete map: the map takes the four people
    // of this scenario and every other owner that the report names as unmapped.
    let report = compose.run(false, &OWNERS_REPORT)?;
    let others = jqr(".unmapped[]?.owner", &text_of(&report.stdout))?;
    let mut others: Vec<&str> = others.split_whitespace().collect();
    others.sort_unstable();
    let mut rows = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for email in [
        "dev@example.com",
        "someone-else@example.com",
        "prompts@example.com",
        "tool-maker@example.com",
    ]
    .into_iter()
    .chain(others)
    {
        if seen.contains(&email) {
            continue;
        }
        seen.push(email);
        rows.push(format!("('{email}', '{}')", subject_of(email)?));
    }
    let sql = format!(
        "INSERT INTO owner_sub_map (email, sub) VALUES {} ON CONFLICT DO NOTHING",
        rows.join(", ")
    );
    let loaded = compose.run(
        false,
        &[
            "exec",
            "-T",
            "postgres",
            "sh",
            "-c",
            r#"psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1 -tAc "$1""#,
            "sh",
            &sql,
        ],
    )?;
    sheet.check(
        loaded.status.success(),
        "the map holds the four people and every other owner",
        &format!("the map could not be loaded: {}", text_of(&loaded.stderr)),
    );

    let report = compose.run(false, &OWNERS_REPORT)?;
    sheet.expect(
        "owners report exits 0 (the map is complete)",
        &exit_of(&report),
        "0",
    );
    sheet.expect(
        "the report is complete",
        &jqr(".complete", &text_of(&report.stdout))?,
        "true",
    );

    compose.run(false, &["stop", "orchestrator"])?;
    let moved = compose.run(
        false,
        &[
            "run",
            "--rm",
            "--no-deps",
            "orchestrator",
            "owners",
            "migrate",
        ],
    )?;
    sheet.expect("owners migrate exits 0", &exit_of(&moved), "0");
    let moved = text_of(&moved.stdout);
    let total = jq_or(".total", &moved, "0")?;
    sheet.check(
        total.parse::<i64>().is_ok_and(|n| n > 0),
        &format!("owners migrate moved {total} row(s)"),
        &format!("owners migrate moved nothing: {moved}"),
    );

    restart_on_the_sub(compose, sheet)
}

fn exit_of(output: &Output) -> String {
    // A signal has no code: the shell called it 128 and more, never 0.
    output
        .status
        .code()
        .map_or_else(|| "128".into(), |c| c.to_string())
}

fn restart_on_the_sub(compose: &Compose, sheet: &mut Sheet) -> Result<()> {
    let read = |name: &str| std::fs::read_to_string(compose.root.join(name)).unwrap_or_default();
    let config: String = read("dev/orchestrator.yaml")
        .lines()
        .map(|line| {
            if line == "    audiences: [dev-chat]" {
                format!("{line}\n    userClaim: sub\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect();
    let config_copy = compose.dir.join("orchestrator.sub.yaml");
    mounted(&config_copy, &config)?;
    sheet.check(
        config.contains("userClaim: sub"),
        "the copy of the configuration reads the sub",
        "the copy has no userClaim: sub",
    );
    // The MCP tokens file names a person too: with `userClaim: sub` its user must be the sub
    // (ADR 0108, ANR-1163), not an address.
    let subject = subject_of("dev@example.com")?;
    let tokens: String = read("dev/mcp-tokens.yaml")
        .split_inclusive('\n')
        .map(|line| {
            let (text, end) = line.strip_suffix('\n').map_or((line, ""), |t| (t, "\n"));
            if text == "- user: dev@example.com" {
                format!("- user: {subject}{end}")
            } else {
                line.to_string()
            }
        })
        .collect();
    let tokens_copy = compose.dir.join("mcp-tokens.sub.yaml");
    mounted(&tokens_copy, &tokens)?;
    let named = format!("- user: {subject}");
    sheet.check(
        tokens.lines().any(|l| l == named),
        "the copy of the MCP tokens file names the sub",
        "the MCP tokens copy still names an address",
    );
    std::fs::write(
        compose.dir.join(OVERRIDE),
        format!(
            "# Generated by cargo xtask dev e2e sub: the orchestrator's configuration mounted where the stack's own file is, reading the sub.\nservices:\n  orchestrator:\n    volumes:\n      - \"{}:/etc/orchestrator/config.yaml:ro\"\n      - \"{}:/etc/orchestrator/mcp-tokens.yaml:ro\"\n",
            config_copy.display(),
            tokens_copy.display()
        ),
    )?;
    std::fs::write(compose.dir.join(RESTART_NEEDED), "")?;
    let up = compose.run(
        true,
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
    let said = text_of(&up.stderr);
    let lines: Vec<&str> = said.lines().collect();
    let tail = lines[lines.len().saturating_sub(3)..].join("\n");
    sheet.check(
        up.status.success(),
        "the orchestrator restarted with auth.jwt.userClaim: sub",
        &format!("the orchestrator did not restart: {tail}"),
    );
    Ok(())
}

fn ids_of(reply: &Reply) -> Result<String> {
    jqr(r#"[.[].id] | join(" ")"#, &reply.body)
}

/// How many items of the answer have the id.
fn of_id(reply: &Reply, list: &str, id: &str) -> Result<String> {
    let program = format!("[.{list}[] | select(.id == $id)] | length");
    Ok(jq(&["-r", "--arg", "id", id, &program], &reply.body)?.1)
}

fn under_the_sub(people: &People, sheet: &mut Sheet, before: &Before) -> Result<()> {
    let People {
        dev,
        other,
        prompts,
        tool,
    } = people;
    let me = dev.answers(sheet, "dev: getMe answers 200 under the sub", "getMe", &[])?;
    sheet.expect(
        "dev: the principal is the sub",
        &field(&me, ".user")?,
        &subject_of("dev@example.com")?,
    );

    let list = dev.answers(sheet, "dev: listThreads answers 200", "listThreads", &[])?;
    let ids = ids_of(&list)?;
    let holds = |id: &str| format!(" {ids} ").contains(&format!(" {id} "));
    sheet.check(
        holds(&before.dev_thread),
        "dev: the thread is still theirs",
        &format!(
            "dev: the thread is gone (the list holds: {})",
            if ids.is_empty() { "none" } else { &ids }
        ),
    );
    sheet.check(
        !holds(&before.other_thread),
        "dev: someone-else's thread is not in dev's list",
        "dev: someone-else's thread is in dev's list",
    );
    sheet.expect(
        "dev: the title is unchanged",
        &dev.title(&before.dev_thread)?,
        &before.title,
    );
    sheet.expect(
        "dev: the messages are unchanged",
        &dev.messages(&before.dev_thread)?,
        &before.messages,
    );

    let list = other.answers(
        sheet,
        "someone-else: listThreads answers 200",
        "listThreads",
        &[],
    )?;
    let ids = ids_of(&list)?;
    let holds = |id: &str| format!(" {ids} ").contains(&format!(" {id} "));
    sheet.check(
        holds(&before.other_thread),
        "someone-else: the thread is still theirs",
        &format!(
            "someone-else: the thread is gone (the list holds: {})",
            if ids.is_empty() { "none" } else { &ids }
        ),
    );
    sheet.check(
        !holds(&before.dev_thread),
        "someone-else: dev's thread is not in their list",
        "someone-else: dev's thread is in their list",
    );

    let list = prompts.answers(
        sheet,
        "prompts: listPrompts scope=mine answers 200",
        "listPrompts",
        &[Arg::Text("scope", "mine")],
    )?;
    sheet.expect(
        "prompts: the prompt is still theirs",
        &of_id(&list, "items", &before.prompt_id)?,
        "1",
    );

    let list = tool.answers(
        sheet,
        "tool-maker: listUserToolServers answers 200",
        "listUserToolServers",
        &[],
    )?;
    sheet.expect(
        "tool-maker: the server is still theirs",
        &of_id(&list, "servers", &before.server_id)?,
        "1",
    );

    let usage = dev.answers(
        sheet,
        "dev: getMyUsage answers 200 under the sub",
        "getMyUsage",
        &[],
    )?;
    sheet.expect(
        "dev: the usage ledger counts the same tasks",
        &field(&usage, ".tasks")?,
        &before.tasks,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;

    fn env(base: &str) -> Env {
        Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ])
    }

    /// A restore that runs in this process, where there is no xtask to start.
    struct Here(Compose);

    impl Drop for Here {
        fn drop(&mut self) {
            self.0.restore();
        }
    }

    fn here(compose: &Compose) -> Result<Box<dyn Any>> {
        Ok(Box::new(Here(compose.clone())))
    }

    /// A `docker` that does nothing and succeeds.
    fn docker() -> Vec<String> {
        vec!["true".into()]
    }

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        run_with(&env(base), &root(), sheet, docker(), here)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| (200, "{}".into()))?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l == "FAIL dev: the thread has no title"),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("sub e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 1);
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }

    #[test]
    fn without_docker_compose_it_is_a_skip() -> Result<()> {
        let mut sheet = Sheet::new();
        let code = run_with(
            &env("http://127.0.0.1:1"),
            &root(),
            &mut sheet,
            vec!["false".into()],
            here,
        )?;
        assert_eq!(code, 77);
        assert!(sheet.lines.is_empty(), "{:?}", sheet.lines);
        Ok(())
    }
}
