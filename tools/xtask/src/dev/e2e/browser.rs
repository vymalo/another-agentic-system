//! The browser agent (ADR 0057): a person mentions @browser to the chat, the chat's model asks the
//! browser with `ask_agent` (ADR 0026), and the browser, a folder served by adam-agent beside obscura
//! (a headless browser with an MCP server, its sidecar), opens a page, reads it, takes a screenshot
//! and answers; the chat names what the page says. Then the person asks the browser directly, and the
//! screenshot is a file of the thread (adam-rs ADR 0033).
//!
//! The page is `browser-site` (dev/browser-site/index.html, a lighthouse log): the code and the count
//! the scenario looks for are written there and nowhere else, so an answer that holds them is one the
//! browser read through obscura. The models are scripts (dev/wiremock/model/mappings/browse*.json for
//! the chat's `[mock:browse]`, browser*.json for the browser's own `mock-browse`); the browser,
//! obscura and the page are real. The chat's own remote sub-agent `browser` is another scenario (it
//! needs dev/compose.chat-browser.yaml). The checks:
//! * the agents are listed, chat's capabilities list mentions/v1 and thread-tools/v1, and the
//!   browser's card is read;
//! * the message that mentions @browser: the run ends well, the log holds the mention as sent, one
//!   `ask_started` by `main` at depth 1 and its `ask_finished` `completed` with the page's words, and
//!   the chat's final message names them and the URL;
//! * what the browser's model was sent: five requests, the ask's words, then the results of close
//!   (each task starts from a clean browser), navigate, markdown and screenshot (a shared file, not
//!   bytes); it was offered the browser's allow-listed tools and none the folder leaves out;
//! * the ask's `ask_finished` names the screenshot and the chat's thread keeps none of its bytes
//!   (orchestrator/crates/app/src/dispatcher/ask.rs); the AG-UI stream has `sub-ask-1`;
//! * asked directly (`[mock:shot]`): the log holds one image/png artifact by reference, the API
//!   serves it to the owner, and the browser's final message shows it by its name;
//! * obscura answers a request without its bearer with 401, from inside the browser's own network
//!   namespace (skipped without docker compose);
//! * `mock-model` matched every request.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (dev@example.com),
//! `MOCK_MODEL_URL` (http://127.0.0.1:${MOCK_MODEL_PORT:-8094}), `PAGE_URL` (http://browser-site:8080/,
//! the page as the browser's sidecar reaches it), `TIMEOUT` (120, the seconds to wait for a thread to
//! stop), `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journal of `mock-model` first.

use std::time::{Duration, Instant};

use anyhow::Result;

use super::docker::Docker;
use super::rpc::{Arg, Reply, Rpc, auth_header, events_of};
use super::talk::{asked, or_none, outcome, unmatched, with};
use super::{
    Env, Sheet, finished, head, jq, jqr, require_agents, require_tools, reset_journal, run_message,
    uuid, wait,
};

const MENTIONS: &str = "https://agents.vymalo.com/a2a/extensions/mentions/v1";
const THREAD_TOOLS: &str = "https://agents.vymalo.com/a2a/extensions/thread-tools/v1";
pub(super) const CODE: &str = "Lighthouse code: LH-7731-QUILL";
pub(super) const COUNT: &str = "Ships counted in October: 42";
pub(super) const NO_LOG: &str = r#"{"events":[]}"#;

/// A plain request to obscura with no Authorization header, from inside the browser agent's
/// container, which shares the sidecar's network namespace.
const NO_BEARER: &str = r#"exec 3<>/dev/tcp/127.0.0.1/9223 &&
    printf "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}" >&3 &&
    head -n 1 <&3"#;

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, sheet, &Docker::of(vec!["docker".into()]))
}

fn run_with(env: &Env, sheet: &mut Sheet, docker: &Docker) -> Result<i32> {
    let body = body(env, sheet, docker);
    finished(sheet, body, "browser e2e")
}

struct Stack {
    rpc: Rpc,
    model: String,
    page: String,
    timeout: u64,
}

impl Stack {
    /// One message on the thread, its run read to the end: the frames, `None` when it was not
    /// accepted (said). A browser run outlives the stream (ADR 0082), so it is reopened.
    fn message(
        &self,
        sheet: &mut Sheet,
        agent: &str,
        thread: &str,
        text: &str,
        props: &str,
    ) -> Result<Option<String>> {
        let (code, reply) = run_message(&self.rpc, agent, thread, text, props, self.timeout)?;
        if code != "200" {
            sheet.bad(&format!(
                "runAgent {agent} answered HTTP {code}: {} {}",
                head(&reply.error, 300),
                head(&reply.body, 300)
            ));
            return Ok(None);
        }
        Ok(Some(self.rpc.run_to_end(
            thread,
            &reply.body,
            self.timeout,
        )?))
    }

