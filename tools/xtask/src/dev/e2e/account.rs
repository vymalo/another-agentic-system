//! Deleting an account (ADR 0098, issue 294): `deleteAccount` erases everything of one person, in
//! every place the system keeps it, touches nobody else, and is refused while a job of theirs works.
//!
//! Start the `app` profile first. The people are users of dev/mock-oidc/users.json:
//! `eraser@example.com` and `eraser-2@example.com` hold the role `eraser` of dev/orchestrator.yaml
//! (the only role with `account.delete`, and with `tools.user.add` for the server each adds);
//! `someone-else@example.com` and `admin@example.com` do not hold `account.delete`. The section
//! `account.erase` of the same file turns the procedure on and names the operator's words about the
//! identity provider. The agents are `chat` (the scripted `[mock:slow]` keeps a task `working`) and
//! `coder-share` (it makes an SVG, a PNG and a JSON file and shares them, so the orchestrator keeps
//! three files under `threads/<thread>/` of the artifact volume, ADR 0032).
//!
//! What it checks:
//! * SETUP: `eraser` has three threads (one with three files and a share link another user opens,
//!   a chat, one that works) and one MCP server with a bearer token sealed in Postgres; `eraser-2`
//!   has a thread with three files, a share link and a server of its own;
//! * REFUSED, NOTHING TOUCHED: a person without `account.delete` is 403, whatever account they
//!   name; `eraser-2` naming `eraser` is 404 (not yours), the same answer as for a key that does not
//!   exist; a wrong confirmation is 400 `confirmation_mismatch`; a thread that works is 409
//!   `account_busy` and the message says how many; after each, every row and file is where it was;
//! * ERASED: stopped, the thread that worked is `cancelled`, and `deleteAccount` is 200 with
//!   `status: erasing`, three threads erased, `notErased` the four closed words and the operator's
//!   `identityNote`. Then the threads, the export and the link are 404 for everybody, the lists are
//!   empty, the directories of the threads are gone from the volume (`thread_purges_pending` is 0),
//!   the database holds no row of `eraser`, the sealed rows are back to what they were, a second
//!   call is 404 and `accounts_erased_total` went up;
//! * THE OTHER PERSON: `eraser-2`'s thread, link, files, server, rows and sealed credential are as
//!   they were, and `someone-else`'s thread is untouched;
//! * NO SECRET: the two tokens this run planted are in no answer and in no line of the
//!   orchestrator's log.
//!
//! Not covered here: the GitHub link of ADR 0064 (the stack has no `links` section); it is tested in
//! orchestrator/crates/app/tests/account.rs.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `ORCH_SERVICE` (orchestrator),
//! `MOCK_HOST` (mock-mcp-search, the one host `userToolServers.egress.allow` names),
//! `IDENTITY_NOTE` (the `account.erase.identityNote`, which the answer must repeat), `TIMEOUT` (120,
//! the seconds to wait for a thread to stop or for the files to go), `RPC_TIMEOUT`.
//!
//! It reads the artifact volume with a throwaway container of the image of the `postgres` service
//! (the orchestrator's image has no shell), the database with `docker compose exec postgres psql`
//! and the metrics through `docker compose exec edge wget`. It erases the accounts it makes,
//! `eraser-2`'s at the end. Needs curl, jq and docker.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;

use super::docker::Docker;
use super::rpc::{Arg, Pending, Reply, Rpc, auth_header, error_code, error_message, frames_code};
use super::{Env, Sheet, Stop, finished, head, jq, listed_agents, require_tools, uuid, wait};

const ERASER: &str = "eraser@example.com";
const ERASER2: &str = "eraser-2@example.com";
const ELSE: &str = "someone-else@example.com";
const ADMIN: &str = "admin@example.com";

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, sheet, Docker::of(vec!["docker".into()]))
}

fn run_with(env: &Env, sheet: &mut Sheet, docker: Docker) -> Result<i32> {
    let body = body(env, sheet, docker);
    finished(sheet, body, "account e2e")
}

struct Stack {
    eraser: Rpc,
    eraser2: Rpc,
    other: Rpc,
    admin: Rpc,
    docker: Docker,
    service: String,
    timeout: u64,
}

/// What the script's `rpc` printed: the body of a success, else nothing and the error on stderr.
fn said(reply: Reply) -> String {
    if reply.ok() {
        reply.body
    } else {
        eprintln!("{}", reply.error);
        String::new()
    }
}

fn of(input: &str, args: &[&str]) -> Result<String> {
    Ok(jq(args, input)?.1)
}

/// [`of`], where the script assigned it: jq failing ends the scenario with its own exit 5.
fn taken(input: &str, args: &[&str]) -> Result<String> {
    let (ok, out) = jq(args, input)?;
    if ok { Ok(out) } else { Err(Stop(5).into()) }
}

