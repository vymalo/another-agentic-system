//! The orchestrator against a kagent agent, over plain A2A 1.0 (dev/README.md, "kagent"): kagent is an
//! agent host like any other, added by its card URL. The scenario proves what works, records what does
//! not, and says what each costs. Two kagent lines, one scenario:
//!
//! `KAGENT_VERSION=1.x` (the default) is kagent 1.0.0-alpha8, which runs every agent on Agent
//! Substrate: a heavy cluster, weekly and on demand.
//!
//! ```text
//! cargo xtask cluster kagent-up
//! docker compose -f compose.yaml -f dev/compose.kagent.yaml --profile app up -d --build --wait postgres mock-oidc orchestrator
//! cargo xtask dev e2e kagent
//! ```
//!
//! `KAGENT_VERSION=0.10` is kagent v0.10.3, which runs an agent as a plain Deployment: a light cluster,
//! on every pull request that touches the A2A client.
//!
//! ```text
//! cargo xtask cluster kagent-up 0.10
//! KAGENT_AGENTS_FILE=./dev/kagent/agents-0.10.yaml docker compose -f compose.yaml -f dev/compose.kagent.yaml --profile app up -d --build --wait postgres mock-oidc orchestrator
//! KAGENT_VERSION=0.10 cargo xtask dev e2e kagent
//! ```
//!
//! Only the model is scripted: a WireMock in the cluster (dev/kagent/wiremock/mappings) that answers
//! "kagent says hello" to a first turn and "kagent says hello again" to a turn whose history holds the
//! first answer, and (1.x only) for `[mock:ask]` calls the runtime's `ask_user` tool.
//!
//! A `finding:` line records what the other side did, which is the point of the scenario, and fails
//! nothing by itself. The checks:
//! * KAGENT, directly (no orchestrator):
//!   * `finding: auth`: the card and a call with no bearer, and the card with a made-up one: kagent's
//!     default mode reads no credential (read in its source), so 200 is expected. A 401 or 403 is
//!     recorded just the same, and the orchestrator then needs a real token;
//!   * the card is an A2A 1.0 card, JSON-RPC first, its URL ending in the agent's endpoint
//!     (/agents/kagent/hello in 1.x, /api/a2a/kagent/hello in 0.10);
//!   * a SendMessage with NO contextId is answered by the scripted model, completed, and kagent assigns
//!     the contextId;
//!   * `finding: contextId`: a SendMessage with a contextId of the caller's own making (what the
//!     orchestrator used to send: its thread id) is accepted or refused; continuing the context kagent
//!     assigned works, and its history reaches the model (the control experiment);
//!   * 1.x only, `finding: hitl`: a request that makes the runtime call `ask_user` pauses the task as
//!     `input-required` with the question as the status message's text, with no extension activated;
//!     what its metadata holds, and what a plain-text answer on the paused task does, are recorded;
//! * THE ORCHESTRATOR, over AG-UI, as the web speaks it:
//!   * listAgents lists `kagent`, and its card was read (a description);
//!   * MESSAGE 1, which names NO contextId (ADR 0055: kagent 1.x refuses a context it did not assign,
//!     0.10 accepts it; the first message names none for both): the run stream starts and ends
//!     RUN_FINISHED (success), the thread ends `done`, the agent's message is the mock's, and the
//!     thread's binding adopted kagent's context, not the thread id;
//!   * MESSAGE 2 in the same thread, sent in that context: `done`, the answer is the second turn's, and,
//!     in 1.x, kagent holds ONE context with TWO tasks for the thread (ListTasks, read directly; a
//!     finding in 0.10);
//!   * the model mock matched every request, and every request was for `kagent-mock`;
//!   * 1.x only, HUMAN IN THE LOOP: the orchestrator does not activate kagent's extension
//!     (https://kagent.dev/extensions/hitl/v1: it knows no such URI), so it sees a status message whose
//!     TEXT is the question. The thread ends `blocked`, the run ends as an interrupt and the question is
//!     the agent's message. Then the person answers in words: the thread's next state is recorded, and
//!     only has to be a state the thread ends in, not a hang;
//!   * `note` lines say what the thread does not have, because the card lists none of the orchestrator's
//!     extensions: steps, streamed text, UI surfaces, release channels, thread tools.
//!
//! Variables (the defaults match dev/compose.kagent.yaml and the kind configuration of the version):
//! `KAGENT_VERSION` (1.x or 0.10: the ports, the endpoint path and the checks), `BASE_URL`
//! (http://127.0.0.1:${KAGENT_ORCH_PORT:-8097}, the orchestrator, with no edge), `KAGENT_URL`
//! (http://127.0.0.1:18083 for 1.x, :18093 for 0.10: kagent's controller, the A2A gateway),
//! `MOCK_MODEL_URL` (:18080 for 1.x, :18090 for 0.10), `AUTH_EMAIL` (dev@example.com), `KAGENT_NS` and
//! `KAGENT_AGENT` (kagent, hello), `TIMEOUT` (240, the seconds to wait for a thread to stop; in 1.x the
//! first message wakes an Actor), `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journal of the model mock after its direct probes.

