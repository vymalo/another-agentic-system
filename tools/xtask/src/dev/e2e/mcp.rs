//! The MCP server (ADR 0019): an MCP client starts a job on the mock agent and follows it to `done`,
//! through the compose `edge`, with a bearer token. The scenario speaks MCP streamable HTTP by hand,
//! as any client does (stateless: no session id). The checks:
//! * a request without a token is 401 with `WWW-Authenticate: Bearer`, and so is a wrong token;
//! * `initialize` answers with the server's tools capability and no `Mcp-Session-Id`; `tools/list`
//!   gives the eleven tools; `list_agents` lists the agent the job is given to;
//! * `start_job` returns a job id, its state and (the compose stack sets ORCH_PUBLIC_URL) a web_url;
//!   the same `client_request_id` again returns the same job, with another text it is refused;
//! * `get_job`, polled, ends `done` and names the pull request the mock agent opened, and the chat's
//!   resource API shows the same thread `done` for the token's user;
//! * an unknown job is "no such job", a message to the finished job starts its next job (job 2, the
//!   same job_id) and a cancel of the finished job is a no-op;
//! * `wait_for_job` with a progress token, on the mock agent's `slow` script (8 s): the response is an
//!   event stream, `notifications/progress` come with a counter that only increases, one per event of
//!   the job, and the last message is the finished job with its pull request;
//! * a `wait_for_job` that times out (`timeout_secs: 0`) says where to resume, and the call that
//!   resumes there reports the rest: together they name every event of the job exactly once.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}, which leaves /mcp to its own bearer
//! token), `MCP_TOKEN` (the dummy bearer token of dev/mcp-tokens.yaml), `AUTH_EMAIL`
//! (dev@example.com, the user of that token, for the chat API), `AGENT_ID` (mock-coder, the mock A2A
//! agent that finishes with a pull request), `TIMEOUT` (120, the seconds to wait for the job),
//! `RPC_TIMEOUT`.

use std::cell::Cell;
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::rpc::{Arg, Rpc, auth_header};
use super::talk::{holds, or_none};
use super::{Env, Sheet, finished, head, jq, jq_or, jqr, uuid};
use crate::util::TempDir;

const TOOLS: &str = "list_agents start_job get_job wait_for_job answer cancel_job \
    search_threads list_threads get_thread memory_scopes memory_search";

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "mcp e2e")
}

struct Stack {
    rpc: Rpc,
    base: String,
    token: String,
    email: String,
    agent: String,
    timeout: u64,
    /// The id of the last tools/call.
    calls: Cell<u32>,
}

/// What a POST to /mcp answered.
struct Answer {
    /// The HTTP status; `000` when nothing answered.
    code: String,
    headers: String,
    body: String,
    /// What curl said.
    error: String,
}

impl Answer {
    /// The value of a header, its name in any case; `None` when it did not come.
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    /// The messages of the body: JSON, or the data lines of a server-sent event stream (possibly
    /// with progress notifications before the answer).
    fn messages(&self) -> String {
        if self.body.starts_with('{') {
            self.body.clone()
        } else {
            data(&self.body)
        }
    }

    /// The message that answers request `id`; empty when there is none.
    fn message(&self, id: u32) -> Result<String> {
        Ok(jq(
            &[
                "-c",
                "--argjson",
                "id",
                &id.to_string(),
                "select(.id == $id)",
            ],
            &self.messages(),
        )?
        .1)
    }

    /// The structured result of the call `id`, `{}` when it has none.
    fn structured(&self, id: u32) -> Result<String> {
        Ok(jq(
            &["-c", ".result.structuredContent // {}"],
            &self.message(id)?,
        )?
        .1)
    }

    /// The seq of each event the response reported, in order.
    fn seqs(&self) -> Result<Vec<String>> {
        let said = jqr(
            r#"select(.method == "notifications/progress") | .params.message"#,
            &data(&self.body),
        )?;
        Ok(said.lines().filter_map(seq_of).collect())
    }
}

/// The payloads of the `data:` lines, one a line.
fn data(stream: &str) -> String {
    stream
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .map(|line| format!("{}\n", line.trim_start_matches(' ')))
        .collect()
}

/// The number of a progress line `#<seq> ...`.
fn seq_of(line: &str) -> Option<String> {
    let (seq, _) = line.strip_prefix('#')?.split_once(' ')?;
    (!seq.is_empty() && seq.bytes().all(|b| b.is_ascii_digit())).then(|| seq.to_string())
}

