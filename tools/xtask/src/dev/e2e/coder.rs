//! The default agent: one chat message becomes a pull request.
//!
//!     cargo xtask dev e2e coder                  # the coder lists the branches over MCP, writes hello.txt, opens the pull request
//!     GITHUB_AUTH=app cargo xtask dev e2e coder  # the stack runs the coder as a GitHub App (-f dev/compose.github-app.yaml)
//!
//! It speaks AG-UI as the UI does (docs/api/agui.md): one `runAgent` of the default agent (the first
//! entry of dev/agents.yaml) whose message names the seeded repository, then the whole chain is
//! checked. Before the task it puts an empty commit naming the thread on main of the sandbox: the
//! change is always the same and git dates have one-second resolution, so without it two runs in the
//! same second would push the very same commit, which is watched by the first job that pushed it. The
//! checks:
//! * the default agent is `adam`; the run ends RUN_FINISHED (success) and the thread `done` in TIMEOUT;
//! * the thread's frames carry the `checks`, `branch` and `pull_request` artifacts. The coder emits
//!   `checks` twice (adam-rs ae540e9): from `run_checks`, then bound to the pushed commit; the LAST one
//!   passed on exactly that commit, with a 40-hex tree;
//! * the gate is `ci+agent_checks` (ADR 0017, ADR 0018): an `agent_checks` card that passed on the
//!   pushed commit, and exactly one `vymalo.ci` card, `mock-ci/build`, `success`, for it. When this
//!   fails, the last lines of the orchestrator's and mock-ci's logs are printed;
//! * `cargo xtask dev export-thread` saves the thread: a version 1 `thread-export` with the pushed
//!   commit, the checks passed on it, and a log;
//! * the work is a tree of steps (steps/v1, docs/api/agui/steps/nested-steps.md): the coder's calls are
//!   `vymalo.step` activities labelled with each tool's title (adam-rs ADR 0027), their start carries
//!   the `input` the script sent and their end an `output` that is no error (adam-rs d56dd94); there is
//!   no step `Hand to OpenCode` (adam-rs 7418467); the log keeps at most 6 `agent_step` of any step;
//! * the answer is shown as it is written (text-stream/v1, docs/api/agui/words/live-text.md): a live
//!   message opens, grows in at least two deltas from offset 0, and the log's final message completes
//!   the SAME message id; a replay reads it once, plain; no artifact is named `reply`;
//! * mock-github saw exactly one POST /repos/local/sandbox/pulls, head = the branch, base = main;
//! * the coder reads GitHub through the GitHub MCP server, here `mock-github-mcp`. Its journal is not
//!   reset (the coder connected when it started, with a placeholder bearer): it holds an `initialize`
//!   and a `tools/list`, this run added exactly one `tools/call` of `list_branches`, the model was given
//!   its answer, and every call of this run carries the coder's own credentials (adam-rs ADR 0017, D4);
//! * the coder's GitHub credential (`GITHUB_AUTH`): `token`: every call to `/repos/...` carried
//!   `MOCK_GITHUB_TOKEN`; `app`: it traded a signed JWT for an installation token and every call carried
//!   that one. With `EXPECT_INSTALLATION_LOOKUP=1` (the first run after the coder started: it keeps what
//!   it found) the journal holds an installation lookup, with a JWT, for the owners on the list only;
//! * mock-openai matched every request and saw no model but mock-coder;
//! * git-server has the branch, and hello.txt on it is `hello`.
//!
//! The model is the script vendored in dev/coder/wiremock/mock-openai (dev/coder/UPSTREAM).
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (dev@example.com),
//! `MOCK_GITHUB_URL` (http://127.0.0.1:${MOCK_GITHUB_PORT:-8092}), `MOCK_GITHUB_MCP_URL`
//! (http://127.0.0.1:${MOCK_GITHUB_MCP_PORT:-8085}, its admin API), `MOCK_OPENAI_URL`
//! (http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}), `GIT_SERVER_URL`
//! (http://127.0.0.1:${GIT_SERVER_PORT:-8093}, from the host), `TIMEOUT` (300, the seconds to wait for
//! the thread to end), `GITHUB_AUTH` (token, or app), `EXPECT_INSTALLATION_LOOKUP`, `MOCK_GITHUB_TOKEN`
//! (dev-github-token), `RPC_TIMEOUT`. It needs git.

use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

use super::docker::Docker;
use super::rpc::{Arg, Reply, Rpc, auth_header, events_of};
use super::talk::{or_none, outcome, unmatched, with};
use super::{
    Env, Sheet, Stop, empty_journal, fetch, finished, head, jq, jq_or, jqr, run_message, uuid,
    wait_stopped,
};
use crate::util::TempDir;

const REPO: &str = "local/sandbox";
/// The address the coder, inside the compose network, uses for the repository.
const REPO_URL: &str = "http://git-server:8080/local/sandbox.git";
/// The bearer of the listing at the coder's start, which no call carries.
const LISTING: &str = "Bearer ghs_adam_listing_only";
const INSTALLATION: &str = "Bearer ghs_mockinstallationtoken";
const STEPS: &str =
    r#"def steps: .[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.step"); "#;
/// How a client keeps a message: a live delta continues from its offset (UTF-16 code units; the mock's
/// words are ASCII, so they are jq's string positions), any other delta is appended.
const READING: &str = r#"reduce (.[] | select(.type == "TEXT_MESSAGE_CONTENT" and .messageId == $id)) as $c ("";
  (if $c.metadata["vymalo.live"].offset != null then .[0:$c.metadata["vymalo.live"].offset] else . end) + $c.delta)"#;

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let xtask = std::env::current_exe().context("find xtask")?;
    let export = [&xtask.display().to_string(), "dev", "export-thread"];
    let tools = Tools {
        docker: Docker::of(vec!["docker".into()]),
        export: export.map(String::from).to_vec(),
    };
    run_with(env, sheet, &tools)
}

/// The programs beside curl, jq and git.
struct Tools {
    docker: Docker,
    /// `cargo xtask dev export-thread`.
    export: Vec<String>,
}

fn run_with(env: &Env, sheet: &mut Sheet, tools: &Tools) -> Result<i32> {
    let body = body(env, sheet, tools);
    finished(sheet, body, "coder e2e")
}

/// The coder's GitHub credential, as the stack was started with it.
enum Credential {
    Token(String),
    App { lookup: bool },
}