use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result};

use super::rpc::{Arg, Reply, Rpc, auth_header, events_of};
use super::talk::{holds, or_none, outcome, said_logged, unmatched, why, with};
use super::{
    Env, Sheet, Stop, fetch, finished, head, jq, jqr, require_tools, reset_journal, run_message,
    uuid, wait_state,
};

const HITL: &str = "https://kagent.dev/extensions/hitl/v1";
const QUESTION: &str = "Which database should we use?";

/// One of the two kagent lines.
struct Line {
    name: &'static str,
    a2a_path: &'static str,
    kagent: &'static str,
    model: &'static str,
    up: &'static str,
    /// What the compose command needs in front of it.
    agents_file: &'static str,
}

const LINES: [Line; 2] = [
    Line {
        name: "1.x",
        a2a_path: "/agents",
        kagent: "http://127.0.0.1:18083",
        model: "http://127.0.0.1:18080",
        up: "cargo xtask cluster kagent-up",
        agents_file: "",
    },
    Line {
        name: "0.10",
        a2a_path: "/api/a2a",
        kagent: "http://127.0.0.1:18093",
        model: "http://127.0.0.1:18090",
        up: "cargo xtask cluster kagent-up 0.10",
        agents_file: "KAGENT_AGENTS_FILE=./dev/kagent/agents-0.10.yaml ",
    },
];

/// How long the orchestrator may take to be ready: this many tries, this far apart.
struct Patience {
    tries: u32,
    pause: Duration,
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let patience = Patience {
        tries: 60,
        pause: Duration::from_secs(2),
    };
    run_with(env, sheet, &patience)
}

fn run_with(env: &Env, sheet: &mut Sheet, patience: &Patience) -> Result<i32> {
    let version = env.or("KAGENT_VERSION", "1.x");
    let Some(line) = LINES.iter().find(|line| line.name == version) else {
        eprintln!("KAGENT_VERSION is 1.x or 0.10, not '{version}'");
        return Ok(2);
    };
    let body = body(env, sheet, line, patience);
    finished(sheet, body, &format!("kagent {version} e2e"))
}

struct Stack<'a> {
    line: &'a Line,
    rpc: Rpc,
    model: String,
    /// The agent's A2A endpoint.
    endpoint: String,
    timeout: u64,
}

/// What a call of the agent's endpoint answered.
struct Answer {
    code: String,
    body: String,
}

impl Answer {
    /// The task of a SendMessage answer (A2A 1.0 wraps it as `{task}`; both spellings are read).
    fn task(&self) -> Result<Task> {
        let (ok, task) = jq(&["-c", "(.result.task // .result) // {}"], &self.body)?;
        Ok(Task(if ok { task } else { "{}".into() }))
    }

    /// The JSON-RPC error, empty when there is none.
    fn error(&self) -> Result<String> {
        jqr(
            r#"if .error then "error \(.error.code): \(.error.message)" else empty end"#,
            &self.body,
        )
    }

    fn start(&self) -> String {
        head(&self.body, 300)
    }
}

struct Task(String);

impl Task {
    fn state(&self) -> Result<String> {
        jqr(
            r#"(.status.state // "") | tostring | ascii_downcase"#,
            &self.0,
        )
    }

    /// `completed` for A2A 1.0's TASK_STATE_COMPLETED and for a lower-case spelling, else the state.
    fn completed(&self) -> Result<String> {
        let state = self.state()?;
        Ok(if state.contains("completed") {
            "completed".into()
        } else {
            state
        })
    }

    fn text(&self) -> Result<String> {
        jqr(r#"[.. | objects | .text? | strings] | join(" ")"#, &self.0)
    }

    fn member(&self, name: &str) -> Result<String> {
        jqr(&format!(".{name} // empty"), &self.0)
    }
}

/// The params of a SendMessage; an empty context or task is not named.
fn message(text: &str, context: &str, task: &str) -> Result<String> {
    with(
        "null",
        &[
            ("id", &uuid()?),
            ("text", text),
            ("ctx", context),
            ("task", task),
        ],
        r#"{message: ({messageId: $id, role: "ROLE_USER", parts: [{text: $text}]}
      + (if $ctx == "" then {} else {contextId: $ctx} end) + (if $task == "" then {} else {taskId: $task} end))}"#,
    )
}

/// `curl <args>`: what it printed, and what it said on stderr.
fn curl(args: &[&str]) -> Result<(bool, String, String)> {
    let out = Command::new("curl")
        .args(args)
        .output()
        .context("run curl")?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    Ok((out.status.success(), text(&out.stdout), text(&out.stderr)))
}

/// The status of a GET, `000` when nothing answered.
fn get_status(url: &str, seconds: &str, more: &[&str]) -> Result<String> {
    let mut args = vec!["-s", "-o", "/dev/null", "-w", "%{http_code}"];
    args.extend(["--max-time", seconds]);
    args.extend(more);
    args.push(url);
    Ok(curl(&args)?.1)
}