/// Arithmetic of the script on what is not a number ended it with 2.
fn number(text: &str) -> Result<i64> {
    text.parse().map_err(|_| Stop(2).into())
}

impl Stack {
    /// One call: everything the API said goes into `seen`.
    fn call(
        &self,
        seen: &mut String,
        person: &Rpc,
        procedure: &str,
        args: &[Arg],
    ) -> Result<Reply> {
        let reply = person.call(procedure, args)?;
        seen.push_str(&reply.body);
        seen.push('\n');
        Ok(reply)
    }

    /// The state the API says, or nothing.
    fn state_of(&self, person: &Rpc, thread: &str) -> Result<String> {
        let reply = person.call("getThread", &[Arg::Text("threadId", thread)])?;
        state_in(&reply)
    }

    /// Whether the API says `state` within `TIMEOUT` seconds, looking every 0.5 s.
    fn reaches(&self, person: &Rpc, thread: &str, state: &str) -> Result<bool> {
        let limit = wait::Limit::Looks {
            looks: self.timeout.saturating_mul(2),
            silent_after: Duration::from_secs(self.timeout),
        };
        let every = Duration::from_millis(500);
        let (reached, _) = wait::for_thread(person, thread, every, limit, |reply| {
            Ok(state_in(reply)? == state)
        })?;
        Ok(reached)
    }

    fn start_run(&self, person: &Rpc, agent: &str, thread: &str, text: &str) -> Result<Pending> {
        let message = uuid()?;
        let input = jq(
            &[
                "-nc",
                "--arg",
                "thread",
                thread,
                "--arg",
                "run",
                &uuid()?,
                "--arg",
                "msg",
                &message,
                "--arg",
                "text",
                text,
                r#"{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}"#,
            ],
            "",
        )?
        .1;
        person.start_frames(
            "runAgent",
            &[Arg::Text("agentId", agent), Arg::Json("body", &input)],
            self.timeout,
        )
    }

    /// One run to its end: `200`, or `refused`.
    fn post_run(&self, person: &Rpc, agent: &str, thread: &str, text: &str) -> Result<String> {
        let reply = self.start_run(person, agent, thread, text)?.frames()?;
        Ok(frames_code(&reply))
    }

    fn ends_done(&self, person: &Rpc, thread: &str) -> Result<()> {
        if !self.reaches(person, thread, "done")? {
            eprintln!("the thread {thread} did not end done");
        }
        Ok(())
    }

    /// A thread of coder-share that ends done with three files; its id.
    fn files_thread(&self, person: &Rpc) -> Result<String> {
        let thread = uuid()?;
        let text = "[mock:share] make me a small chart as an SVG, a picture and a report, and show them to me";
        let code = self.post_run(person, "coder-share", &thread, text)?;
        if code != "200" {
            eprintln!("the run of coder-share was refused ({code})");
        }
        self.ends_done(person, &thread)?;
        Ok(thread)
    }

    fn chat_thread(&self, person: &Rpc, text: &str) -> Result<String> {
        let thread = uuid()?;
        self.post_run(person, "chat", &thread, text)?;
        self.ends_done(person, &thread)?;
        Ok(thread)
    }

    /// A server with a bearer token: its id (empty when none) and the answer.
    fn add_server(
        &self,
        seen: &mut String,
        person: &Rpc,
        name: &str,
        url: &str,
        secret: &str,
    ) -> Result<(String, String)> {
        let body = jq(
            &[
                "-n",
                "--arg",
                "name",
                name,
                "--arg",
                "url",
                url,
                "--arg",
                "secret",
                secret,
                r#"{name: $name, url: $url, auth: {kind: "bearer"}, secret: $secret}"#,
            ],
            "",
        )?
        .1;
        let reply = self.call(
            seen,
            person,
            "createUserToolServer",
            &[Arg::Json("body", &body)],
        )?;
        let id = taken(&reply.body, &["-r", ".id // empty"])?;
        Ok((id, reply.body))
    }
}

fn state_in(reply: &Reply) -> Result<String> {
    Ok(if reply.ok() {
        of(&reply.body, &["-r", ".state // empty"])?
    } else {
        String::new()
    })
}

/// The stores of the stack, read from outside the API.
struct Stores<'a> {
    stack: &'a Stack,
    volume: String,
    /// An image with a shell, to read the volume with.
    helper: String,
}