impl Credential {
    /// The bearer of a call, and whether it is all of it.
    fn bearer(&self) -> (String, bool) {
        match self {
            Self::Token(token) => (format!("Bearer {token}"), true),
            Self::App { .. } => (INSTALLATION.into(), false),
        }
    }
}

struct Stack<'a> {
    rpc: Rpc,
    base: String,
    email: String,
    github: String,
    github_mcp: String,
    openai: String,
    git: String,
    timeout: u64,
    tools: &'a Tools,
}

/// `curl -s -X POST <url>` with a JSON body: what came.
fn asked(url: &str, body: &str) -> Result<String> {
    let out = Command::new("curl")
        .args(["-s", "--max-time", "30", "-X", "POST", url])
        .args(["-H", "Content-Type: application/json", "-d", body])
        .output()
        .context("run curl")?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn git(args: &[&str]) -> Result<Output> {
    Command::new("git")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .context("run git")
}

/// `n >= 1` of a count that may be `?`.
fn some(count: &str) -> bool {
    count.parse::<u64>().is_ok_and(|n| n >= 1)
}

impl Stack<'_> {
    fn repository(&self) -> String {
        format!("{}/{REPO}.git", self.git)
    }

    /// The requests mock-github's journal holds for `pattern` (WireMock's request pattern).
    fn github_calls(&self, pattern: &str) -> Result<String> {
        asked(&format!("{}/__admin/requests/find", self.github), pattern)
    }

    /// The requests mock-github-mcp saw with that JSON-RPC method (and tool name); `?` when it does
    /// not say. Its journal is kept, so what a run added is a difference.
    fn mcp_count(&self, method: &str, tool: Option<&str>) -> Result<String> {
        let path = |expression: &str, value: &str| {
            format!(r#"{{"matchesJsonPath":{{"expression":"{expression}","equalTo":"{value}"}}}}"#)
        };
        let mut patterns = vec![path("$.method", method)];
        patterns.extend(tool.map(|tool| path("$.params.name", tool)));
        let answer = asked(
            &format!("{}/__admin/requests/count", self.github_mcp),
            &format!(
                r#"{{"method":"POST","urlPath":"/mcp","bodyPatterns":[{}]}}"#,
                patterns.join(",")
            ),
        )?;
        jq_or(".count", &answer, "?")
    }

    /// How many requests with that method (logged at or after `since`, in ms) carry another
    /// `Authorization` than `want` (or none); `?` when the mock does not answer.
    fn mcp_wrong_bearers(
        &self,
        method: &str,
        want: &str,
        exact: bool,
        since: u128,
    ) -> Result<String> {
        let answer = asked(
            &format!("{}/__admin/requests/find", self.github_mcp),
            &format!(
                r#"{{"method":"POST","urlPath":"/mcp","bodyPatterns":[{{"matchesJsonPath":{{"expression":"$.method","equalTo":"{method}"}}}}]}}"#
            ),
        )?;
        let (ok, count) = jq(
            &[
                "-r",
                "--arg",
                "want",
                want,
                "--argjson",
                "exact",
                &exact.to_string(),
                "--argjson",
                "since",
                &since.to_string(),
                r#"[.requests[] | select((.loggedDate // 0) >= $since) | .headers | with_entries(.key |= ascii_downcase) | (.authorization // "") | select(if $exact then . != $want else (startswith($want) | not) end)] | length"#,
            ],
            &answer,
        )?;
        Ok(if ok { count } else { "?".into() })
    }

    /// The requests the scripted model got whose history holds the answer of the
    /// `github__list_branches` call (call `coder-gh-1`), which names the branch main.
    fn saw_branches(&self) -> Result<String> {
        let answer = asked(
            &format!("{}/__admin/requests/count", self.openai),
            r#"{"method":"POST","urlPathPattern":"(/v1)?/responses","bodyPatterns":[{"matchesJsonPath":{"expression":"$.input[?(@.type == 'function_call_output' && @.call_id == 'coder-gh-1')].output","contains":"main"}}]}"#,
        )?;
        jq_or(".count", &answer, "?")
    }

    /// The tail of the logs that say why a CI report did not reach its job, when docker is here.
    fn dump_logs(&self, sheet: &mut Sheet) -> Result<()> {
        if !self.tools.docker.found() {
            sheet.say(
                "     (docker is not available: read the orchestrator and mock-ci logs by hand)",
            );
            return Ok(());
        }
        for service in ["orchestrator", "mock-ci"] {
            sheet.say(format!("     --- docker compose logs --tail 60 {service}"));
            let out = self
                .tools
                .docker
                .app(&["logs", "--no-color", "--tail", "60", service])?;
            for line in String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).lines() {
                sheet.say(format!("     {line}"));
            }
        }
        Ok(())
    }
}

/// What the journals held before the run.
struct Before {
    branches: String,
    saw: String,
    /// When the run began, in the journal's milliseconds: a run before it, as a GitHub App, carried
    /// that run's installation token.
    since: u128,
}

/// What the run left behind.
struct Job {
    thread: String,
    /// The events of the replay and of the run's own stream, as arrays.
    events: String,
    live: String,
    branch: String,
    commit: String,
}

impl Job {
    /// A field of the last artifact of that name; empty when it is absent. An artifact reaches AG-UI as
    /// `{name, mimeType, text}`: the JSON the coder sent is in `content.text`.
    fn artifact(events: &str, name: &str, field: &str) -> Result<String> {
        with(
            events,
            &[("n", name), ("f", field)],
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact" and .content.name == $n)
    | .content.text | fromjson? | .[$f] // empty] | last // empty"#,
        )
    }

    fn read(&self, program: &str) -> Result<String> {
        jqr(program, &self.events)
    }
}