fn finding(sheet: &mut Sheet, what: impl AsRef<str>) {
    sheet.say(format!("finding: {}", what.as_ref()));
}

fn note(sheet: &mut Sheet, what: impl AsRef<str>) {
    sheet.say(format!("note {}", what.as_ref()));
}

impl Stack<'_> {
    /// One JSON-RPC call to the agent's endpoint, with no bearer.
    fn call(&self, method: &str, params: &str) -> Result<Answer> {
        let body = jq(
            &[
                "-n",
                "--arg",
                "m",
                method,
                "--argjson",
                "p",
                params,
                r#"{jsonrpc: "2.0", id: "kagent-e2e", method: $m, params: $p}"#,
            ],
            "",
        )?
        .1;
        let (_, out, _) = curl(&[
            "-sS",
            "--max-time",
            "120",
            "-w",
            "\n%{http_code}",
            "-X",
            "POST",
            &self.endpoint,
            "-H",
            "content-type: application/json",
            "-H",
            "A2A-Version: 1.0",
            "--data-binary",
            &body,
        ])?;
        let (body, code) = out.rsplit_once('\n').unwrap_or_default();
        Ok(Answer {
            code: code.into(),
            body: body.into(),
        })
    }

    fn send(&self, text: &str, context: &str, task: &str) -> Result<Answer> {
        self.call("SendMessage", &message(text, context, task)?)
    }

    /// One message to `kagent` through the orchestrator, its run read to the end.
    fn say(&self, thread: &str, text: &str) -> Result<(String, Reply)> {
        let (code, mut reply) = run_message(&self.rpc, "kagent", thread, text, "{}", self.timeout)?;
        if code == "200" {
            reply.body = self.rpc.run_to_end(thread, &reply.body, self.timeout)?;
        }
        Ok((code, reply))
    }

    fn state(&self, thread: &str) -> Result<String> {
        wait_state(&self.rpc, thread, Duration::from_secs(2), self.timeout)
    }

    /// The context the thread is bound to, empty when it has none.
    fn bound(&self, thread: &str) -> Result<String> {
        jqr(
            ".binding.contextId // empty",
            &self.rpc.export_or(thread, "{}")?,
        )
    }

    /// What the thread says about a failure: its stream, then its log.
    fn why(&self, sheet: &mut Sheet, thread: &str, log: &str) -> Result<()> {
        why(sheet, log)?;
        let export = self.rpc.export_or(thread, "{}")?;
        let lines = jqr(
            r#".events[]? | select(.kind | test("error|status|failed|delivery")) | "     log: \(.kind) \(.data | tostring | .[0:240])""#,
            &export,
        )?;
        for line in lines.lines().take(12) {
            sheet.say(line);
        }
        Ok(())
    }
}

fn post_failed(code: &str, reply: &Reply) -> String {
    format!(
        "answered HTTP {}: {} {}",
        or_none(code, "none"),
        head(&reply.error, 300),
        head(&reply.body, 300)
    )
}

fn body(env: &Env, sheet: &mut Sheet, line: &Line, patience: &Patience) -> Result<()> {
    let orch = format!("http://127.0.0.1:{}", env.or("KAGENT_ORCH_PORT", "8097"));
    let base = env.url("BASE_URL", &orch);
    let kagent = env.url("KAGENT_URL", line.kagent);
    let header = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
    let stack = Stack {
        line,
        rpc: Rpc::new(env, &base, header)?,
        model: env.url("MOCK_MODEL_URL", line.model),
        endpoint: format!(
            "{kagent}{}/{}/{}",
            line.a2a_path,
            env.or("KAGENT_NS", "kagent"),
            env.or("KAGENT_AGENT", "hello")
        ),
        timeout: env.seconds("TIMEOUT", 240)?,
    };
    require_tools(&["curl", "jq"])?;
    let card = what_is_up(&stack, &base, patience)?;

    sheet.say("== kagent, directly: what the other side does");
    the_card(&stack, sheet, &card)?;
    if !direct(&stack, sheet)? {
        return Ok(());
    }
    if line.name == "1.x" {
        paused(&stack, sheet)?;
    }
    reset_journal(&stack.model)?;

    if !listed(&stack, sheet)? {
        return Ok(());
    }
    let marker = format!("kagent-e2e-{}", head(&uuid()?, 8));
    let thread = uuid()?;
    let Some(bound) = first_message(&stack, sheet, &thread, &marker)? else {
        return Ok(());
    };
    second_message(&stack, sheet, &thread, &marker, &bound)?;
    if line.name == "1.x" {
        human_in_the_loop(&stack, sheet, &marker, &card)?;
    } else {
        note(
            sheet,
            format!(
                "no human-in-the-loop check against kagent {}: the runtime of 0.10 is not scripted to call ask_user (dev/kagent/wiremock), the 1.x scenario has it",
                line.name
            ),
        );
    }
    sheet.say("== the model mock");
    sheet.expect(
        "the model mock matched every request",
        &unmatched(&stack.model)?,
        "0",
    );
    Ok(())
}