impl Stores<'_> {
    /// The names under `dir` of the artifact root; nothing when it is not there.
    fn volume_ls(&self, dir: &str) -> Result<Vec<String>> {
        let mount = format!("{}:/a:ro", self.volume);
        let path = format!("/a/{dir}");
        let out = self.stack.docker.said(&[
            "run",
            "--rm",
            "-v",
            &mount,
            "--entrypoint",
            "ls",
            &self.helper,
            &path,
        ])?;
        Ok(out.lines().map(str::to_string).collect())
    }

    /// How many kept files (a 64 hex digit name) the volume holds for the thread.
    fn files_in(&self, thread: &str) -> Result<String> {
        let kept = self
            .volume_ls(&format!("threads/{thread}"))?
            .iter()
            .filter(|n| n.len() == 64 && n.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
            .count();
        Ok(kept.to_string())
    }

    fn entries(&self, thread: &str) -> Result<String> {
        Ok(self
            .volume_ls(&format!("threads/{thread}"))?
            .len()
            .to_string())
    }

    /// What psql printed, and whether it left with 0.
    fn sql(&self, query: &str) -> Result<(bool, String)> {
        let out = self.stack.docker.app(&[
            "exec", "-T", "postgres", "psql", "-U", "postgres", "-d", "orch", "-At", "-c", query,
        ])?;
        Ok((
            out.status.success(),
            String::from_utf8_lossy(&out.stdout)
                .trim_end_matches('\n')
                .to_string(),
        ))
    }

    fn sql_or_unreadable(&self, query: &str) -> Result<String> {
        let (ok, out) = self.sql(query)?;
        Ok(if ok {
            out
        } else {
            format!("{out}\nunreadable")
                .trim_start_matches('\n')
                .to_string()
        })
    }

    /// How many rows of the person the tables that hold their records have: "threads servers
    /// prompts presets devices links usage".
    fn rows(&self, owner: &str) -> Result<String> {
        let tables = [
            "threads",
            "user_tool_servers",
            "user_prompts",
            "user_team_presets",
            "notification_devices",
            "account_links",
            "usage_tasks",
        ];
        let counts: Vec<String> = tables
            .iter()
            .map(|t| format!("(select count(*) from {t} where owner = '{owner}')"))
            .collect();
        // The script piped psql into `tr`, so a failed query is what it printed, not "unreadable".
        Ok(self
            .sql(&format!("select {}", counts.join(", ")))?
            .1
            .replace('|', " "))
    }

    fn events_of(&self, threads: &[&str]) -> Result<String> {
        let list: Vec<String> = threads.iter().map(|t| format!("'{t}'")).collect();
        self.sql_or_unreadable(&format!(
            "select count(*) from events where thread_id in ({})",
            list.join(",")
        ))
    }

    fn sealed(&self) -> Result<String> {
        self.sql_or_unreadable("select count(*) from user_secrets")
    }

    /// The value of a sample of the orchestrator's /metrics, read from inside the stack; `none`.
    fn metric(&self, name: &str) -> Result<String> {
        let url = format!("http://{}:8080/metrics", self.stack.service);
        let text = self
            .stack
            .docker
            .said(&["compose", "exec", "-T", "edge", "wget", "-qO-", &url])?;
        let values: Vec<&str> = text
            .lines()
            .filter_map(|l| {
                let mut words = l.split_whitespace();
                (words.next() == Some(name)).then(|| words.next().unwrap_or_default())
            })
            .collect();
        Ok(if values.is_empty() {
            "none".into()
        } else {
            values.join("\n")
        })
    }
}

/// The first `n` words of a row count.
fn first_two(rows: &str) -> String {
    rows.split(' ').take(2).collect::<Vec<_>>().join(" ")
}

/// Whether a kept-until date is absent or a date of this century.
fn absent_or_date(kept: &str) -> bool {
    let b = kept.as_bytes();
    kept == "none"
        || (b.len() >= 5
            && kept.starts_with("20")
            && b[2].is_ascii_digit()
            && b[3].is_ascii_digit()
            && b[4] == b'-')
}

fn url_of(env: &Env) -> String {
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    env.url("BASE_URL", &edge)
}