    /// The checks that the run ended well and the thread `done`.
    fn ended(&self, sheet: &mut Sheet, thread: &str, frames: &str) -> Result<()> {
        sheet.expect(
            "the run stream ended with RUN_FINISHED (success)",
            &outcome(&events_of(frames)?)?,
            "success",
        );
        let state = |reply: &Reply| jqr(".state // empty", &reply.body);
        let limit = wait::Limit::Until(Instant::now() + Duration::from_secs(self.timeout));
        let every = Duration::from_secs(2);
        let (_, reply) = wait::for_thread(&self.rpc, thread, every, limit, |reply| {
            Ok(["done", "blocked", "failed", "cancelled"].contains(&state(reply)?.as_str()))
        })?;
        let state = state(&reply)?;
        sheet.expect("the thread ended done", or_none(&state, "unknown"), "done");
        Ok(())
    }

    fn capabilities(&self, agent: &str) -> Result<String> {
        Ok(self
            .rpc
            .call("getAgentCapabilities", &[Arg::Text("agentId", agent)])?
            .body)
    }
}

fn body(env: &Env, sheet: &mut Sheet, docker: &Docker) -> Result<()> {
    let port = |name: &str, default: &str| format!("http://127.0.0.1:{}", env.or(name, default));
    let base = env.url("BASE_URL", &port("EDGE_PORT", "8080"));
    let header = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
    let stack = Stack {
        rpc: Rpc::new(env, &base, header)?,
        model: env.url("MOCK_MODEL_URL", &port("MOCK_MODEL_PORT", "8094")),
        page: env.or("PAGE_URL", "http://browser-site:8080/"),
        timeout: env.seconds("TIMEOUT", 120)?,
    };
    require_tools(&["curl", "jq"])?;
    require_agents(&stack.rpc, &["chat", "browser"])?;
    sheet.ok("listAgents lists chat and browser");
    sheet.expect(
        "the capabilities of chat list mentions/v1 and thread-tools/v1 (the person may mention the browser, ask_agent can reach the chat)",
        &with(
            &stack.capabilities("chat")?,
            &[("m", MENTIONS), ("t", THREAD_TOOLS)],
            r#"(.custom // {}) | [has($m), has($t)] | join(" ")"#,
        )?,
        "true true",
    );
    sheet.expect(
        "the browser's card is read: its name is Browser",
        &jqr(
            r#".identity.name // "none""#,
            &stack.capabilities("browser")?,
        )?,
        "Browser",
    );
    let reset = reset_journal(&stack.model)?;
    sheet.expect("the journal of mock-model is emptied", &reset, "200");

    let Some((export, live)) = the_chat(&stack, sheet)? else {
        return Ok(());
    };
    browsers_model(&stack, sheet)?;
    chats_model(&stack, sheet)?;
    the_ask(sheet, &export, &live)?;
    asked_directly(&stack, sheet)?;
    the_bearer(sheet, docker)?;
    sheet.expect(
        "mock-model matched every request",
        &unmatched(&stack.model)?,
        "0",
    );
    Ok(())
}