/// The orchestrator, the agent and the model mock answer, else exit 2; the agent's card.
fn what_is_up(stack: &Stack, base: &str, patience: &Patience) -> Result<String> {
    let line = stack.line;
    let mut ready = false;
    for _ in 0..patience.tries {
        if get_status(&format!("{base}/readyz"), "5", &[])? == "200" {
            ready = true;
            break;
        }
        std::thread::sleep(patience.pause);
    }
    if !ready {
        eprintln!("the orchestrator does not answer at {base}/readyz: start it with");
        eprintln!(
            "  {}docker compose -f compose.yaml -f dev/compose.kagent.yaml --profile app up -d --build --wait postgres mock-oidc orchestrator",
            line.agents_file
        );
        return Err(Stop(2).into());
    }
    let url = card_url(stack);
    let (ok, card, said) = curl(&["-fsS", "--max-time", "10", &url])?;
    if !ok {
        eprintln!(
            "kagent does not serve the card at {url}: {}; is the cluster up ({})?",
            head(said.trim_end(), 300),
            line.up
        );
        return Err(Stop(2).into());
    }
    let health = format!("{}/__admin/health", stack.model);
    if !curl(&["-fsS", "--max-time", "10", &health])?.0 {
        eprintln!(
            "the model mock does not answer at {health} ({} makes it)",
            line.up
        );
        return Err(Stop(2).into());
    }
    Ok(card)
}

fn card_url(stack: &Stack) -> String {
    format!("{}/.well-known/agent-card.json", stack.endpoint)
}