/// What a tool answered.
struct Called {
    /// Whether the tool reported a failure.
    error: bool,
    /// Its structured content, or `{text}` for a failure.
    result: String,
}

impl Called {
    fn read(&self, program: &str) -> Result<String> {
        jqr(program, &self.result)
    }
}

impl Stack {
    /// One JSON-RPC POST to /mcp; no Authorization header without a token.
    fn post(&self, token: Option<&str>, body: &str) -> Result<Answer> {
        let dir = TempDir::new("mcp")?;
        let (headers, answer) = (dir.path().join("headers"), dir.path().join("answer"));
        let auth = match token {
            Some(token) => format!("Authorization: Bearer {token}"),
            None => "X-No-Authorization: none".into(),
        };
        let out = Command::new("curl")
            .args(["-sS", "--max-time", "180", "-o"])
            .arg(&answer)
            .arg("-D")
            .arg(&headers)
            .args(["-w", "%{http_code}", "-X", "POST"])
            .arg(format!("{}/mcp", self.base))
            .args(["-H", "Content-Type: application/json"])
            .args(["-H", "Accept: application/json, text/event-stream"])
            .args(["-H", &auth, "-d", body])
            .output()
            .context("run curl")?;
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        Ok(Answer {
            code: text(&out.stdout),
            headers: text(&std::fs::read(&headers).unwrap_or_default()),
            body: text(&std::fs::read(&answer).unwrap_or_default()),
            error: text(&out.stderr),
        })
    }

    /// [`Stack::post`] with the token of the person.
    fn ask(&self, body: &str) -> Result<Answer> {
        self.post(Some(&self.token), body)
    }

    /// A request with a token: the message that answers it, `-` when there is none.
    fn request(&self, id: u32, method: &str, params: &str) -> Result<String> {
        let body =
            format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{params}}}"#);
        let answer = self.ask(&body)?;
        let message = if answer.code == "200" {
            answer.message(id)?
        } else {
            String::new()
        };
        Ok(or_none(&message, "-").to_string())
    }

    fn call(&self, tool: &str, arguments: &str) -> Result<Called> {
        self.calls.set(self.calls.get() + 1);
        let answer = self.request(
            self.calls.get(),
            "tools/call",
            &format!(r#"{{"name":"{tool}","arguments":{arguments}}}"#),
        )?;
        let (ok, result) = jq(
            &[
                "-c",
                r#".result.structuredContent // {text: (.result.content[0].text // .error.message // "no answer")}"#,
            ],
            &answer,
        )?;
        Ok(Called {
            error: jq_or(".result.isError // false", &answer, "true")? != "false",
            result: if ok { result } else { "{}".into() },
        })
    }

    /// `start_job` with `text`, and a client_request_id when given.
    fn start(&self, text: &str, request: Option<&str>) -> Result<Called> {
        let arguments = jq(
            &[
                "-cn",
                "--arg",
                "text",
                text,
                "--arg",
                "agent",
                &self.agent,
                "--arg",
                "id",
                request.unwrap_or_default(),
                r#"{text: $text, agent: $agent} + (if $id == "" then {} else {client_request_id: $id} end)"#,
            ],
            "",
        )?
        .1;
        self.call("start_job", &arguments)
    }

    /// `get_job` each second until the job is over (`blocked` is not final for a job, but nothing
    /// here answers it) or `TIMEOUT` passed: the last answer and its state.
    fn ended(&self, job: &str) -> Result<(Called, String)> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        loop {
            let called = self.call("get_job", &format!(r#"{{"job_id":"{job}"}}"#))?;
            let state = called.read(".state // empty")?;
            let over = ["done", "blocked", "failed", "cancelled"].contains(&state.as_str());
            if over || Instant::now() >= deadline {
                return Ok((called, state));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// `wait_for_job` with a progress token.
    fn wait_for(
        &self,
        id: u32,
        token: &str,
        job: &str,
        after: &str,
        seconds: u32,
    ) -> Result<Answer> {
        self.ask(&format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"wait_for_job","_meta":{{"progressToken":"{token}"}},"arguments":{{"job_id":"{job}","after_seq":{after},"timeout_secs":{seconds}}}}}}}"#
        ))
    }

    /// The seqs up to `upto` of the events a wait reports. The thread's title and description (ADR
    /// 0035) are written by the orchestrator's model, often after the job has ended; they count in
    /// last_seq, but a wait never reports them, so they are left out here.
    fn job_seqs(&self, thread: &str, upto: &str) -> Result<Vec<String>> {
        let seqs = jq(
            &[
                "-r",
                "--argjson",
                "upto",
                upto,
                r#".events[] | select(.seq <= $upto and .kind != "thread_titled" and .kind != "thread_described") | .seq"#,
            ],
            &self.rpc.export(thread)?.body,
        )?
        .1;
        Ok(seqs.lines().map(String::from).collect())
    }
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let base = env.url(
        "BASE_URL",
        &format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080")),
    );
    let email = env.or("AUTH_EMAIL", "dev@example.com");
    let stack = Stack {
        rpc: Rpc::new(env, &base, auth_header(env, &email)?)?,
        base,
        token: env.or("MCP_TOKEN", "dev-mcp-token-0123456789abcdef0123456789"),
        email,
        agent: env.or("AGENT_ID", "mock-coder"),
        timeout: env.seconds("TIMEOUT", 120)?,
        calls: Cell::new(10),
    };
    authentication(&stack, sheet)?;
    if !handshake(&stack, sheet)? {
        return Ok(());
    }
    let Some(job) = a_job(&stack, sheet)? else {
        return Ok(());
    };
    finished_job(&stack, sheet, &job)?;
    if following(&stack, sheet)? {
        resuming(&stack, sheet)?;
    }
    Ok(())
}