fn body(env: &Env, sheet: &mut Sheet, tools: &Tools) -> Result<()> {
    let port = |name: &str, default: &str| format!("http://127.0.0.1:{}", env.or(name, default));
    let base = env.url("BASE_URL", &port("EDGE_PORT", "8080"));
    let email = env.or("AUTH_EMAIL", "dev@example.com");
    let header = auth_header(env, &email)?;
    let credential = match env.or("GITHUB_AUTH", "token").as_str() {
        // Set and empty is an empty token (`${MOCK_GITHUB_TOKEN-dev-github-token}`).
        "token" => Credential::Token(
            env.set("MOCK_GITHUB_TOKEN")
                .unwrap_or_else(|| "dev-github-token".into()),
        ),
        "app" => Credential::App {
            lookup: env.or("EXPECT_INSTALLATION_LOOKUP", "") == "1",
        },
        other => {
            eprintln!("GITHUB_AUTH must be token or app, not '{other}'");
            return Err(Stop(2).into());
        }
    };
    let stack = Stack {
        rpc: Rpc::new(env, &base, header)?,
        base,
        email,
        github: env.url("MOCK_GITHUB_URL", &port("MOCK_GITHUB_PORT", "8092")),
        github_mcp: env.url("MOCK_GITHUB_MCP_URL", &port("MOCK_GITHUB_MCP_PORT", "8085")),
        openai: env.url("MOCK_OPENAI_URL", &port("MOCK_OPENAI_PORT", "8091")),
        git: env.url("GIT_SERVER_URL", &port("GIT_SERVER_PORT", "8093")),
        timeout: env.seconds("TIMEOUT", 300)?,
        tools,
    };
    let Some(agent) = default_agent(&stack, sheet)? else {
        return Ok(());
    };
    empty_journal(sheet, &stack.github)?;
    empty_journal(sheet, &stack.openai)?;
    let before = Before {
        branches: stack.mcp_count("tools/call", Some("list_branches"))?,
        since: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .context("the clock is before 1970")?
            .as_millis(),
        saw: stack.saw_branches()?,
    };
    let thread = uuid()?;
    if !own_base(&stack, sheet, &thread)? {
        return Ok(());
    }
    let Some(job) = the_run(&stack, sheet, &agent, thread)? else {
        return Ok(());
    };
    the_gate(&stack, sheet, &job)?;
    let export = the_export(&stack, sheet, &job)?;
    the_steps(sheet, &job, export.as_deref())?;
    live_text(sheet, &job, export.as_deref())?;
    the_pull_request(&stack, sheet, &job)?;
    github_over_mcp(&stack, sheet, &before, &credential)?;
    the_credential(&stack, sheet, &credential)?;
    the_models_journal(&stack, sheet)?;
    the_branch(&stack, sheet, &job)
}

/// The first of listAgents, which the task targets as the UI does.
fn default_agent(stack: &Stack, sheet: &mut Sheet) -> Result<Option<String>> {
    let reply = stack.rpc.call("listAgents", &[])?;
    if !reply.ok() {
        sheet.bad(&format!(
            "listAgents: {} {}",
            head(&reply.error, 300),
            reply.body
        ));
        return Ok(None);
    }
    let first = jqr(".[0].id // empty", &reply.body)?;
    sheet.check(
        first == "adam",
        "the default agent (first of listAgents) is adam",
        &format!(
            "the default agent is '{}', want adam (agents: {})",
            or_none(&first, "none"),
            jq(&["-c", "[.[].id]"], &reply.body)?.1
        ),
    );
    Ok(Some(or_none(&first, "adam").to_string()))
}

/// Puts an empty commit naming the thread on main, so that the pushed commit is this run's own; the
/// tree, and so check.sh, is unchanged.
fn own_base(stack: &Stack, sheet: &mut Sheet, thread: &str) -> Result<bool> {
    let dir = TempDir::new("coder-base")?;
    let clone = dir.path().join("base").display().to_string();
    let repository = stack.repository();
    let message = format!("coder-e2e base for thread {thread}");
    let steps: [&[&str]; 3] = [
        &[
            "clone",
            "-q",
            "--depth",
            "1",
            "--branch",
            "main",
            &repository,
            &clone,
        ],
        &[
            "-C",
            &clone,
            "-c",
            "user.name=coder-e2e",
            "-c",
            "user.email=coder-e2e@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            &message,
        ],
        &["-C", &clone, "push", "-q", "origin", "HEAD:main"],
    ];
    for step in steps {
        let out = git(step)?;
        if !out.status.success() {
            sheet.bad(&format!(
                "cannot give this run a base of its own on main: {}",
                head(&String::from_utf8_lossy(&out.stderr), 300)
            ));
            return Ok(false);
        }
    }
    let commit = git(&["-C", &clone, "rev-parse", "--short=10", "HEAD"])?.stdout;
    sheet.ok(&format!(
        "main of {REPO} is at a base of this run's own ({})",
        String::from_utf8_lossy(&commit).trim_end()
    ));
    Ok(true)
}

/// The run to its end, the thread's state, and the artifacts.
fn the_run(stack: &Stack, sheet: &mut Sheet, agent: &str, thread: String) -> Result<Option<Job>> {
    sheet.say(format!("thread {thread}"));
    let deadline = Instant::now() + Duration::from_secs(stack.timeout);
    let text = format!("In {REPO_URL} (base branch main), add hello.txt containing hello.");
    let (code, reply): (String, Reply) =
        run_message(&stack.rpc, agent, &thread, &text, "{}", stack.timeout)?;
    if code != "200" {
        sheet.bad(&format!(
            "runAgent {agent} answered HTTP {code}: {} {}",
            head(&reply.error, 300),
            head(&reply.body, 300)
        ));
        return Ok(None);
    }
    // A stream that ends is not a run that ended: the orchestrator ends every stream after a minute
    // (ADR 0082), and the coder's run takes minutes.
    let frames = stack.rpc.run_to_end(&thread, &reply.body, stack.timeout)?;
    let lines = events_of(&frames)?;
    let ended = outcome(&lines)?;
    sheet.check(
        ended == "success",
        "the run stream ended with RUN_FINISHED (success)",
        &format!(
            "the run stream ended with '{}', want RUN_FINISHED (success)",
            or_none(&ended, "no terminal event")
        ),
    );
    let state = wait_stopped(&stack.rpc, &thread, Duration::from_secs(2), deadline)?;
    let events = stack.rpc.log_of(&thread)?;
    if state == "done" {
        sheet.ok("the thread ended done");
    } else {
        sheet.bad(&format!(
            "the thread did not end done (state: '{}' after at most {}s)",
            or_none(&state, "unknown"),
            stack.timeout
        ));
        super::talk::why(sheet, &events)?;
        stack.dump_logs(sheet)?;
    }
    let (ok, live) = jq(&["-s", "."], &lines)?;
    let job = Job {
        thread,
        branch: Job::artifact(&events, "branch", "branch")?,
        commit: Job::artifact(&events, "branch", "commit")?,
        live: if ok { live } else { "[]".into() },
        events,
    };
    the_artifacts(sheet, &job)?;
    Ok(Some(job))
}