fn the_card(stack: &Stack, sheet: &mut Sheet, card: &str) -> Result<()> {
    let url = card_url(stack);
    let none = get_status(&url, "10", &[])?;
    let made_up = get_status(
        &url,
        "10",
        &["-H", "Authorization: Bearer not-a-credential"],
    )?;
    finding(
        sheet,
        format!(
            "auth: GET the card with no bearer answers HTTP {none}, with a made-up bearer HTTP {made_up}"
        ),
    );
    sheet.check(
        ["200", "401", "403"].contains(&none.as_str()),
        &format!("the card answers 200, 401 or 403 with no bearer (HTTP {none}), nothing else"),
        &format!("the card answers HTTP {none} with no bearer: neither the open answer (200) nor a refusal (401, 403)"),
    );
    sheet.expect(
        "the card's first interface is JSON-RPC (A2A 1.0: supportedInterfaces)",
        &jqr(r#".supportedInterfaces[0].protocolBinding // "none""#, card)?,
        "JSONRPC",
    );
    // The URL may end in a slash or not (kagent 0.10.3 says `.../api/a2a/kagent/hello/`, 1.x without):
    // both are the same endpoint (read in CI 2026-10-07).
    let at = jqr(r#".supportedInterfaces[0].url // """#, card)?;
    let path = &stack.endpoint[stack.endpoint.rfind(stack.line.a2a_path).unwrap_or(0)..];
    sheet.check(
        at.strip_suffix('/').unwrap_or(&at).ends_with(path),
        &format!("its URL is the agent's endpoint, ...{path} (with or without a trailing slash)"),
        &format!("its URL is '{at}', want ...{path}, with or without a trailing slash"),
    );
    sheet.say(format!(
        "the card: name '{}', versions {}, extensions {}",
        jqr(r#".name // """#, card)?,
        jqr("[.supportedInterfaces[].protocolVersion] | tojson", card)?,
        extensions(card)?
    ));
    Ok(())
}

fn extensions(card: &str) -> Result<String> {
    jqr("[.capabilities.extensions[]?.uri] | tojson", card)
}

/// A conversation kagent starts itself, one in a context the caller made up, and the control: whether
/// the rest of the scenario can run.
fn direct(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let answer = stack.send("Say hello (direct probe)", "", "")?;
    let code = &answer.code;
    finding(
        sheet,
        format!("auth: a SendMessage with no bearer answers HTTP {code}"),
    );
    if code == "401" || code == "403" {
        finding(
            sheet,
            "auth: kagent refuses a call with no credential: the orchestrator's agent token (tokenEnv) must be one kagent accepts, and the rest of this scenario cannot run with the dummy of compose",
        );
        sheet.bad(&format!("kagent answered HTTP {code} to a call with no bearer: the scenario's orchestrator sends a dummy token and cannot get through"));
        return Ok(false);
    }
    let task = answer.task()?;
    sheet.expect(
        "SendMessage with no contextId: completed",
        &task.completed()?,
        "completed",
    );
    let hello = task.text()?.contains("kagent says hello");
    sheet.check(
        hello,
        "the scripted model's answer is the task's text (the agent's runtime, the gateway and the model all work)",
        &format!("the task's text has no 'kagent says hello': {}", answer.start()),
    );
    if !hello {
        return Ok(false);
    }
    let assigned = task.member("contextId")?;
    sheet.check(
        !assigned.is_empty(),
        &format!("kagent assigned a contextId: {assigned}"),
        &format!("the task has no contextId: {}", answer.start()),
    );
    if assigned.is_empty() {
        return Ok(false);
    }

    // The orchestrator's thread id was such a context.
    let mine = uuid()?;
    let answer = stack.send("Say hello (own context)", &mine, "")?;
    let code = &answer.code;
    let error = answer.error()?;
    let theirs = answer.task()?.member("contextId")?;
    finding(
        sheet,
        if !error.is_empty() {
            format!(
                "contextId: kagent REFUSES a contextId it did not assign (HTTP {code}, {error}): a client that makes its own context ids, as the orchestrator used to (its thread id), cannot start a conversation; since ADR 0055 the orchestrator's first message names none"
            )
        } else if !theirs.is_empty() {
            format!(
                "contextId: kagent ACCEPTS a contextId the caller made up and answers in context {theirs} (the caller's own: {mine})"
            )
        } else {
            format!(
                "contextId: kagent answered HTTP {code} with neither a task nor an error to a made-up contextId: {}",
                answer.start()
            )
        },
    );

    let answer = stack.send("And once more (direct probe)", &assigned, "")?;
    let task = answer.task()?;
    sheet.expect(
        "SendMessage in the context kagent assigned: completed",
        &task.completed()?,
        "completed",
    );
    sheet.check(
        task.text()?.contains("kagent says hello again"),
        "the second turn's history reached the model: the answer is the 'again' script",
        &format!(
            "the second direct turn was not answered by the 'again' script: {}",
            answer.start()
        ),
    );
    sheet.expect("the same contextId", &task.member("contextId")?, &assigned);
    Ok(true)
}

/// A paused task, as a client that did not activate kagent's HITL extension sees it: the docs say the
/// status message's TEXT is the question whether or not the extension is active, and that its metadata
/// (the structured request) belongs to the extension.
fn paused(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let answer = stack.send(
        "[mock:ask] Which database should we use for storage? (direct probe)",
        "",
        "",
    )?;
    let task = answer.task()?;
    let state = task.state()?;
    sheet.check(
        state
            .find("input")
            .is_some_and(|at| state[at..].contains("required")),
        "a request that makes the runtime call ask_user pauses the task as input-required",
        &format!(
            "the ask_user request ended '{state}' (HTTP {}), want input-required: {}",
            answer.code,
            answer.start()
        ),
    );
    let asked = jqr(
        r#"[.status.message // empty | .. | objects | .text? | strings] | join(" ")"#,
        &task.0,
    )?;
    sheet.check(
        asked.contains(QUESTION),
        "the status message's text is the question, with no extension activated",
        &format!(
            "the status message's text is not the question: {}",
            head(&jqr(".status | tojson", &task.0)?, 300)
        ),
    );
    finding(
        sheet,
        format!(
            "hitl: the pause's status message metadata, with no extension activated: {}",
            jqr(
                "[.status.message.metadata // {} | keys[]] | tojson",
                &task.0
            )?
        ),
    );
    let (id, context) = (task.member("id")?, task.member("contextId")?);
    if !id.is_empty() && !context.is_empty() {
        // What the orchestrator does when the person answers: words, on the same task and context.
        let answer = stack.send("PostgreSQL (direct probe)", &context, &id)?;
        let mut after = answer.error()?;
        if after.is_empty() {
            after = format!("task state {}", answer.task()?.state()?);
        }
        finding(
            sheet,
            format!(
                "hitl: a plain-text answer on the paused task answers HTTP {}, {after}",
                answer.code
            ),
        );
    }
    Ok(())
}

/// Whether listAgents lists the agent.
fn listed(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    sheet.say("== the orchestrator lists the agent");
    let reply = stack.rpc.call("listAgents", &[])?;
    if !reply.ok() {
        sheet.bad(&format!(
            "listAgents: {} {}",
            head(&reply.error, 300),
            reply.body
        ));
        return Ok(false);
    }
    let ids = listed_ids(&reply.body)?;
    let there = ids.split(' ').any(|id| id == "kagent");
    sheet.check(
        there,
        &format!("listAgents lists kagent (all: {ids})"),
        &format!("listAgents does not list kagent (it lists: {ids})"),
    );
    if !there {
        return Ok(false);
    }
    let description = jqr(
        r#".[] | select(.id == "kagent") | .description // empty"#,
        &reply.body,
    )?;
    sheet.check(
        !description.is_empty(),
        &format!("the card was read by the orchestrator: \"{description}\""),
        "kagent has no description in listAgents: its card could not be read by the orchestrator (is kagent-control-plane:30083 reachable from its container: docker network kind?)",
    );
    Ok(true)
}

fn listed_ids(agents: &str) -> Result<String> {
    jqr(r#"[.[].id] | join(" ")"#, agents)
}

/// Message 1: the context the thread is bound to after it, `None` when the scenario ends there.
fn first_message(
    stack: &Stack,
    sheet: &mut Sheet,
    thread: &str,
    marker: &str,
) -> Result<Option<String>> {
    sheet.say("== message 1: kagent answers through the orchestrator");
    sheet.say(format!("thread {thread} (kagent), marker {marker}"));
    let (code, reply) = stack.say(thread, &format!("Say hello ({marker})"))?;
    if code != "200" {
        sheet.bad(&format!("runAgent kagent {}", post_failed(&code, &reply)));
        return Ok(None);
    }
    let run = events_of(&reply.body)?;
    let state = stack.state(thread)?;
    let log = stack.rpc.log_of(thread)?;
    let said = said_logged(&log)?;
    sheet.say(format!("kagent said: {}", or_none(&said, "<nothing>")));
    let ended = outcome(&run)?;
    if state != "done" {
        sheet.say("     what the thread says about it:");
        stack.why(sheet, thread, &log)?;
        sheet.bad(&format!("the thread ended '{state}' (want done) and the run ended '{ended}': the first message names no contextId (ADR 0055), so kagent has nothing to refuse; see what the thread says above"));
        return Ok(None);
    }
    sheet.expect(
        "the run stream starts (RUN_STARTED)",
        &jq(
            &[
                "-rs",
                r#"[.[] | select(.type == "RUN_STARTED")] | length > 0"#,
            ],
            &run,
        )?
        .1,
        "true",
    );
    sheet.expect(
        "the run stream ends with RUN_FINISHED (success)",
        &ended,
        "success",
    );
    sheet.expect(
        "the thread ended done (kagent answered, it did not wait)",
        &state,
        "done",
    );
    sheet.check(
        said.contains("kagent says hello"),
        "the agent's message is the model's answer, 'kagent says hello'",
        &format!(
            "the agent's message is '{}', want 'kagent says hello'",
            or_none(&said, "nothing")
        ),
    );

    sheet.say("== the AG-UI stream and the log");
    let export = stack.rpc.export_or(thread, "{}")?;
    note(
        sheet,
        format!(
            "the log's event kinds: {}",
            jqr(r#"[.events[]?.kind] | unique | join(" ")"#, &export)?
        ),
    );
    sheet.expect(
        "the log holds the agent's message",
        &jqr(
            r#"[.events[]? | select(.kind == "agent_message")] | length > 0"#,
            &export,
        )?,
        "true",
    );
    let bound = jqr(".binding.contextId // empty", &export)?;
    sheet.check(
        !bound.is_empty() && bound != thread,
        &format!("the thread's binding adopted the context kagent assigned ({bound}), not the thread id"),
        &format!(
            "the thread's binding has context '{}': want kagent's own, not the thread id {thread} (ADR 0055)",
            or_none(&bound, "none")
        ),
    );
    note(
        sheet,
        format!(
            "the stream's frame types: {}",
            jqr(r#"[.[].type] | unique | join(" ")"#, &log)?
        ),
    );
    note(
        sheet,
        format!(
            "steps in the thread: {} (steps/v1 is an adam extension: kagent's card lists none, so its tool calls, if it made any, are not steps)",
            jqr(
                r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.step")] | length"#,
                &log
            )?
        ),
    );
    let caps = stack
        .rpc
        .call("getAgentCapabilities", &[Arg::Text("agentId", "kagent")])?;
    note(
        sheet,
        format!(
            "what the orchestrator says kagent can do beyond plain A2A (capabilities.custom): {}",
            jqr(
                "(.custom // {}) | keys | tojson",
                if caps.ok() { &caps.body } else { "{}" }
            )?
        ),
    );
    Ok(Some(bound))
}

/// kagent's own view: the tasks whose messages carry the marker, as a JSON array.
fn tasks_with(answer: &Answer, marker: &str) -> Result<String> {
    let (ok, tasks) = jq(
        &[
            "-c",
            "--arg",
            "m",
            marker,
            r#"[((.result.tasks // .result // []) | if type == "array" then . else [] end)[]
  | select(tostring | contains($m))]"#,
        ],
        &answer.body,
    )?;
    Ok(if ok && !tasks.is_empty() {
        tasks
    } else {
        "[]".into()
    })
}

fn second_message(
    stack: &Stack,
    sheet: &mut Sheet,
    thread: &str,
    marker: &str,
    bound: &str,
) -> Result<()> {
    sheet.say("== message 2 in the same thread: kagent continues its conversation");
    let (code, reply) = stack.say(thread, &format!("And once more ({marker})"))?;
    if code != "200" {
        sheet.bad(&format!("the second POST {}", post_failed(&code, &reply)));
    }
    let state = stack.state(thread)?;
    let said = said_logged(&stack.rpc.log_of(thread)?)?;
    sheet.say(format!(
        "kagent said (the whole thread): {}",
        or_none(&said, "<nothing>")
    ));
    sheet.expect(
        "the second run ends with RUN_FINISHED (success)",
        &outcome(&events_of(&reply.body)?)?,
        "success",
    );
    sheet.expect("the thread ended done again", &state, "done");
    sheet.check(
        said.contains("kagent says hello again"),
        "the second answer is the 'again' script's: the history of the first reached the model",
        &format!(
            "the thread's words do not have 'kagent says hello again': {}",
            or_none(&said, "nothing")
        ),
    );

    // A task of a list has no history unless `historyLength` asks for it, and the marker is in the
    // message the person sent.
    let answer = stack.call("ListTasks", r#"{"historyLength": 50, "pageSize": 100}"#)?;
    let code = &answer.code;
    let tasks = tasks_with(&answer, marker)?;
    let count = jqr("length", &tasks)?;
    let contexts = jqr("[.[].contextId] | unique | length", &tasks)?;
    sheet.expect(
        "the binding still holds the context of the first message after the second (one context for the thread)",
        &stack.bound(thread)?,
        bound,
    );
    if stack.line.name == "1.x" {
        sheet.expect(
            &format!("kagent holds two tasks for the thread (ListTasks, HTTP {code})"),
            &count,
            "2",
        );
        sheet.expect("... in ONE context of its own", &contexts, "1");
        sheet.expect(
            "... which is the context the binding adopted",
            &jqr("[.[].contextId] | first // empty", &tasks)?,
            bound,
        );
    } else {
        // ListTasks of kagent 0.10 on the v1 wire is not known to work: recorded, not asserted.
        finding(
            sheet,
            format!(
                "listTasks: kagent {} answered HTTP {code} to ListTasks with {count} tasks of the thread, in {contexts} context(s)",
                stack.line.name
            ),
        );
    }
    the_model(stack, sheet)
}

/// The model's journal: the requests of both messages, oldest first.
fn the_model(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let (ok, requests) = jq(
        &[
            "-c",
            r#"[.requests | reverse | .[].request | select(.url | test("chat/completions")) | .body | fromjson?]"#,
        ],
        &fetch(&format!("{}/__admin/requests", stack.model))?,
    )?;
    let requests = if ok && !requests.is_empty() {
        requests
    } else {
        "[]".into()
    };
    sheet.expect(
        "every model request was for the model of the ModelConfig, kagent-mock",
        &jqr(
            r#"[.[] | select(.model != "kagent-mock")] | length"#,
            &requests,
        )?,
        "0",
    );
    // The first answer must be in the second request's history, in whatever role: kagent 0.10.3's Go
    // runtime sends the model's own earlier TEXT as a `user` message (go/adk/pkg/models/openai_adk.go,
    // genaiContentsToOpenAIMessages; read 2026-10-07 at the tag v0.10.3, first CI run). That is
    // kagent's, not the orchestrator's: the direct second turn does the same.
    let history = |role: &str| {
        jqr(
            &format!(
                r#"[.[] | select([.messages[] | select({role}) | (.content // "" | if type == "string" then . else tostring end)] | any(contains("kagent says hello")))] | length > 0"#
            ),
            &requests,
        )
    };
    sheet.expect(
        "the second message's request has the first answer in its history (as any role but the system's)",
        &history(r#".role != "system""#)?,
        "true",
    );
    finding(
        sheet,
        format!(
            "history: the first answer reached the model as an assistant message: {}; as a user message: {}",
            history(r#".role == "assistant""#)?,
            history(r#".role == "user""#)?
        ),
    );
    note(
        sheet,
        format!(
            "kagent's runtime called the model {} times for the two messages, stream={}, tools offered: {}",
            jqr("length", &requests)?,
            jqr(
                r#"[.[].stream // false | tostring] | unique | join(",")"#,
                &requests
            )?,
            jqr("[.[0].tools[]?.function.name] | tojson", &requests)?
        ),
    );
    Ok(())
}

fn human_in_the_loop(stack: &Stack, sheet: &mut Sheet, marker: &str, card: &str) -> Result<()> {
    sheet.say("== human in the loop: a paused task");
    let thread = uuid()?;
    sheet.say(format!("thread {thread} (kagent)"));
    let (code, reply) = stack.say(
        &thread,
        &format!("[mock:ask] Which database should we use for storage? ({marker})"),
    )?;
    if code != "200" {
        sheet.bad(&format!("the HITL POST {}", post_failed(&code, &reply)));
    }
    let state = stack.state(&thread)?;
    let said = said_logged(&stack.rpc.log_of(&thread)?)?;
    sheet.say(format!("kagent said: {}", or_none(&said, "<nothing>")));
    sheet.expect(
        "the run ends as an interrupt (the agent waits for the person)",
        &outcome(&events_of(&reply.body)?)?,
        "interrupt",
    );
    sheet.expect(
        "the thread ended blocked (an A2A input-required)",
        &state,
        "blocked",
    );
    sheet.check(
        said.contains(QUESTION),
        "the question is the agent's message: a client that did not activate kagent's HITL extension gets its text",
        &format!(
            "the agent's message is '{}', want the question '{QUESTION}'",
            or_none(&said, "nothing")
        ),
    );
    let advertised = holds(
        card,
        &[("uri", HITL)],
        "[.capabilities.extensions[]?.uri] | any(contains($uri))",
    )?;
    note(
        sheet,
        if advertised {
            format!(
                "the card lists {HITL}; the orchestrator knows no such URI, so it never activates it (A2A-Extensions) and sends no structured answer"
            )
        } else {
            format!(
                "the card does not list {HITL}: the runtime pauses without advertising the extension"
            )
        },
    );
    if state != "blocked" {
        return Ok(());
    }
    // The person replies in words, on the same task, where kagent's adapter wants a structured
    // `ask_user_response`.
    let (code, reply) = stack.say(&thread, &format!("PostgreSQL ({marker})"))?;
    let state = stack.state(&thread)?;
    let log = stack.rpc.log_of(&thread)?;
    let said = said_logged(&log)?;
    let after = said.rsplit(QUESTION).next().unwrap_or_default();
    finding(
        sheet,
        format!(
            "hitl: the person's answer in words (HTTP {code}) ends the thread {state}, the run {}; the thread's words after it: {}",
            outcome(&events_of(&reply.body)?)?,
            head(after, 300)
        ),
    );
    sheet.check(
        ["done", "blocked", "failed", "cancelled"].contains(&state.as_str()),
        &format!("the thread ends in a state ({state}), it does not hang"),
        &format!(
            "the thread did not end after the person's answer (state '{state}' after {}s)",
            stack.timeout
        ),
    );
    if state != "done" {
        stack.why(sheet, &thread, &log)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::answering;
    use super::*;

    const IMPATIENT: Patience = Patience {
        tries: 1,
        pause: Duration::ZERO,
    };

    fn scenario(base: &str, version: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
            ("KAGENT_VERSION", version),
            ("BASE_URL", base),
            ("KAGENT_URL", base),
            ("MOCK_MODEL_URL", base),
        ]);
        run_with(&env, sheet, &IMPATIENT)
    }

    /// A stack whose agent answers a direct message with `task`, and whose threads all fail.
    fn stack(task: &'static str) -> Result<String> {
        answering(move |_, path| {
            let body = match path {
                p if p.ends_with("agent-card.json") => {
                    r#"{"name":"hello","supportedInterfaces":[{"url":"http://k/api/a2a/kagent/hello/","protocolBinding":"JSONRPC","protocolVersion":"1.0"}]}"#
                }
                "/api/a2a/kagent/hello" | "/agents/kagent/hello" => task,
                p if p.ends_with("listAgents") => r#"[{"id":"kagent","description":"d"}]"#,
                p if p.ends_with("runAgent") => {
                    r#"[{"kind":"event","event":{"type":"RUN_FINISHED"}}]"#
                }
                _ => r#"{"state":"failed"}"#,
            };
            (200, body.to_string())
        })
    }

    #[test]
    fn a_thread_that_fails_ends_the_scenario_with_1() -> Result<()> {
        let base = stack(
            r#"{"result":{"task":{"id":"t","contextId":"c","status":{"state":"TASK_STATE_COMPLETED"},"artifacts":[{"parts":[{"text":"kagent says hello"}]}]}}}"#,
        )?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, "0.10", &mut sheet)?, 1);
        for line in [
            "ok   its URL is the agent's endpoint, .../api/a2a/kagent/hello (with or without a trailing slash)",
            "ok   SendMessage with no contextId: completed",
            "ok   kagent assigned a contextId: c",
            "ok   listAgents lists kagent (all: kagent)",
            "kagent 0.10 e2e FAILED",
        ] {
            assert!(
                sheet.lines.iter().any(|l| l == line),
                "{line}: {:?}",
                sheet.lines
            );
        }
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL the thread ended 'failed' (want done)"))
        );
        Ok(())
    }

    #[test]
    fn an_agent_that_says_nothing_is_not_asked_through_the_orchestrator() -> Result<()> {
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&stack("{}")?, "1.x", &mut sheet)?, 1);
        assert!(!sheet.lines.iter().any(|l| l.contains("listAgents")));
        Ok(())
    }

    #[test]
    fn another_version_and_a_stack_that_is_not_up_end_with_2() -> Result<()> {
        let nobody = "http://127.0.0.1:1";
        assert_eq!(scenario(nobody, "2.0", &mut Sheet::new())?, 2);
        assert_eq!(scenario(nobody, "1.x", &mut Sheet::new())?, 2);
        Ok(())
    }

    #[test]
    fn a_message_names_only_the_context_and_task_it_has() -> Result<()> {
        let named = |params: &str| {
            jqr(
                r#".message | [.contextId // "-", .taskId // "-"] | join(" ")"#,
                params,
            )
        };
        assert_eq!(named(&message("x", "", "")?)?, "- -");
        assert_eq!(named(&message("x", "c", "t")?)?, "c t");
        Ok(())
    }
}