fn body(env: &Env, sheet: &mut Sheet, docker: Docker) -> Result<()> {
    let base = url_of(env);
    let person = |email: &str| Rpc::new(env, &base, auth_header(env, email)?);
    let stack = Stack {
        eraser: person(ERASER)?,
        eraser2: person(ERASER2)?,
        other: person(ELSE)?,
        admin: person(ADMIN)?,
        docker,
        service: env.or("ORCH_SERVICE", "orchestrator"),
        timeout: env.seconds("TIMEOUT", 120)?,
    };
    require_tools(&["curl", "jq"])?;
    if !stack.docker.found() {
        eprintln!("docker is required and was not found");
        return Err(Stop(2).into());
    }
    // The secrets this run plants: none of them may be found in an answer or in the log.
    let stamp = format!(
        "{}-{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        std::process::id()
    );
    let secrets = [
        format!("SENTINEL-account-bearer-{stamp}-aaaa"),
        format!("SENTINEL-account-bearer-{stamp}-bbbb"),
    ];
    let stores = preconditions(&stack)?;
    let mut seen = String::new();

    // Clean start: an earlier run that was killed may have left either account behind.
    delete(&stack, &mut seen, &stack.eraser, ERASER, ERASER)?;
    delete(&stack, &mut seen, &stack.eraser2, ERASER2, ERASER2)?;
    let sealed_before = stores.sealed()?;
    if sealed_before.is_empty() || sealed_before == "unreadable" {
        sheet.bad("the table user_secrets cannot be read from the compose postgres");
        return Ok(());
    }

    let mock_host = env.or("MOCK_HOST", "mock-mcp-search");
    let url = format!("http://{mock_host}:8080/mcp");
    let note = env.or(
        "IDENTITY_NOTE",
        "Delete your account at the identity provider of this stack, if it has one.",
    );
    let (world, slow) = set_up(
        &stack,
        sheet,
        &stores,
        &mut seen,
        &url,
        &secrets,
        &sealed_before,
    )?;
    refused(&stack, sheet, &stores, &mut seen, &world, &stamp)?;
    stopped(&stack, sheet, &mut seen, &world.slow)?;
    // However the stopped run ended: the script did not look.
    slow.wait()?;
    erased(&stack, sheet, &stores, &mut seen, &world, &note)?;
    others(&stack, sheet, &stores, &mut seen, &world)?;
    no_secret(&stack, sheet, &seen, &secrets)?;
    clean_up(&stack, sheet, &mut seen, &world)
}

/// The agents, the permission and the volume of the stack; anything missing ends it with 2.
fn preconditions(stack: &Stack) -> Result<Stores<'_>> {
    let agents = listed_agents(&stack.eraser)?;
    for agent in ["chat", "coder-share"] {
        if !format!(" {agents} ").contains(&format!(" {agent} ")) {
            eprintln!(
                "the agent '{agent}' is not listed by listAgents: is this the app profile of compose.yaml, with dev/agents.yaml?"
            );
            return Err(Stop(2).into());
        }
    }
    let may_delete = |person: &Rpc| -> Result<String> {
        let me = said(person.call("getMe", &[])?);
        of(
            &me,
            &[
                "-r",
                r#"[.permissions[].permission] | index("account.delete") != null"#,
            ],
        )
    };
    if may_delete(&stack.eraser)? != "true" {
        eprintln!(
            "getMe does not list account.delete for {ERASER}: is dev/orchestrator.yaml the one of ADR 0098 (the role eraser, the section account.erase)?"
        );
        return Err(Stop(2).into());
    }
    if may_delete(&stack.other)? != "false" {
        eprintln!("getMe lists account.delete for {ELSE}: no role but eraser holds it");
        return Err(Stop(2).into());
    }
    let first = |text: String| text.lines().next().unwrap_or_default().to_string();
    let docker = &stack.docker;
    let container = first(docker.said(&["compose", "ps", "-q", &stack.service])?);
    let mut volume = String::new();
    if !container.is_empty() {
        let format = r#"{{range .Mounts}}{{if eq .Destination "/var/lib/orchestrator/artifacts"}}{{.Name}}{{end}}{{end}}"#;
        volume = docker.said(&["inspect", "--format", format, &container])?;
    }
    let postgres = first(docker.said(&["compose", "ps", "-q", "postgres"])?);
    let helper = docker.said(&["inspect", "--format", "{{.Config.Image}}", &postgres])?;
    if volume.is_empty() || helper.is_empty() {
        eprintln!(
            "cannot find the artifact volume of the compose service '{}' (ORCH_SERVICE) or an image to read it with: is the stack started with docker compose from this repository?",
            stack.service
        );
        return Err(Stop(2).into());
    }
    Ok(Stores {
        stack,
        volume,
        helper,
    })
}

fn delete(
    stack: &Stack,
    seen: &mut String,
    person: &Rpc,
    account: &str,
    confirm: &str,
) -> Result<Reply> {
    stack.call(
        seen,
        person,
        "deleteAccount",
        &[Arg::Text("account", account), Arg::Text("confirm", confirm)],
    )
}

fn thread_call(
    stack: &Stack,
    seen: &mut String,
    person: &Rpc,
    procedure: &str,
    thread: &str,
) -> Result<Reply> {
    stack.call(seen, person, procedure, &[Arg::Text("threadId", thread)])
}

fn open_link(stack: &Stack, seen: &mut String, person: &Rpc, token: &str) -> Result<String> {
    Ok(stack
        .call(
            seen,
            person,
            "getSharedThread",
            &[Arg::Text("token", token)],
        )?
        .status)
}