/// The first ten digits of a commit.
fn short(commit: &str) -> &str {
    commit.get(..10).unwrap_or(commit)
}

fn the_artifacts(sheet: &mut Sheet, job: &Job) -> Result<()> {
    let (branch, commit) = (&job.branch, &job.commit);
    let artifact = |name: &str, field: &str| Job::artifact(&job.events, name, field);
    let count = jq_or(
        r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact" and .content.name == "checks")] | length"#,
        &job.events,
        "?",
    )?;
    sheet.check(
        count.parse::<u64>().is_ok_and(|n| n >= 2),
        &format!("{count} checks artifacts (run_checks, then the one bound to the pushed commit)"),
        &format!("the chat shows {count} checks artifacts, want at least 2 (run_checks, then commit_and_push)"),
    );
    let passed = artifact("checks", "passed")?;
    sheet.check(
        passed == "true",
        "the last checks artifact passed",
        &format!(
            "the last checks artifact: passed is '{}', want true",
            or_none(&passed, "absent")
        ),
    );
    let checked = artifact("checks", "commit")?;
    sheet.check(
        !commit.is_empty() && checked == *commit,
        &format!(
            "the last checks artifact is bound to the pushed commit {}",
            short(commit)
        ),
        &format!("the last checks artifact commit '{checked}' is not the pushed commit '{commit}'"),
    );
    let tree = artifact("checks", "tree")?;
    let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    sheet.check(
        tree.len() == 40 && tree.bytes().all(hex),
        &format!("the checks artifact names the tree {}", short(&tree)),
        &format!("the checks artifact tree '{tree}' is not a 40-hex tree id"),
    );
    sheet.check(
        !branch.is_empty() && !commit.is_empty(),
        &format!("branch artifact: {branch} at {}", short(commit)),
        "no branch artifact with a branch and a commit",
    );
    let url = artifact("pull_request", "url")?;
    sheet.check(
        !url.is_empty(),
        &format!("pull_request artifact: {url}"),
        "no pull_request artifact with a url",
    );
    let of = artifact("pull_request", "branch")?;
    sheet.check(
        !branch.is_empty() && of == *branch,
        "the pull request is for the pushed branch",
        &format!("the pull_request branch '{of}' is not the pushed branch '{branch}'"),
    );
    Ok(())
}

/// The coder's checks and CI: mock-ci polls git-server and posts a signed check_run for the pushed
/// commit, which the gate waited for.
fn the_gate(stack: &Stack, sheet: &mut Sheet, job: &Job) -> Result<()> {
    let commit = &job.commit;
    let wanted = or_none(commit, "<commit>");
    let reply = stack
        .rpc
        .call("getThread", &[Arg::Text("threadId", &job.thread)])?;
    let gate = jqr(r#"(.job.gate // []) | join("+")"#, &reply.body)?;
    sheet.check(
        gate == "ci+agent_checks",
        "the job runs under the gates ci and agent_checks",
        &format!(
            "the job's gate is '{}', want ci+agent_checks",
            or_none(&gate, "none")
        ),
    );
    let card = job.read(r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.check" and .content.source == "agent_checks")
  | "\(.content.attempt)=\(.content.status)@\(.content.commit)"] | last // empty"#)?;
    sheet.check(
        !commit.is_empty() && card == format!("1=passed@{commit}"),
        "the agent_checks card: passed at attempt 1 on the pushed commit",
        &format!(
            "the last agent_checks vymalo.check card is '{}', want 1=passed@{wanted}",
            or_none(&card, "none")
        ),
    );
    let cards = job.read(
        r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.ci")
  | "\(.content.name)=\(.content.conclusion)@\(.content.sha)"] | join(" ")"#,
    )?;
    if !commit.is_empty() && cards == format!("mock-ci/build=success@{commit}") {
        sheet.ok("one vymalo.ci card: mock-ci/build succeeded on the pushed commit");
    } else {
        sheet.bad(&format!(
            "the vymalo.ci cards are '{}', want exactly mock-ci/build=success@{wanted}",
            or_none(&cards, "none")
        ));
        stack.dump_logs(sheet)?;
    }
    Ok(())
}

/// What the owner sends a developer: `cargo xtask dev export-thread`, the command a person runs, which
/// also checks the document's format, version and that its log has no gap. The document, when saved.
fn the_export(stack: &Stack, sheet: &mut Sheet, job: &Job) -> Result<Option<String>> {
    let dir = TempDir::new("coder-export")?;
    let file = dir.path().join("export.json");
    let export = &stack.tools.export;
    let out = Command::new(&export[0])
        .args(&export[1..])
        .arg(&job.thread)
        .arg(&file)
        .env("BASE_URL", &stack.base)
        .env("AUTH_EMAIL", &stack.email)
        .output()
        .context("run xtask dev export-thread")?;
    let said = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        sheet.bad(&format!(
            "cargo xtask dev export-thread failed: {}",
            head(&said, 300).trim_end()
        ));
        return Ok(std::fs::read_to_string(&file)
            .ok()
            .filter(|text| !text.is_empty()));
    }
    let last = said.lines().last().unwrap_or_default();
    let summary = last
        .strip_prefix(&format!("thread {}: ", job.thread))
        .unwrap_or(last);
    sheet.ok(&format!(
        "cargo xtask dev export-thread saved the thread ({summary})"
    ));
    let export = std::fs::read_to_string(&file).unwrap_or_default();
    let commit = &job.commit;
    let facts = jqr(
        r#"[.format, "v\(.version)", "events>0=\(.events | length > 0)", "state=\(.thread.state)",
    "pushed=\(.job.pushed.commit // "none")",
    "checks=\([.job.results[]? | select(.source == "agent_checks") | "\(.status)@\(.commit)"] | join(","))"] | join(" ")"#,
        &export,
    )?;
    let want = format!(
        "another-agentic-system/thread-export v1 events>0=true state=done pushed={commit} checks=passed@{commit}"
    );
    let wanted = or_none(commit, "<commit>");
    sheet.check(
        !commit.is_empty() && facts == want,
        "the export is a v1 thread-export: done, the pushed commit, the passed checks on it, a non-empty log",
        &format!(
            "the export says '{}', want a v1 thread-export, done, pushed={wanted}, checks=passed@{wanted}",
            or_none(&facts, "nothing")
        ),
    );
    Ok(Some(export).filter(|text| !text.is_empty()))
}