fn authentication(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    for token in [None, Some("not-the-token")] {
        let answer = stack.post(token, list)?;
        let challenge = answer.header("www-authenticate").unwrap_or_default();
        let who = token.unwrap_or("no token");
        sheet.check(
            answer.code == "401" && challenge == "Bearer",
            &format!("{who}: 401 with WWW-Authenticate: Bearer"),
            &format!(
                "{who}: HTTP {}, challenge '{challenge}' (want 401 and Bearer)",
                answer.code
            ),
        );
    }
    Ok(())
}

/// Whether the server offered tools at all.
fn handshake(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let init = stack.ask(r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"mcp-e2e","version":"0"}}}"#)?;
    let tools = jqr(".result.capabilities.tools | type", &init.message(2)?)?;
    if init.code != "200" || tools != "object" {
        sheet.bad(&format!(
            "initialize: HTTP {} {} {}",
            init.code,
            head(&init.body, 300),
            head(&init.error, 200)
        ));
        return Ok(false);
    }
    sheet.ok("initialize: the server offers tools");
    sheet.check(
        init.header("mcp-session-id").is_none(),
        "initialize: no session id (stateless: any replica can serve any call)",
        "initialize gave a session id: the server is not stateless",
    );
    let code = stack
        .ask(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)?
        .code;
    sheet.check(
        code == "202",
        "notifications/initialized accepted",
        &format!("notifications/initialized: HTTP {code}"),
    );
    let tools = jqr(
        r#"[.result.tools[]?.name] | join(" ")"#,
        &stack.request(3, "tools/list", "{}")?,
    )?;
    sheet.check(
        tools == TOOLS,
        &format!("tools/list: {tools}"),
        &format!("tools/list: '{tools}', want '{TOOLS}'"),
    );
    let agents = stack
        .call("list_agents", "{}")?
        .read(r#"[.agents[]?.id] | join(" ")"#)?;
    sheet.check(
        agents.split(' ').any(|agent| agent == stack.agent),
        &format!("list_agents: {agents}"),
        &format!("list_agents: '{agents}' lacks {}", stack.agent),
    );
    Ok(true)
}