/// Shares the thread, checks the 200 as `name`, and gives the token of the link.
fn share(
    stack: &Stack,
    sheet: &mut Sheet,
    seen: &mut String,
    person: &Rpc,
    thread: &str,
    name: &str,
) -> Result<String> {
    let reply = stack.call(
        seen,
        person,
        "shareThread",
        &[
            Arg::Text("threadId", thread),
            Arg::Json("body", r#"{"visibility":"internal"}"#),
        ],
    )?;
    sheet.expect(name, &reply.status, "200");
    taken(&reply.body, &["-r", r#".url // empty | sub("^.*/s/"; "")"#])
}

/// What the parts hand to each other.
struct World {
    files1: String,
    chat1: String,
    slow: String,
    files2: String,
    else1: String,
    token1: String,
    token2: String,
    server1: String,
    server2: String,
    rows_eraser: String,
    rows_eraser2: String,
    sealed_before: i64,
}

#[allow(clippy::too_many_arguments)]
fn set_up(
    stack: &Stack,
    sheet: &mut Sheet,
    stores: &Stores,
    seen: &mut String,
    url: &str,
    secrets: &[String; 2],
    sealed_before: &str,
) -> Result<(World, Pending)> {
    sheet.say(
        "== two people with threads, files, a link and a server each; a third who stays out of it",
    );
    let (eraser, eraser2, other) = (&stack.eraser, &stack.eraser2, &stack.other);
    let files1 = stack.files_thread(eraser)?;
    let chat1 = stack.chat_thread(eraser, "hello from the account that will be erased")?;
    sheet.expect(
        "eraser's coder thread has three files in the volume",
        &stores.files_in(&files1)?,
        "3",
    );
    sheet.expect(
        "eraser's chat thread is done",
        &stack.state_of(eraser, &chat1)?,
        "done",
    );
    let token1 = share(
        stack,
        sheet,
        seen,
        eraser,
        &files1,
        "eraser shares the coder thread (200)",
    )?;
    sheet.expect(
        "eraser's link is opened by another user (200)",
        &open_link(stack, seen, other, &token1)?,
        "200",
    );
    let (server1, answer) = stack.add_server(seen, eraser, "Eraser's search", url, &secrets[0])?;
    sheet.check(
        !server1.is_empty(),
        &format!("eraser adds an MCP server with a bearer token ({server1})"),
        &format!("eraser's server was not added: {}", head(&answer, 300)),
    );
    let slow = uuid()?;
    let pending = stack.start_run(
        eraser,
        "chat",
        &slow,
        "[mock:slow] Refactor the parser, and take your time.",
    )?;
    if stack.reaches(eraser, &slow, "working")? {
        sheet.ok("eraser has a thread that works");
    } else {
        let state = stack.state_of(eraser, &slow)?;
        sheet.bad(&format!(
            "eraser's slow thread never worked (it is '{state}')"
        ));
    }

    let files2 = stack.files_thread(eraser2)?;
    sheet.expect(
        "eraser-2's coder thread has three files in the volume",
        &stores.files_in(&files2)?,
        "3",
    );
    let token2 = share(
        stack,
        sheet,
        seen,
        eraser2,
        &files2,
        "eraser-2 shares it (200)",
    )?;
    let (server2, _) = stack.add_server(seen, eraser2, "Eraser Two's search", url, &secrets[1])?;
    sheet.check(
        !server2.is_empty(),
        &format!("eraser-2 adds a server of its own ({server2})"),
        "eraser-2's server was not added",
    );
    let else1 = stack.chat_thread(other, "hello from somebody who is not erased")?;
    sheet.expect(
        "someone-else has a chat thread",
        &stack.state_of(other, &else1)?,
        "done",
    );

    let rows_eraser = stores.rows(ERASER)?;
    let rows_eraser2 = stores.rows(ERASER2)?;
    sheet.expect(
        "the database holds eraser's three threads and one server",
        &first_two(&rows_eraser),
        "3 1",
    );
    sheet.expect(
        "and eraser-2's one thread and one server",
        &first_two(&rows_eraser2),
        "1 1",
    );
    let sealed = number(&stores.sealed()?)?;
    let sealed_before = number(sealed_before)?;
    sheet.expect(
        "the sealed store grew by the two credentials",
        &(sealed - sealed_before).to_string(),
        "2",
    );
    let events = stores.events_of(&[&files1, &chat1, &slow])?;
    sheet.check(
        events != "unreadable" && events.parse::<i64>().is_ok_and(|n| n > 0),
        &format!("the log of eraser's threads has {events} events"),
        &format!("the log of eraser's threads cannot be read ({events})"),
    );
    let world = World {
        files1,
        chat1,
        slow,
        files2,
        else1,
        token1,
        token2,
        server1,
        server2,
        rows_eraser,
        rows_eraser2,
        sealed_before,
    };
    Ok((world, pending))
}

fn refused(
    stack: &Stack,
    sheet: &mut Sheet,
    stores: &Stores,
    seen: &mut String,
    world: &World,
    stamp: &str,
) -> Result<()> {
    sheet.say("== refused: no permission, not yours, a wrong confirmation, a job that works");
    let (eraser, eraser2, other) = (&stack.eraser, &stack.eraser2, &stack.other);
    let reply = delete(stack, seen, other, ERASER, ERASER)?;
    sheet.expect(
        "someone-else (no account.delete) naming eraser's account is 403",
        &reply.status,
        "403",
    );
    sheet.expect(
        "  with the code forbidden",
        &error_code(&reply.body)?,
        "forbidden",
    );
    sheet.expect(
        "the administrator (no account.delete) is 403 too",
        &delete(stack, seen, &stack.admin, ERASER, ERASER)?.status,
        "403",
    );
    let not_yours = delete(stack, seen, eraser2, ERASER, ERASER)?;
    sheet.expect(
        "eraser-2 naming eraser's account is 404 (not yours)",
        &not_yours.status,
        "404",
    );
    let nobody = format!("nobody-{stamp}@example.com");
    let reply = delete(stack, seen, eraser2, &nobody, &nobody)?;
    sheet.expect(
        "a key that does not exist is a 404 too",
        &reply.status,
        "404",
    );
    sheet.expect(
        "  and the same answer, body for body",
        if reply.body == not_yours.body {
            "same"
        } else {
            "different"
        },
        "same",
    );
    let reply = delete(stack, seen, eraser2, ERASER2, ERASER)?;
    sheet.expect(
        "eraser-2 with eraser's key as the confirmation of its own account is 400",
        &reply.status,
        "400",
    );
    sheet.expect(
        "  with the code confirmation_mismatch",
        &error_code(&reply.body)?,
        "confirmation_mismatch",
    );
    let reply = delete(stack, seen, eraser, ERASER, "not-the-key")?;
    sheet.expect(
        "eraser with a confirmation that is not the key is 400",
        &reply.status,
        "400",
    );
    sheet.expect(
        "  with the code confirmation_mismatch",
        &error_code(&reply.body)?,
        "confirmation_mismatch",
    );
    let reply = delete(stack, seen, eraser, ERASER, ERASER)?;
    sheet.expect(
        "eraser with a thread that works is 409",
        &reply.status,
        "409",
    );
    sheet.expect(
        "  with the code account_busy",
        &error_code(&reply.body)?,
        "account_busy",
    );
    let message = error_message(&reply.body)?;
    sheet.check(
        message.contains("1 of your threads"),
        "  and says how many threads work",
        &format!("  the message does not say that one thread works: {message}"),
    );
    sheet.expect(
        "nothing was touched: the same rows",
        &stores.rows(ERASER)?,
        &world.rows_eraser,
    );
    sheet.expect(
        "  the thread still works",
        &stack.state_of(eraser, &world.slow)?,
        "working",
    );
    sheet.expect(
        "  the files are in the volume",
        &stores.files_in(&world.files1)?,
        "3",
    );
    sheet.expect(
        "  the link still opens",
        &open_link(stack, seen, other, &world.token1)?,
        "200",
    );
    Ok(())
}

fn stopped(stack: &Stack, sheet: &mut Sheet, seen: &mut String, slow: &str) -> Result<()> {
    sheet.say("== a thread that has been stopped is no obstacle");
    let eraser = &stack.eraser;
    sheet.expect(
        "stopping the thread is accepted (200)",
        &thread_call(stack, seen, eraser, "cancelThread", slow)?.status,
        "200",
    );
    if stack.reaches(eraser, slow, "cancelled")? {
        sheet.ok("the thread is cancelled when the agent reports the stop");
    } else {
        let state = stack.state_of(eraser, slow)?;
        sheet.bad(&format!(
            "the thread did not reach cancelled (it is '{state}')"
        ));
    }
    Ok(())
}

fn erased(
    stack: &Stack,
    sheet: &mut Sheet,
    stores: &Stores,
    seen: &mut String,
    world: &World,
    note: &str,
) -> Result<()> {
    sheet.say("== eraser deletes their account");
    let (eraser, other) = (&stack.eraser, &stack.other);
    let before = stores.metric("accounts_erased_total")?;
    let reply = delete(stack, seen, eraser, ERASER, ERASER)?;
    sheet.expect("deleteAccount is 200", &reply.status, "200");
    let answer = reply.body;
    let read = |program: &str| of(&answer, &["-r", program]);
    sheet.expect(
        "it says the account is being erased",
        &read(".status")?,
        "erasing",
    );
    sheet.expect("it counts the three threads", &read(".threadsErased")?, "3");
    sheet.expect(
        "it names what no call can erase, in the four closed words",
        &read(r#".notErased | sort | join(",")"#)?,
        "agent_store,backups,identity_provider,model_provider",
    );
    sheet.expect(
        "it repeats the operator's note about the identity provider",
        &read(".identityNote // empty")?,
        note,
    );
    let kept = read(r#".keptUntil // "none""#)?;
    if absent_or_date(&kept) {
        sheet.ok("keptUntil is absent (no counts of usage) or a date");
    } else {
        let kept = read(".keptUntil")?;
        sheet.bad(&format!("keptUntil is neither absent nor a date: {kept}"));
    }
    for thread in [&world.files1, &world.chat1, &world.slow] {
        sheet.expect(
            &format!("the thread {thread} is a 404"),
            &thread_call(stack, seen, eraser, "getThread", thread)?.status,
            "404",
        );
    }
    sheet.expect(
        "the export of the coder thread is a 404",
        &eraser.export_coded(&world.files1)?.0,
        "404",
    );
    sheet.expect(
        "the link is a 404 for the user it was shown to",
        &open_link(stack, seen, other, &world.token1)?,
        "404",
    );
    sheet.expect(
        "and for eraser",
        &open_link(stack, seen, eraser, &world.token1)?,
        "404",
    );
    let list = said(eraser.call("listThreads", &[Arg::Json("limit", "100")])?);
    sheet.expect(
        "eraser's list of threads is empty",
        &of(&list, &["-r", "length"])?,
        "0",
    );
    let servers = stack.call(seen, eraser, "listUserToolServers", &[])?;
    sheet.expect(
        "eraser's list of MCP servers is empty",
        &servers.status,
        "200",
    );
    sheet.expect(
        "  none",
        &of(&servers.body, &["-r", ".servers | length"])?,
        "0",
    );
    let by_id = [Arg::Text("serverId", &world.server1)];
    sheet.expect(
        "eraser's server is a 404 by its id",
        &stack
            .call(seen, eraser, "deleteUserToolServer", &by_id)?
            .status,
        "404",
    );
    purged(stack, sheet, stores, world)?;
    let after = stores.metric("accounts_erased_total")?;
    let went_up = match (before.parse::<i64>(), after.parse::<i64>()) {
        (Ok(before), Ok(after)) => after > before,
        _ => false,
    };
    sheet.check(
        went_up,
        &format!("accounts_erased_total went up ({before} to {after})"),
        &format!("accounts_erased_total did not go up (was '{before}', is '{after}')"),
    );
    sheet.expect(
        "a second deleteAccount, with nothing left, is a 404",
        &delete(stack, seen, eraser, ERASER, ERASER)?.status,
        "404",
    );
    Ok(())
}

/// The files are erased by the purge sweep, which the answer does not wait for.
fn purged(stack: &Stack, sheet: &mut Sheet, stores: &Stores, world: &World) -> Result<()> {
    let (files1, chat1, slow) = (&world.files1, &world.chat1, &world.slow);
    let mut waited = 0;
    loop {
        let left = stores.files_in(files1)? + &stores.entries(chat1)? + &stores.entries(slow)?;
        if left == "000" || waited >= stack.timeout {
            break;
        }
        waited += 1;
        std::thread::sleep(Duration::from_secs(1));
    }
    sheet.expect(
        "the directories of eraser's threads are gone from the volume",
        &stores.files_in(files1)?,
        "0",
    );
    sheet.expect("  the chat's too", &stores.entries(chat1)?, "0");
    sheet.expect("  and the one that worked", &stores.entries(slow)?, "0");
    sheet.expect(
        "nothing is left to purge (thread_purges_pending)",
        &stores.metric("thread_purges_pending")?,
        "0",
    );
    sheet.expect(
        "the database holds no row of eraser (threads, servers, prompts, presets, devices, links, usage)",
        &stores.rows(ERASER)?,
        "0 0 0 0 0 0 0",
    );
    sheet.expect(
        "  no event of their threads",
        &stores.events_of(&[files1, chat1, slow])?,
        "0",
    );
    sheet.expect(
        "  and the sealed credential is gone with the server",
        &stores.sealed()?,
        &(world.sealed_before + 1).to_string(),
    );
    Ok(())
}

fn others(
    stack: &Stack,
    sheet: &mut Sheet,
    stores: &Stores,
    seen: &mut String,
    world: &World,
) -> Result<()> {
    sheet.say("== the other people are as they were");
    let (eraser2, other) = (&stack.eraser2, &stack.other);
    sheet.expect(
        "eraser-2 naming the erased account is a 404",
        &delete(stack, seen, eraser2, ERASER, ERASER)?.status,
        "404",
    );
    sheet.expect(
        "eraser-2's thread still reads",
        &thread_call(stack, seen, eraser2, "getThread", &world.files2)?.status,
        "200",
    );
    sheet.expect(
        "  its link still opens",
        &open_link(stack, seen, other, &world.token2)?,
        "200",
    );
    sheet.expect(
        "  its three files are still in the volume",
        &stores.files_in(&world.files2)?,
        "3",
    );
    let servers = stack.call(seen, eraser2, "listUserToolServers", &[])?;
    sheet.expect("  its server is still listed", &servers.status, "200");
    sheet.expect(
        "    one, with its credential",
        &of(
            &servers.body,
            &[
                "-r",
                "--arg",
                "id",
                &world.server2,
                "[.servers[] | select(.id == $id and .hasCredential == true)] | length",
            ],
        )?,
        "1",
    );
    sheet.expect(
        "  its rows are still in the database",
        &stores.rows(ERASER2)?,
        &world.rows_eraser2,
    );
    sheet.expect(
        "  and its sealed credential",
        &stores.sealed()?,
        &(world.sealed_before + 1).to_string(),
    );
    sheet.expect(
        "someone-else's thread is untouched",
        &stack.state_of(other, &world.else1)?,
        "done",
    );
    Ok(())
}

fn no_secret(stack: &Stack, sheet: &mut Sheet, seen: &str, secrets: &[String; 2]) -> Result<()> {
    sheet.say("== no secret is in an answer or in the log");
    let held = |text: &str| {
        if secrets.iter().any(|s| text.contains(s)) {
            "1"
        } else {
            "0"
        }
    };
    sheet.expect("no answer of this script held a token", held(seen), "0");
    let out = stack.docker.app(&["logs", "--no-color", &stack.service])?;
    let logs = [out.stdout, out.stderr].concat();
    let logs = String::from_utf8_lossy(&logs);
    let logs = logs.trim_end_matches('\n');
    sheet.expect("the orchestrator's log has none either", held(logs), "0");
    sheet.check(
        !logs.is_empty(),
        &format!(
            "  (the log was read: it has {} lines)",
            logs.split('\n').count()
        ),
        "  the log is empty, so the check above read nothing",
    );
    Ok(())
}

/// eraser-2's account is erased by the same procedure.
fn clean_up(stack: &Stack, sheet: &mut Sheet, seen: &mut String, world: &World) -> Result<()> {
    let (eraser2, other) = (&stack.eraser2, &stack.other);
    sheet.expect(
        "eraser-2 deletes their own account too (200)",
        &delete(stack, seen, eraser2, ERASER2, ERASER2)?.status,
        "200",
    );
    sheet.expect(
        "  and its thread is a 404",
        &thread_call(stack, seen, eraser2, "getThread", &world.files2)?.status,
        "404",
    );
    sheet.expect(
        "  and its link",
        &open_link(stack, seen, other, &world.token2)?,
        "404",
    );
    sheet.expect(
        "someone-else's thread is still there",
        &stack.state_of(other, &world.else1)?,
        "done",
    );
    thread_call(stack, seen, other, "deleteThread", &world.else1)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;

    /// A `docker` that finds a volume and an image, and whose database says 1.
    const DOCKER: &str = r#"case "$*" in
*' ps -q '*) echo c1 ;;
'inspect '*Mounts*) echo volume ;;
'inspect '*) echo image ;;
*psql*) echo 1 ;;
esac"#;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        let docker = ["sh", "-c", DOCKER, "docker"].map(str::to_string);
        run_with(&env, sheet, Docker::of(docker.to_vec()))
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let asked = Arc::new(AtomicUsize::new(0));
        let base = answering(move |_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"chat"},{"id":"coder-share"}]"#
            } else if path.ends_with("getMe") {
                // The eraser first, then somebody else.
                if asked.fetch_add(1, Ordering::SeqCst) == 0 {
                    r#"{"permissions":[{"permission":"account.delete"}]}"#
                } else {
                    r#"{"permissions":[]}"#
                }
            } else {
                r#"{"state":"done"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        assert!(
            sheet.lines.iter().any(|l| l
                == "FAIL someone-else (no account.delete) naming eraser's account is 403: expected '403', got '200'"),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("account e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }

    #[test]
    fn a_kept_until_date_is_a_date_or_absent() {
        assert!(absent_or_date("none"));
        assert!(absent_or_date("2027-01-01T00:00:00Z"));
        assert!(!absent_or_date("soon"));
    }
}