/// The coder's work as a tree: every tool call is a step labelled with the tool's title, a name a
/// person reads (the table is adam-rs bin/adam-coder/README.md).
fn the_steps(sheet: &mut Sheet, job: &Job, export: Option<&str>) -> Result<()> {
    let top = job.read(&format!(
        r#"{STEPS}[steps | select(.content.kind == "tool" and ((.content.path // []) | length) == 0) | .content.label] | unique | join("|")"#
    ))?;
    for (tool, title) in [
        ("prepare_workspace", "Prepare the workspace"),
        ("write_file", "Write a file"),
        ("run_checks", "Run the checks"),
        ("commit_and_push", "Commit and push"),
        ("open_pull_request", "Open a pull request"),
    ] {
        sheet.check(
            top.split('|').any(|label| label == title),
            &format!("steps: the call of {tool} is a step of its own, labelled {title} (vymalo.step, kind tool, at the top)"),
            &format!(
                "steps: no vymalo.step labelled '{title}' for the call of {tool} (top-level tool steps: {}); does the coder's card list steps/v1?",
                or_none(&top, "none")
            ),
        );
    }
    for (label, key, value) in [
        ("Prepare the workspace", "repo_url", REPO_URL),
        ("Write a file", "path", "hello.txt"),
        ("Run the checks", "command", "sh ./check.sh"),
        ("Commit and push", "message", "feat: add hello.txt"),
        ("Open a pull request", "title", "feat: add hello.txt"),
        // An MCP tool: the mock server gives no title, so the label is the name the model knows.
        ("github__list_branches", "repo", "sandbox"),
    ] {
        tool_io(sheet, job, label, key, value)?;
    }
    let branches = job.read(&format!(
        r#"{STEPS}[steps | select(.content.kind == "tool" and .content.label == "github__list_branches")] | last | .content.output.text // empty"#
    ))?;
    sheet.check(
        branches.contains("main"),
        "steps: the output of github__list_branches names the branch main",
        &format!(
            "steps: the output of github__list_branches does not name main ('{}')",
            or_none(&branches, "none")
        ),
    );
    let handed = jq_or(
        &format!(
            r#"{STEPS}[steps | select(.content.kind == "subagent" and .content.label == "Hand to OpenCode") | .content.id] | unique | length"#
        ),
        &job.events,
        "?",
    )?;
    sheet.check(
        handed == "0",
        "steps: no sub-agent step labelled Hand to OpenCode",
        &format!("steps: {handed} sub-agent step(s) labelled Hand to OpenCode, want none (the pinned coder has no OpenCode)"),
    );
    // The log: the same tree, bounded (a retry would start a step again, and the script has none).
    let Some(export) = export else {
        sheet.bad("steps: no export to read the log's agent_step events from");
        return Ok(());
    };
    let logged = jq_or(
        r#"[.events[] | select(.kind == "agent_step")] | length"#,
        export,
        "0",
    )?;
    let most = jq_or(
        r#"[.events[] | select(.kind == "agent_step") | .data.id] | group_by(.) | map(length) | max // 0"#,
        export,
        "99",
    )?;
    sheet.check(
        some(&logged) && most.parse::<u64>().is_ok_and(|n| n <= 6),
        &format!("steps: the log holds {logged} agent_step events and no step has more than {most} of them (a start, at most four updates, an end: at most 6)"),
        &format!("steps: the log holds {logged} agent_step events and one step has {most}, want some, and at most 6 of any one step"),
    );
    Ok(())
}

/// The one top-level tool step labelled `label` has an input whose `key` is `value` on its start and,
/// on its end, state completed and an output whose text is not empty and is no error. The replay holds
/// one snapshot per report, the start first. What a tool says is the coder's own wording
/// (docs/api/steps-v1.md), so only what the scripts fix is asserted.
fn tool_io(sheet: &mut Sheet, job: &Job, label: &str, key: &str, value: &str) -> Result<()> {
    let snapshots = with(
        &job.events,
        &[("l", label)],
        &format!(
            r#"{STEPS}[steps | select(.content.kind == "tool" and .content.label == $l and ((.content.path // []) | length) == 0)]"#
        ),
    )?;
    let read = |program: &str| jqr(program, &snapshots);
    let count = jq_or("map(.content.id) | unique | length", &snapshots, "0")?;
    if count != "1" {
        sheet.bad(&format!(
            "steps: {} top-level tool steps labelled {label}, want exactly one",
            or_none(&count, "0")
        ));
        return Ok(());
    }
    let input = with(
        &snapshots,
        &[("k", key)],
        r#"first | .content.input[$k] // empty | if type == "string" then . else tojson end"#,
    )?;
    sheet.check(
        input == value,
        &format!("steps: the start of {label} carries its input ({key}: {input})"),
        &format!(
            "steps: the start of {label} carries input.{key} '{}', want '{value}' (input: {})",
            or_none(&input, "none"),
            jq(&["-c", r#"first | .content.input // "none""#], &snapshots)?.1
        ),
    );
    let state = read("last | .content.state // empty")?;
    let text = read("last | .content.output.text // empty")?;
    let error = read("last | .content.output.error // false")?;
    sheet.check(
        state == "completed" && !text.is_empty() && error == "false",
        &format!(
            "steps: the end of {label} carries its output ({} bytes of text, not an error)",
            text.len()
        ),
        &format!(
            "steps: the end of {label} is '{}' with output text '{}' (error: {error}), want completed with a text that is no error",
            or_none(&state, "none"),
            or_none(&text, "none")
        ),
    );
    Ok(())
}

/// Whether the frames of a message are one START, live deltas, the final delta and one END
/// (`^Sc+FE$`).
fn well_shaped(shape: &str) -> bool {
    shape
        .strip_prefix('S')
        .and_then(|rest| rest.strip_suffix("FE"))
        .is_some_and(|live| !live.is_empty() && live.bytes().all(|b| b == b'c'))
}

/// The answer as it was written. The pieces are never in the log, so they are in the run stream and not
/// in the replay, which holds the message once, plain. The script's last answer is a text the mock model
/// dribbles over about two seconds, so it comes in several pieces.
fn live_text(sheet: &mut Sheet, job: &Job, export: Option<&str>) -> Result<()> {
    let live = &job.live;
    let id = jqr(
        r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "assistant" and .metadata["vymalo.live"] != null) | .messageId] | last // empty"#,
        live,
    )?;
    if id.is_empty() {
        let types = jq(
            &[
                "-c",
                r#"[.[].type] | group_by(.) | map("\(.[0]) \(length)")"#,
            ],
            live,
        )?
        .1;
        sheet.bad(&format!("live text: no assistant message marked vymalo.live on the run stream: the coder's answer was not shown as it was written (does its card list text-stream/v1? frames: {})", head(&types, 400)));
    } else {
        sheet.ok(&format!(
            "live text: the run stream opened a live message ({id})"
        ));
        the_live_message(sheet, job, &id, export)?;
    }
    // The chunks the agent sends are not a tool's artifact: neither the run nor the replay shows one.
    let (ok, replies) = jq(
        &[
            "-s",
            r#"[.[][] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact" and .content.name == "reply")] | length"#,
        ],
        &format!("{live}\n{}", job.events),
    )?;
    let replies = if ok { replies } else { "?".into() };
    sheet.check(
        replies == "0",
        "live text: no artifact named reply (the chunks are live words, not an artifact)",
        &format!("live text: {replies} vymalo.artifact(s) named reply, want none"),
    );
    Ok(())
}