/// A job, started once and followed to its end; its id.
fn a_job(stack: &Stack, sheet: &mut Sheet) -> Result<Option<String>> {
    let request = uuid()?;
    let started = stack.start("add a health endpoint", Some(&request))?;
    let job = started.read(".job_id // empty")?;
    if job.is_empty() || started.error {
        sheet.bad(&format!("start_job: {}", started.result));
        return Ok(None);
    }
    sheet.ok(&format!(
        "start_job: job {job} ({})",
        started.read(".state")?
    ));
    sheet.check(
        holds(
            &started.result,
            &[("job", &job)],
            r#".created == true and (.web_url | endswith("/threads/" + $job))"#,
        )?,
        "start_job: created, with a web_url",
        &format!(
            "start_job: expected created and a web_url ending in /threads/{job}, got {}",
            started.result
        ),
    );
    let retried = stack.start("add a health endpoint", Some(&request))?;
    sheet.check(
        retried.read(".job_id")? == job && retried.read(".created")? == "false",
        "start_job again with the same client_request_id: the same job, not created",
        &format!(
            "start_job again: {}, want job {job} and created false",
            retried.result
        ),
    );
    let other = stack.start("something else entirely", Some(&request))?;
    sheet.check(
        other.error && other.result.contains("client_request_id"),
        "start_job with the same client_request_id and another text: refused",
        &format!(
            "start_job with another text: {}, want a refusal naming client_request_id",
            other.result
        ),
    );
    let (summary, state) = stack.ended(&job)?;
    sheet.check(
        state == "done",
        "get_job: the job ended done",
        &format!(
            "get_job: state '{}' after at most {}s: {}",
            or_none(&state, "unknown"),
            stack.timeout,
            summary.result
        ),
    );
    let pull = summary.read(".pull_request.url // empty")?;
    sheet.check(
        pull.starts_with("https://"),
        &format!("get_job: the pull request is {pull}"),
        &format!("get_job: no pull request in {}", summary.result),
    );
    let reply = stack
        .rpc
        .call("getThread", &[Arg::Text("threadId", &job)])?;
    let state = jqr(".state // empty", &reply.body)?;
    sheet.check(
        state == "done",
        &format!(
            "the chat's resource API shows the job done for {}",
            stack.email
        ),
        &format!(
            "the chat's resource API shows '{}' for {}, want done",
            or_none(&state, "nothing"),
            stack.email
        ),
    );
    Ok(Some(job))
}