/// The person asks the chat, mentioning @browser: the log, and the events of the run.
fn the_chat(stack: &Stack, sheet: &mut Sheet) -> Result<Option<(String, String)>> {
    let page = &stack.page;
    let thread = uuid()?;
    let text = format!(
        "[mock:browse] [mock:shot] What does {page} say? @browser please read it and show me."
    );
    let start = text.find("@browser").unwrap_or_default();
    let mentions = format!(
        r#"[{{"agentId":"browser","label":"@browser","start":{start},"end":{}}}]"#,
        start + "@browser".len()
    );
    sheet.say(format!("== thread {thread} (chat), mentioning @browser"));
    let props = format!(r#"{{"vymalo.mentions":{mentions}}}"#);
    let Some(frames) = stack.message(sheet, "chat", &thread, &text, &props)? else {
        return Ok(None);
    };
    stack.ended(sheet, &thread, &frames)?;
    let export = stack.rpc.export_or(&thread, NO_LOG)?;
    let (ok, live) = jq(&["-s", "."], &events_of(&frames)?)?;
    let live = if ok { live } else { "[]".into() };

    sheet.say("== the log of the thread (the export)");
    let sorted =
        |program: &str, input: &str| Ok::<_, anyhow::Error>(jq(&["-cS", program], input)?.1);
    sheet.expect(
        "the user_message holds the mention as sent",
        &sorted(
            r#"[.events[] | select(.kind == "user_message")][0].data.mentions"#,
            &export,
        )?,
        &sorted(".", &mentions)?,
    );
    let read = |program: &str| jqr(program, &export);
    sheet.expect(
        "one ask_started: the browser, ask 1, step ask-1, by main at depth 1, attributed to the chat",
        &read(r#"[.events[] | select(.kind == "ask_started")] | map("\(.data.agent):\(.data.ask):\(.data.stepId):\(.data.by):\(.data.depth):\(.actor.name)") | join(" ")"#)?,
        "browser:1:ask-1:main:1:chat",
    );
    let open = format!("Open {page},");
    sheet.expect(
        "the ask's text is the model's request: open the page the person named",
        &with(
            &export,
            &[("open", &open)],
            r#"[.events[] | select(.kind == "ask_started")] | .[0].data.text // "" | startswith($open)"#,
        )?,
        "true",
    );
    sheet.expect(
        "its ask_finished is completed, attributed to the browser",
        &read(r#"[.events[] | select(.kind == "ask_finished")] | map("\(.data.state):\(.actor.name)") | join(" ")"#)?,
        "completed:browser",
    );
    let said = read(r#"[.events[] | select(.kind == "ask_finished")][0].data.text // """#)?;
    sheet.say(format!("the browser said: {}", or_none(&said, "<nothing>")));
    sheet.check(
        names(&said, &[CODE, COUNT]),
        "the browser's answer holds the page's code and count (words that exist only on the page)",
        &format!("the browser's answer does not hold '{CODE}' and '{COUNT}'"),
    );
    sheet.check(
        said.contains(page.as_str()),
        "the browser's answer names the page's URL",
        &format!("the browser's answer does not name {page}"),
    );
    let mut answer = read(
        r#"[.events[] | select(.kind == "agent_message" and .data.final == true) | .data.text] | last // empty"#,
    )?;
    if answer.is_empty() {
        answer = read(
            r#"[.events[] | select(.kind == "agent_status" and .data.state == "completed") | .data.detail] | last // empty"#,
        )?;
    }
    sheet.say(format!("the chat said: {}", or_none(&answer, "<nothing>")));
    sheet.check(
        names(&answer, &[CODE, COUNT, &format!("Source: {page}")]),
        "the chat's final message names the page's code, its count and its URL",
        &format!("the chat's final message does not name '{CODE}', '{COUNT}' and 'Source: {page}'"),
    );
    Ok(Some((export, live)))
}

/// Whether `text` holds each of `parts`, one after the other.
pub(super) fn names(text: &str, parts: &[&str]) -> bool {
    let mut rest = text;
    parts.iter().all(|part| {
        rest.split_once(part)
            .map(|(_, after)| rest = after)
            .is_some()
    })
}

/// What the browser's model was sent (mock-browse).
fn browsers_model(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== what the browser's model was sent (mock-browse)");
    let requests = asked(&stack.model, "mock-browse")?;
    let read = |program: &str| jqr(program, &requests);
    sheet.expect(
        "five model requests: the ask, then the results of close, navigate, markdown and screenshot",
        &read("length")?,
        "5",
    );
    sheet.expect(
        "the first ends with the ask's words",
        &with(
            &requests,
            &[("open", &format!("Open {},", stack.page))],
            r#".[0].messages[-1] | "\(.role):\(.content | tostring | contains($open))""#,
        )?,
        "user:true",
    );
    sheet.expect(
        "each later one ends with the result of the call before it: browser-call-1 to browser-call-4",
        &read(r#"[.[1:][] | .messages[-1] | if .role == "tool" then .tool_call_id else "none" end] | join(" ")"#)?,
        "browser-call-1 browser-call-2 browser-call-3 browser-call-4",
    );
    sheet.expect(
        "the task started from a clean browser: browser_close answered first",
        &read(r#".[1].messages[-1].content | tostring | test("closed"; "i")"#)?,
        "true",
    );
    sheet.expect(
        "obscura opened the page: the navigate result has its title",
        &read(r#".[2].messages[-1].content | tostring | contains("Harbour Lighthouse Log")"#)?,
        "true",
    );
    sheet.expect(
        "obscura read the page: the markdown result holds its code and count",
        &with(
            &requests,
            &[("c", CODE), ("n", COUNT)],
            ".[3].messages[-1].content | tostring | (contains($c) and contains($n))",
        )?,
        "true",
    );
    sheet.expect(
        "obscura took a screenshot and it was shared as a file of the browser's run: the model read the shared line, not the bytes (adam-rs ADR 0033)",
        &read(r#".[4].messages[-1].content | tostring | test("^Shared browser_screenshot-[0-9a-f]{8}[.]png [(][^)]*, image/png[)][.] To show it in your answer, write !\\[")"#)?,
        "true",
    );
    sheet.expect(
        "and it is no longer described as an image not included",
        &read(r#".[4].messages[-1].content | tostring | contains("[image not included")"#)?,
        "false",
    );
    let offered = read(r#"[.[0].tools // [] | .[].function.name] | join(" ")"#)?;
    let offers = |tool: &str| offered.split(' ').any(|name| name == tool);
    let listed = |tools: &[&str], wanted: bool| -> String {
        tools
            .iter()
            .filter(|tool| offers(tool) == wanted)
            .map(|tool| format!(" {tool}"))
            .collect()
    };
    let missing = listed(
        &[
            "browser__browser_close",
            "browser__browser_navigate",
            "browser__browser_markdown",
            "browser__browser_snapshot",
            "browser__browser_screenshot",
        ],
        false,
    );
    sheet.check(
        missing.is_empty(),
        "the browser's model was offered the browser's tools (close, navigate, markdown, snapshot, screenshot)",
        &format!("not offered:{missing} (offered: {offered})"),
    );
    let extra = listed(
        &[
            "browser__browser_evaluate",
            "browser__browser_set_cookie",
            "browser__browser_get_cookies",
            "browser__browser_storage_state",
            "browser__browser_set_storage_state",
            "browser__browser_fill_form",
            "questions",
            "show",
        ],
        true,
    );
    sheet.check(
        extra.is_empty(),
        "and none the folder leaves out (evaluate, cookies, storage state, the bulk form fill, questions, show)",
        &format!("offered although left out:{extra}"),
    );
    Ok(())
}

/// What the chat's model was sent (mock-persona).
fn chats_model(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== what the chat's model was sent (mock-persona)");
    let requests = asked(&stack.model, "mock-persona")?;
    sheet.expect(
        "two model requests: the ask and the answer",
        &jqr("length", &requests)?,
        "2",
    );
    sheet.expect(
        "the chat's model was offered ask_agent",
        &jqr(
            r#"[.[0].tools // [] | .[].function.name] | index("ask_agent") != null"#,
            &requests,
        )?,
        "true",
    );
    sheet.expect(
        "its second request ends with the browser's answer (browse-ask-1, the code in it)",
        &with(
            &requests,
            &[("c", CODE)],
            r#".[1].messages[-1] | "\(.tool_call_id):\(.content | tostring | contains($c))""#,
        )?,
        "browse-ask-1:true",
    );
    Ok(())
}

/// The screenshot, named by the ask, and what a live viewer reads.
fn the_ask(sheet: &mut Sheet, export: &str, live: &str) -> Result<()> {
    sheet.say("== the screenshot, named by the ask");
    sheet.expect(
        "ask_finished names one image/png file, the browser's screenshot (named, not kept: an asked agent's bytes are not the thread's)",
        &jqr(
            r#"[.events[] | select(.kind == "ask_finished")][0].data.artifacts // [] | map(select(.mimeType == "image/png" and (.name | test("^browser_screenshot-[0-9a-f]{8}[.]png$")))) | length"#,
            export,
        )?,
        "1",
    );
    sheet.expect(
        "and the chat's thread keeps no file of it",
        &jqr(
            r#"[.events[] | select(.kind == "artifact" and .data.file != null)] | length"#,
            export,
        )?,
        "0",
    );
    sheet.say("== what a live viewer reads (the AG-UI stream)");
    sheet.expect(
        "SUBAGENT_STARTED sub-ask-1, named browser, under the chat's own invocation",
        &jqr(
            r#"([.[] | select(.type == "SUBAGENT_STARTED" and (.subagentRunId | startswith("sub-ask-") | not))][0].subagentRunId) as $p
     | [.[] | select(.type == "SUBAGENT_STARTED" and (.subagentRunId | startswith("sub-ask-")))] | map("\(.subagentRunId):\(.name):\(.parentSubagentRunId == $p)") | join(" ")"#,
            live,
        )?,
        "sub-ask-1:browser:true",
    );
    sheet.expect(
        "and it ends SUBAGENT_FINISHED completed",
        &jqr(
            r#"[.[] | select(.type == "SUBAGENT_FINISHED" and .subagentRunId == "sub-ask-1") | .result.state] | join(" ")"#,
            live,
        )?,
        "completed",
    );
    Ok(())
}

/// The person asks the browser itself: its screenshot is a file of the thread.
fn asked_directly(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let thread = uuid()?;
    sheet.say(format!(
        "== thread {thread} (browser), asked directly for a screenshot"
    ));
    let text = format!(
        "[mock:shot] Open {} and show me what it looks like.",
        stack.page
    );
    let Some(frames) = stack.message(sheet, "browser", &thread, &text, "{}")? else {
        return Ok(());
    };
    stack.ended(sheet, &thread, &frames)?;
    let export = stack.rpc.export_or(&thread, NO_LOG)?;
    let files = jq(
        &[
            "-c",
            r#"[.events[] | select(.kind == "artifact" and .data.file != null)]"#,
        ],
        &export,
    )?
    .1;
    let read = |program: &str| jqr(program, &files);
    sheet.expect(
        "the log holds one artifact with a file: an image/png named browser_screenshot-<hash>.png, of a nonzero size, attributed to the browser",
        &read(r#"map("\(.data.mimeType):\(.data.file.filename | test("^browser_screenshot-[0-9a-f]{8}[.]png$")):\(.data.file.size > 0):\(.actor.name)") | join(" ")"#)?,
        "image/png:true:true:browser",
    );
    sheet.expect(
        "the artifact event is a reference, with no bytes, text or link",
        &read("all(.[]; .data.text == null and .data.uri == null and ((.data | tojson | length) < 600))")?,
        "true",
    );
    let name = read(r#".[0].data.file.filename // """#)?;
    let sha = read(r#".[0].data.file.sha256 // """#)?;
    let size = read(".[0].data.file.size // 0")?;
    let shot = stack.rpc.file(
        "readArtifact",
        &[Arg::Text("threadId", &thread), Arg::Text("sha256", &sha)],
    )?;
    let png = if shot.code == "200" && shot.bytes.starts_with(b"\x89PNG") {
        "PNG"
    } else {
        "none"
    };
    let got = if shot.code == "200" {
        shot.bytes.len()
    } else {
        0
    };
    sheet.expect(
        "the API serves it to the owner: a PNG of the size the log says",
        &format!("{png}:{got}"),
        &format!("PNG:{size}"),
    );
    let said = jqr(
        r#"[.events[] | select(.kind == "agent_message" and .data.final == true) | .data.text] | last // empty"#,
        &export,
    )?;
    let shown = format!("]({})", or_none(&name, "none"));
    sheet.check(
        said.contains(&shown),
        &format!("the browser's answer shows the screenshot by its file name ({name})"),
        &format!(
            "the browser's answer does not show '{shown}': {}",
            or_none(&said, "<nothing>")
        ),
    );
    Ok(())
}

fn the_bearer(sheet: &mut Sheet, docker: &Docker) -> Result<()> {
    sheet.say("== obscura's bearer");
    let running = docker.found()
        && docker
            .said(&["compose", "ps", "--status", "running", "--services"])?
            .lines()
            .any(|service| service == "browser");
    if !running {
        sheet.say("skip docker compose with a running browser service is not available here: the bearer check needs it");
        return Ok(());
    }
    let line = docker.said(&["compose", "exec", "-T", "browser", "bash", "-c", NO_BEARER])?;
    sheet.expect(
        "obscura refuses a request without its bearer",
        line.trim_end_matches('\r'),
        "HTTP/1.1 401 Unauthorized",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("MOCK_MODEL_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        let docker = r#"case "$*" in *" ps "*) echo browser ;; *) echo "HTTP/1.1 200 OK" ;; esac"#;
        let docker = ["sh", "-c", docker, "docker"].map(String::from).to_vec();
        run_with(&env, sheet, &Docker::of(docker))
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"chat"},{"id":"browser"}]"#
            } else if path.ends_with("runAgent") {
                r#"[{"kind":"event","event":{"type":"RUN_FINISHED"}}]"#
            } else {
                r#"{"state":"failed"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        for line in [
            "FAIL the browser's card is read: its name is Browser: expected 'Browser', got 'none'",
            "FAIL the thread ended done: expected 'done', got 'failed'",
            "FAIL obscura refuses a request without its bearer",
            "browser e2e FAILED",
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
    fn a_stack_that_never_answers_ends_with_2() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(started.elapsed() < Duration::from_secs(10));
        Ok(())
    }
}