fn the_live_message(sheet: &mut Sheet, job: &Job, id: &str, export: Option<&str>) -> Result<()> {
    let of_it = [("id", id)];
    let shape = with(
        &job.live,
        &of_it,
        r#"[.[] | select(.messageId == $id and (.type | startswith("TEXT_MESSAGE_"))) | if .type == "TEXT_MESSAGE_START" then "S" elif .type == "TEXT_MESSAGE_END" then "E" elif (.metadata["vymalo.live"].final // false) then "F" else "c" end] | join("")"#,
    )?;
    let pieces = shape.matches('c').count();
    sheet.check(
        pieces >= 2,
        &format!("live text: the answer grew in {pieces} live deltas"),
        &format!("live text: the answer came in {pieces} live delta(s) (frames: {shape}), want at least 2"),
    );
    sheet.check(
        well_shaped(&shape),
        "live text: one START, the live deltas, then the log's final delta and one END, all under the same message id",
        &format!("live text: the frames of the message are '{shape}', want one START (S), the live deltas (c), the final delta (F) and one END (E): ScccFE"),
    );
    let first = with(
        &job.live,
        &of_it,
        r#"[.[] | select(.type == "TEXT_MESSAGE_CONTENT" and .messageId == $id and .metadata["vymalo.live"] != null)] | first | .metadata["vymalo.live"].offset // "none""#,
    )?;
    sheet.check(
        first == "0",
        "live text: the first piece begins at offset 0",
        &format!("live text: the first piece begins at offset '{first}', want 0"),
    );
    let mut logged = String::new();
    if let Some(export) = export {
        let finals = r#"[.events[] | select(.kind == "agent_message" and .data.messageId == $id and .data.final == true)"#;
        logged = with(
            export,
            &of_it,
            &format!("{finals} | .data.text] | first // empty"),
        )?;
        let count = with(export, &of_it, &format!("{finals}] | length"))?;
        let count = or_none(&count, "?");
        let partial = jq_or(
            r#"[.events[] | select(.kind == "agent_message" and .data.final == false)] | length"#,
            export,
            "?",
        )?;
        sheet.check(
            count == "1" && partial == "0",
            "live text: the log holds the answer once, as one final agent_message under the live message's id, and no partial one",
            &format!("live text: the log holds {count} final agent_message(s) under {id} and {partial} partial one(s), want 1 and 0"),
        );
    }
    sheet.check(
        logged.starts_with("Opened the pull request"),
        &format!("live text: the log's text is the coder's answer: {logged}"),
        &format!("live text: the log's text under {id} is '{logged}', want the coder's answer (Opened the pull request ...)"),
    );
    let read = with(&job.live, &of_it, READING)?;
    sheet.check(
        !logged.is_empty() && read == logged,
        "live text: the deltas read by offset, then completed by the log's message, are the logged text",
        &format!("live text: the run stream reads '{read}', the log says '{logged}'"),
    );
    let live = jq_or(
        r#"[.[] | select(.metadata["vymalo.live"] != null)] | length"#,
        &job.events,
        "?",
    )?;
    let starts = with(
        &job.events,
        &of_it,
        r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .messageId == $id)] | length"#,
    )?;
    let starts = or_none(&starts, "?");
    let replayed = with(&job.events, &of_it, READING)?;
    sheet.check(
        live == "0" && starts == "1" && replayed == logged,
        "live text: a connection opened after the run reads the answer once, plain, with no live frame",
        &format!("live text: the replay holds {live} live frame(s), starts the answer {starts} time(s) and reads '{replayed}', want 0, 1 and '{logged}'"),
    );
    Ok(())
}

/// mock-github's journal: the pull request.
fn the_pull_request(stack: &Stack, sheet: &mut Sheet, job: &Job) -> Result<()> {
    let found = stack.github_calls(&format!(
        r#"{{"method":"POST","urlPath":"/repos/{REPO}/pulls"}}"#
    ))?;
    let posts = jq_or(".requests | length", &found, "?")?;
    sheet.check(
        posts == "1",
        &format!("mock-github saw exactly one POST /repos/{REPO}/pulls"),
        &format!("mock-github saw {posts} POST /repos/{REPO}/pulls, want exactly 1"),
    );
    let field = |name: &str| {
        jqr(
            &format!(".requests[0].body | fromjson | .{name} // empty"),
            &found,
        )
    };
    let from = field("head")?;
    // A head may be written <owner>:<branch>; only the branch matters.
    let branch = from.rsplit(':').next().unwrap_or_default();
    sheet.check(
        !job.branch.is_empty() && branch == job.branch,
        &format!("the pull request head is {branch}"),
        &format!("the pull request head is '{from}', want '{}'", job.branch),
    );
    let base = field("base")?;
    sheet.check(
        base == "main",
        "the pull request base is main",
        &format!("the pull request base is '{base}', want main"),
    );
    Ok(())
}