/// What an unknown job and a finished one answer.
fn finished_job(stack: &Stack, sheet: &mut Sheet, job: &str) -> Result<()> {
    let missing = stack.call(
        "get_job",
        r#"{"job_id":"00000000-0000-7000-8000-00000000dead"}"#,
    )?;
    sheet.check(
        missing.error && missing.read(".text")? == "no such job",
        "an unknown job is 'no such job'",
        &format!("an unknown job: error={} {}", missing.error, missing.result),
    );
    // A message to the finished job starts the thread's next job (ADR 0020).
    let late = stack.call(
        "answer",
        &format!(r#"{{"job_id":"{job}","text":"one more thing"}}"#),
    )?;
    sheet.check(
        !late.error && late.read(".job")? == "2" && late.read(".job_id")? == job,
        "answer to the finished job starts job 2 of the same thread",
        &format!(
            "answer to the finished job: error={} {}",
            late.error, late.result
        ),
    );
    let (summary, state) = stack.ended(job)?;
    sheet.check(
        state == "done" && summary.read(".job")? == "2",
        "get_job: job 2 ended done",
        &format!(
            "get_job: job 2 is '{}': {}",
            or_none(&state, "unknown"),
            summary.result
        ),
    );
    let cancelled = stack.call("cancel_job", &format!(r#"{{"job_id":"{job}"}}"#))?;
    sheet.check(
        !cancelled.error && cancelled.read(".state")? == "done",
        "cancel_job on the finished job is a no-op (still done)",
        &format!(
            "cancel_job on the finished job: error={} {}",
            cancelled.error, cancelled.result
        ),
    );
    Ok(())
}

/// `wait_for_job` and its progress notifications. The mock agent's `slow` script dribbles its answer
/// over 8 s, so the job is still working when the wait starts. Whether there was a job to follow.
fn following(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let started = stack.start("slow: add a health endpoint", None)?;
    let job = started.read(".job_id // empty")?;
    if job.is_empty() {
        sheet.bad(&format!("start_job (slow): {}", started.result));
        return Ok(false);
    }
    let answer = stack.wait_for(900, "e2e-wait-1", &job, "0", 60)?;
    let kind = answer.header("content-type");
    sheet.check(
        answer.code == "200" && kind.is_some_and(|kind| kind.starts_with("text/event-stream")),
        "wait_for_job: an event stream",
        &format!(
            "wait_for_job: HTTP {}, content-type: {}",
            answer.code,
            kind.unwrap_or("none")
        ),
    );
    let notes = jq(
        &["-c", r#"select(.method == "notifications/progress")"#],
        &data(&answer.body),
    )?
    .1;
    let count = notes.lines().count();
    let in_order = jq(
        &[
            "-s",
            "-e",
            r#"all(.[]; .params.progressToken == "e2e-wait-1") and ([.[].params.progress] as $p | [range(1; length)] | all($p[.] > $p[. - 1])) and ([.[].params.progress] | first == 1)"#,
        ],
        &notes,
    )?
    .0;
    sheet.check(
        count >= 2 && in_order,
        &format!("wait_for_job: {count} progress notifications for the token, the counter increasing from 1"),
        &format!(
            "wait_for_job: {count} progress notifications, or their token or counter is wrong: {}",
            head(&notes, 400)
        ),
    );
    let last = answer.structured(900)?;
    let read = |program: &str| jqr(program, &last);
    let reported = answer.seqs()?.pop().unwrap_or_default();
    let logged = stack
        .job_seqs(&job, &read(".last_seq // 0")?)?
        .pop()
        .unwrap_or_default();
    sheet.check(
        read(".outcome")? == "finished"
            && read(".state")? == "done"
            && !reported.is_empty()
            && logged == reported,
        &format!("wait_for_job: the result is the finished job, and its last event (#{reported}) was the last notification"),
        &format!(
            "wait_for_job: the result is {last}, the last notification named #{}, the last event a wait reports is #{}",
            or_none(&reported, "none"),
            or_none(&logged, "none")
        ),
    );
    sheet.check(
        read(".pull_request.url // empty")?.starts_with("https://"),
        "wait_for_job: the result names the pull request",
        &format!("wait_for_job: no pull request in {last}"),
    );
    Ok(true)
}

/// A wait that times out says where to resume; the call that resumes there loses nothing.
fn resuming(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let job = stack
        .start("slow: add another endpoint", None)?
        .read(".job_id // empty")?;
    let first = stack.wait_for(901, "e2e-wait-2", &job, "0", 0)?;
    let said = first.structured(901)?;
    let resume = jqr(".resume_after_seq // empty", &said)?;
    sheet.check(
        first.code == "200" && jqr(".outcome", &said)? == "timed_out" && !resume.is_empty(),
        &format!("wait_for_job with timeout_secs 0: timed_out, resume_after_seq {resume}"),
        &format!(
            "wait_for_job with timeout_secs 0: HTTP {}, {said}",
            first.code
        ),
    );
    let second = stack.wait_for(902, "e2e-wait-3", &job, or_none(&resume, "0"), 60)?;
    let said = second.structured(902)?;
    let together = [first.seqs()?, second.seqs()?].concat().join(" ");
    let want = stack
        .job_seqs(&job, &jqr(".last_seq // 0", &said)?)?
        .join(" ");
    sheet.check(
        second.code == "200"
            && jqr(".outcome", &said)? == "finished"
            && !together.is_empty()
            && together == want,
        &format!("resuming at {resume}: finished, and the two calls named events {together} exactly once each"),
        &format!(
            "resuming at {}: HTTP {}, {said}; the calls named '{together}', the log has '{want}' (without the title and description)",
            or_none(&resume, "?"),
            second.code
        ),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::answering;
    use super::*;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run(&env, sheet)
    }

    #[test]
    fn a_progress_line_names_its_event() {
        assert_eq!(seq_of("#12 agent_step").as_deref(), Some("12"));
        assert_eq!(seq_of("# agent_step"), None);
        assert_eq!(seq_of("12 agent_step"), None);
    }

    #[test]
    fn a_stream_is_read_past_its_notifications() -> Result<()> {
        let answer = Answer {
            code: "200".into(),
            headers: "HTTP/1.1 200 OK\r\nWWW-Authenticate: Bearer\r\n".into(),
            body: "event: message\ndata: {\"method\":\"notifications/progress\",\"params\":{\"message\":\"#3 x\"}}\n\ndata: {\"id\":9,\"result\":{\"structuredContent\":{\"a\":1}}}\n".into(),
            error: String::new(),
        };
        assert_eq!(answer.header("www-authenticate"), Some("Bearer"));
        assert_eq!(answer.structured(9)?, r#"{"a":1}"#);
        assert_eq!(answer.seqs()?, ["3"]);
        Ok(())
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| {
            let body = r#"{"id":2,"result":{"capabilities":{"tools":{}}}}"#;
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        for line in [
            "FAIL no token: HTTP 200, challenge '' (want 401 and Bearer)",
            "ok   initialize: the server offers tools",
            "FAIL notifications/initialized: HTTP 200",
            "FAIL start_job: {}",
            "mcp e2e FAILED",
        ] {
            assert!(
                sheet.lines.iter().any(|l| l == line),
                "{line}: {:?}",
                sheet.lines
            );
        }
        Ok(())
    }

    #[test]
    fn a_server_that_is_gone_fails_at_the_handshake() -> Result<()> {
        // Nothing listens there. A server that takes the call and is silent would hold each for 180 s.
        let mut sheet = Sheet::new();
        assert_eq!(scenario("http://127.0.0.1:1", &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL initialize: HTTP 000"))
        );
        Ok(())
    }
}