/// The GitHub MCP server (mock-github-mcp). The dev mcp.json holds no credential: the coder gives each
/// call the credentials of that call.
fn github_over_mcp(
    stack: &Stack,
    sheet: &mut Sheet,
    before: &Before,
    credential: &Credential,
) -> Result<()> {
    let inits = stack.mcp_count("initialize", None)?;
    sheet.check(
        some(&inits),
        &format!("mock-github-mcp saw initialize ({inits})"),
        &format!("mock-github-mcp saw {inits} initialize, want at least 1 (is the stack started with the dev mcp.json mounted over the coder's folder?)"),
    );
    let lists = stack.mcp_count("tools/list", None)?;
    sheet.check(
        some(&lists),
        &format!("mock-github-mcp saw tools/list ({lists})"),
        &format!("mock-github-mcp saw {lists} tools/list, want at least 1"),
    );
    let number = |count: &str| count.parse::<u64>().ok();
    let branches = stack.mcp_count("tools/call", Some("list_branches"))?;
    sheet.check(
        number(&before.branches).is_some_and(|n| number(&branches) == Some(n + 1)),
        "mock-github-mcp saw exactly one tools/call of list_branches in this run",
        &format!(
            "mock-github-mcp saw {} then {branches} tools/call of list_branches, want exactly one more",
            before.branches
        ),
    );
    let (want, exact) = credential.bearer();
    let wrong = stack.mcp_wrong_bearers("tools/call", &want, exact, before.since)?;
    sheet.check(
        wrong == "0",
        &format!(
            "every tools/call to mock-github-mcp carried the coder's credentials ('{want}...')"
        ),
        &format!("{wrong} tools/call request(s) to mock-github-mcp did not carry '{want}'"),
    );
    let wrong = stack.mcp_wrong_bearers("tools/list", LISTING, true, 0)?;
    sheet.check(
        wrong == "0",
        "every tools/list to mock-github-mcp carried the startup placeholder, not a credential",
        &format!("{wrong} tools/list request(s) to mock-github-mcp did not carry the placeholder '{LISTING}'"),
    );
    let saw = stack.saw_branches()?;
    sheet.check(
        number(&before.saw).is_some_and(|n| number(&saw).is_some_and(|after| after > n)),
        "the model was given the answer of github__list_branches (the branch main)",
        &format!(
            "the model was not given the answer of github__list_branches ({} then {saw} requests with it)",
            before.saw
        ),
    );
    Ok(())
}

/// Which `Authorization` the coder's calls to the repositories' API carried in this run.
fn the_credential(stack: &Stack, sheet: &mut Sheet, credential: &Credential) -> Result<()> {
    let calls = stack.github_calls(r#"{"urlPathPattern":"/repos/.*"}"#)?;
    let count = jq_or(".requests | length", &calls, "0")?;
    // Each `Authorization` with how often it came, for whoever reads a failure.
    let carried = jqr(
        r#"[.requests[] | .headers | with_entries(.key |= ascii_downcase) | .authorization // "none"] | group_by(.) | map("\(length) \(.[0]);") | join("")"#,
        &calls,
    )?;
    let others = |select: &str, want: &str| -> Result<String> {
        let wrong = with(
            &calls,
            &[("want", want)],
            &format!(
                r#"[.requests[] | .headers | with_entries(.key |= ascii_downcase) | (.authorization // "") | select({select})] | length"#
            ),
        )?;
        Ok(or_none(&wrong, "?").to_string())
    };
    match credential {
        Credential::Token(token) => {
            let want = format!("Bearer {token}");
            let wrong = others(". != $want", &want)?;
            sheet.check(
                some(&count) && wrong == "0",
                &format!("all {count} call(s) to the repositories' API carried the token"),
                &format!("token mode: {wrong} of {count} call(s) to /repos/... did not carry '{want}' ({carried})"),
            );
        }
        Credential::App { lookup } => {
            if *lookup {
                the_lookup(stack, sheet)?;
            }
            let mints = jq_or(
                ".requests | length",
                &stack.github_calls(
                    r#"{"method":"POST","urlPath":"/app/installations/67890/access_tokens"}"#,
                )?,
                "?",
            )?;
            sheet.check(
                some(&mints),
                &format!("the coder traded a JWT for an installation token ({mints} POST /app/installations/67890/access_tokens)"),
                &format!("mock-github saw {mints} POST /app/installations/67890/access_tokens, want at least 1 (is the stack started with -f dev/compose.github-app.yaml?)"),
            );
            let wrong = others("startswith($want) | not", INSTALLATION)?;
            sheet.check(
                some(&count) && wrong == "0",
                &format!("all {count} call(s) to the repositories' API carried the installation token"),
                &format!("app mode: {wrong} of {count} call(s) to /repos/... did not carry '{INSTALLATION}...' ({carried})"),
            );
        }
    }
    Ok(())
}

/// The coder holds no pin (GITHUB_APP_OWNERS): it found the installation of the repository's owner with
/// the App's JWT, for the owners on the list only.
fn the_lookup(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let lookups = stack
        .github_calls(r#"{"method":"GET","urlPathPattern":"/(orgs|users)/[^/]+/installation"}"#)?;
    let count = jq_or(".requests | length", &lookups, "0")?;
    let not_jwt = jq_or(
        r#"[.requests[] | .headers | with_entries(.key |= ascii_downcase) | select((.authorization // "") | test("^Bearer eyJ[A-Za-z0-9_-]+\\.[A-Za-z0-9_-]+\\.[A-Za-z0-9_-]+$") | not)] | length"#,
        &lookups,
        "?",
    )?;
    sheet.check(
        some(&count) && not_jwt == "0",
        &format!("the coder found the installation of the owner with the App's JWT ({count} lookup(s) at /orgs|users/<owner>/installation)"),
        &format!("installation lookups: {count}, of which {not_jwt} without a JWT; want at least 1, all with a JWT (is the stack started with -f dev/compose.github-app.yaml, GITHUB_APP_OWNERS and no installation ID, and is this the first run after the coder started?)"),
    );
    let owners = jqr(
        r#"[.requests[] | .url | split("/")[2]] | unique | .[]"#,
        &lookups,
    )?;
    for owner in owners.lines() {
        if !["local", "scratch", "other-org"].contains(&owner) {
            sheet.bad(&format!(
                "the coder looked up the installation of '{owner}', which is not on GITHUB_APP_OWNERS"
            ));
        }
    }
    Ok(())
}

/// mock-openai's journal: off-script requests are unmatched (a 404), never a canned answer.
fn the_models_journal(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let openai = &stack.openai;
    let count = unmatched(openai)?;
    sheet.check(
        count == "0",
        "mock-openai matched every request",
        &format!(
            "mock-openai saw {count} unmatched requests (see {openai}/__admin/requests/unmatched)"
        ),
    );
    let others = jq_or(
        r#"[.requests[].request.body | fromjson? | select(.model != null and .model != "mock-coder") | .model] | unique | join(" ")"#,
        &fetch(&format!("{openai}/__admin/requests"))?,
        "?",
    )?;
    sheet.check(
        others.is_empty(),
        "mock-openai saw no request for a model other than mock-coder",
        &format!("mock-openai saw requests for '{others}', want mock-coder only"),
    );
    Ok(())
}

/// git-server has the branch at the commit, and the file on it.
fn the_branch(stack: &Stack, sheet: &mut Sheet, job: &Job) -> Result<()> {
    let (branch, commit) = (&job.branch, &job.commit);
    if branch.is_empty() {
        sheet.bad("no branch to look for on git-server");
        return Ok(());
    }
    let repository = stack.repository();
    let out = git(&[
        "ls-remote",
        "--heads",
        &repository,
        &format!("refs/heads/{branch}"),
    ])?;
    let remote = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
    sheet.check(
        !remote.is_empty(),
        &format!("git-server has the branch {branch}"),
        &format!("git-server does not have the branch {branch}"),
    );
    if let Some(at) = remote.split_whitespace().next()
        && !commit.is_empty()
        && at != commit
    {
        sheet.bad(&format!(
            "the branch is at {at}, the artifact says {commit}"
        ));
    }
    let dir = TempDir::new("coder-clone")?;
    let clone = dir.path().join("clone");
    let out = git(&[
        "clone",
        "-q",
        "--depth",
        "1",
        "--branch",
        branch,
        &repository,
        &clone.display().to_string(),
    ])?;
    if !out.status.success() {
        sheet.bad(&format!(
            "cannot clone the branch: {}",
            head(&String::from_utf8_lossy(&out.stderr), 300)
        ));
        return Ok(());
    }
    let content = std::fs::read_to_string(clone.join("hello.txt"));
    let content = content.map_or("<missing>".into(), |text| {
        text.trim_end_matches('\n').to_string()
    });
    sheet.check(
        content == "hello",
        "hello.txt on the branch is 'hello'",
        &format!("hello.txt on the branch is '{content}', want 'hello'"),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;

    fn scenario(vars: &[(&str, &str)], base: &str, sheet: &mut Sheet) -> Result<i32> {
        let mut all = vec![("AUTH_BEARER", "t"), ("TIMEOUT", "1"), ("RPC_TIMEOUT", "1")];
        all.extend(
            [
                "BASE_URL",
                "MOCK_GITHUB_URL",
                "MOCK_GITHUB_MCP_URL",
                "MOCK_OPENAI_URL",
                "GIT_SERVER_URL",
            ]
            .map(|name| (name, base)),
        );
        all.extend_from_slice(vars);
        let docker = ["sh", "-c", "echo a log line", "docker"].map(String::from);
        let export = ["sh", "-c", "echo no such thread >&2; exit 1"].map(String::from);
        let tools = Tools {
            docker: Docker::of(docker.to_vec()),
            export: export.to_vec(),
        };
        run_with(&Env::of(&all), sheet, &tools)
    }

    /// A git repository with a main, in a directory that is a `GIT_SERVER_URL`.
    fn git_server() -> Result<TempDir> {
        let dir = TempDir::new("coder-test")?;
        let bare = dir.path().join(format!("{REPO}.git"));
        std::fs::create_dir_all(&bare)?;
        let bare = bare.display().to_string();
        let tree = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
        for args in [
            vec!["init", "-q", "--bare", "-b", "main", &bare],
            vec!["-C", &bare, "hash-object", "-t", "tree", "-w", "/dev/null"],
        ] {
            assert!(git(&args)?.status.success());
        }
        let out = git(&[
            "-C",
            &bare,
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit-tree",
            "-m",
            "first",
            tree,
        ])?;
        let commit = String::from_utf8_lossy(&out.stdout).trim().to_string();
        assert!(
            git(&["-C", &bare, "update-ref", "refs/heads/main", &commit])?
                .status
                .success()
        );
        Ok(dir)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"chat"}]"#
            } else if path.ends_with("runAgent") {
                r#"[{"kind":"event","event":{"type":"RUN_FINISHED"}}]"#
            } else {
                r#"{"state":"failed"}"#
            };
            (200, body.to_string())
        })?;
        let server = git_server()?;
        let url = format!("file://{}", server.path().display());
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&[("GIT_SERVER_URL", &url)], &base, &mut sheet)?, 1);
        for line in [
            "FAIL the default agent is 'chat', want adam (agents: [\"chat\"])",
            "ok   main of local/sandbox is at a base of this run's own (",
            "FAIL the thread did not end done (state: 'failed' after at most 1s)",
            "     a log line",
            "FAIL no pull_request artifact with a url",
            "FAIL cargo xtask dev export-thread failed: no such thread",
            "FAIL no branch to look for on git-server",
            "coder e2e FAILED",
        ] {
            assert!(
                sheet.lines.iter().any(|l| l.starts_with(line)),
                "{line}: {:?}",
                sheet.lines
            );
        }
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_agents() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&[], &silent()?, &mut Sheet::new())?, 1);
        assert!(started.elapsed() < Duration::from_secs(10));
        Ok(())
    }

    #[test]
    fn a_credential_that_is_neither_ends_with_2() -> Result<()> {
        let vars = [("GITHUB_AUTH", "none")];
        assert_eq!(scenario(&vars, "http://127.0.0.1:1", &mut Sheet::new())?, 2);
        Ok(())
    }

    #[test]
    fn a_message_has_one_start_and_one_end() {
        assert!(well_shaped("ScFE"));
        for shape in ["SFE", "SccE", "ScFEE", "ScScFE", ""] {
            assert!(!well_shaped(shape), "{shape}");
        }
    }
}
