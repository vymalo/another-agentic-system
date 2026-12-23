//! The chat's remote sub-agent `browser` (ADR 0057; adam-rs ADR 0033): what the chart renders with
//! `browser.chatSubagent: true`. The chat's folder has a sub-agent file with `a2a:` the browser's
//! card, `auth: bearer:BROWSER_A2A_TOKEN` and `files: true` (dev/agents/browser/chat-subagent.md), so
//! the chat's model may start `browser` with `subagent_start` (adam-rs ADR 0089 slice C4). A round is
//! a task of the browser agent (adam-agent beside obscura), whose screenshot is a file of the
//! browser's run. Since C4 a remote subagent's round describes each file of the answer in a line and
//! shares none (`files: true` has no effect, adam-rs logs a warning), so the screenshot stays with the
//! browser: the chat names it and the chat's thread holds no file.
//!
//! No mention and no `ask_agent`: the chat asks the browser itself, over plain http inside the compose
//! network (`A2A_ALLOW_INSECURE_REMOTES`). The models are scripts: `[mock:browse]
//! [mock:browser-tool]` of `mock-persona` (dev/wiremock/model/mappings/browse-subagent*.json) and the
//! browser's own `mock-browse` (browser*.json); the browser, obscura and the page are real.
//!
//! It needs the stack with the override:
//!
//!     docker compose -f compose.yaml -f dev/compose.chat-browser.yaml --profile app up -d --build --wait
//!     cargo xtask dev e2e chat-browser
//!
//! Without it the chat's prompt names no helper `browser`, and the scenario stops at the first check
//! that says so. The checks:
//! * listAgents lists `chat` and `browser`;
//! * the person's message names the page and asks to see it, mentioning nobody: the run ends
//!   RUN_FINISHED (success) and the thread `done` (the chat reads the remote task every 60 s, adam's
//!   default, so the run takes about a minute);
//! * the chat's model was offered `subagent_start`, with `browser` among the helpers its prompt names,
//!   and no `ask_agent`; two requests, the second ending with the result of `browser-sub-1`: the
//!   browser's words and its screenshot named, with no line of a file shared in the chat's run;
//! * the browser's model (`mock-browse`) got five requests, the first the chat's message, the fifth the
//!   result of its screenshot, shared in the browser's run;
//! * the chat thread's log holds no artifact with a file and no `ask_started`, and the run's AG-UI
//!   frames carry no `vymalo.artifact`;
//! * the chat's final message names the page's code, count and URL and the screenshot the browser
//!   kept, and shows no picture;
//! * `mock-model` matched every request.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (dev@example.com),
//! `MOCK_MODEL_URL` (http://127.0.0.1:${MOCK_MODEL_PORT:-8094}), `PAGE_URL` (http://browser-site:8080/,
//! the page as the browser's sidecar reaches it), `TIMEOUT` (240, the seconds to wait for the run: the
//! chat's first look at the remote task is 60 s after it asks), `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journal of `mock-model` first.

use std::time::Duration;

use anyhow::Result;

use super::browser::{CODE, COUNT, NO_LOG, names};
use super::rpc::{Rpc, auth_header, events_of};
use super::talk::{asked, or_none, outcome, unmatched, with};
use super::{
    Env, Sheet, finished, head, jq, jqr, require_agents, require_tools, reset_journal, run_message,
    uuid, wait_state,
};

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "chat-browser e2e")
}

struct Stack {
    rpc: Rpc,
    model: String,
    page: String,
    timeout: u64,
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let port = |name: &str, default: &str| format!("http://127.0.0.1:{}", env.or(name, default));
    let base = env.url("BASE_URL", &port("EDGE_PORT", "8080"));
    let header = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
    let stack = Stack {
        rpc: Rpc::new(env, &base, header)?,
        model: env.url("MOCK_MODEL_URL", &port("MOCK_MODEL_PORT", "8094")),
        page: env.or("PAGE_URL", "http://browser-site:8080/"),
        timeout: env.seconds("TIMEOUT", 240)?,
    };
    require_tools(&["curl", "jq"])?;
    require_agents(&stack.rpc, &["chat", "browser"])?;
    sheet.ok("listAgents lists chat and browser");
    let reset = reset_journal(&stack.model)?;
    sheet.expect("the journal of mock-model is emptied", &reset, "200");

    let thread = uuid()?;
    sheet.say(format!(
        "== thread {thread} (chat), the chat's own sub-agent browser"
    ));
    let text = format!(
        "[mock:browse] [mock:browser-tool] [mock:shot] What does {} look like? Ask the browser and show me.",
        stack.page
    );
    let (code, reply) = run_message(&stack.rpc, "chat", &thread, &text, "{}", stack.timeout)?;
    if code != "200" {
        sheet.bad(&format!(
            "runAgent chat answered HTTP {code}: {} {}",
            head(&reply.error, 300),
            head(&reply.body, 300)
        ));
        return Ok(());
    }
    // A stream that ends is not a run that ended: the orchestrator ends every stream after a minute
    // (ADR 0082), and the chat's run takes about that long.
    let frames = stack.rpc.run_to_end(&thread, &reply.body, stack.timeout)?;
    let events = events_of(&frames)?;

    let Some(shot) = the_chats_model(&stack, sheet, &thread, &events)? else {
        return Ok(());
    };
    the_browsers_model(&stack, sheet)?;
    the_log(&stack, sheet, &thread, &events, &shot)?;
    sheet.expect(
        "mock-model matched every request",
        &unmatched(&stack.model)?,
        "0",
    );
    Ok(())
}

/// What the chat's model was sent (mock-persona), and how the run ended: the name of the screenshot
/// the round's report names. `None` when the stack runs without the override.
fn the_chats_model(
    stack: &Stack,
    sheet: &mut Sheet,
    thread: &str,
    events: &str,
) -> Result<Option<String>> {
    sheet.say("== what the chat's model was sent (mock-persona)");
    let requests = asked(&stack.model, "mock-persona")?;
    let offered = jqr(
        r#"[.[0].tools // [] | .[].function.name] | join(" ")"#,
        &requests,
    )?;
    let offers = |tool: &str| offered.split(' ').any(|name| name == tool);
    let prompt = jqr(r#".[0].messages[0].content // """#, &requests)?;
    let helpers = prompt
        .lines()
        .find(|line| line.contains("The helpers you can start a session on:"))
        .unwrap_or_default();
    sheet.check(
        offers("subagent_start"),
        "the chat's model was offered subagent_start",
        &format!(
            "the chat's model was not offered subagent_start (tools: {})",
            or_none(&offered, "none")
        ),
    );
    if !helpers.contains("`browser`") {
        sheet.bad(&format!(
            "the chat's prompt does not name the helper browser ('{}'): is the stack up with -f dev/compose.chat-browser.yaml?",
            or_none(helpers, "no helpers line")
        ));
        return Ok(None);
    }
    sheet.ok("the chat's prompt names its sub-agent browser among the helpers it may start");
    sheet.check(
        !offers("ask_agent"),
        "and no ask_agent: nobody was mentioned, the chat asks the browser itself",
        &format!(
            "the chat's model was offered ask_agent, but nobody was mentioned (tools: {offered})"
        ),
    );
    sheet.expect(
        "the run stream ended with RUN_FINISHED (success)",
        &outcome(events)?,
        "success",
    );
    let state = wait_state(&stack.rpc, thread, Duration::from_secs(2), stack.timeout)?;
    sheet.expect("the thread ended done", &state, "done");
    let requests = asked(&stack.model, "mock-persona")?;
    let read = |program: &str| jqr(program, &requests);
    sheet.expect(
        "two model requests: the start of browser and the answer",
        &read("length")?,
        "2",
    );
    sheet.expect(
        "the second ends with the result of browser-sub-1, which holds the page's code",
        &with(
            &requests,
            &[("c", CODE)],
            r#".[1].messages[-1] | "\(.tool_call_id):\(.content | tostring | contains($c))""#,
        )?,
        "browser-sub-1:true",
    );
    sheet.expect(
        "and it names the browser's screenshot (browser_screenshot-<hash>.png), shared in no line of the chat's run",
        &read(r#".[1].messages[-1].content | tostring | [test("browser_screenshot-[0-9a-f]{8}[.]png"), (test("Shared browser_screenshot") | not)] | map(tostring) | join(" ")"#)?,
        "true true",
    );
    Ok(Some(read(
        r#".[1].messages[-1].content | tostring | [match("browser_screenshot-[0-9a-f]{8}[.]png").string] | first // """#,
    )?))
}

/// What the browser's model was sent (mock-browse).
fn the_browsers_model(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== what the browser's model was sent (mock-browse)");
    let requests = asked(&stack.model, "mock-browse")?;
    sheet.expect(
        "five model requests: the chat's message, then the results of close, navigate, markdown and screenshot",
        &jqr("length", &requests)?,
        "5",
    );
    sheet.expect(
        "the first ends with the chat's message: open the page, take a screenshot",
        &with(
            &requests,
            &[("open", &format!("Open {},", stack.page))],
            r#".[0].messages[-1] | "\(.role):\(.content | tostring | (startswith($open) and contains("Take a screenshot")))""#,
        )?,
        "user:true",
    );
    sheet.expect(
        "the fifth ends with the screenshot, shared as a file of the browser's run",
        &jqr(
            r#".[4].messages[-1].content | tostring | test("^Shared browser_screenshot-[0-9a-f]{8}[.]png ")"#,
            &requests,
        )?,
        "true",
    );
    Ok(())
}

/// The chat thread's log, and the chat's last words.
fn the_log(stack: &Stack, sheet: &mut Sheet, thread: &str, events: &str, shot: &str) -> Result<()> {
    sheet.say("== the chat thread's log (the export)");
    let export = stack.rpc.export_or(thread, NO_LOG)?;
    let (ok, live) = jq(&["-s", "."], events)?;
    let live = if ok { live } else { "[]".into() };
    sheet.expect(
        "no ask_started: the chat asked its own sub-agent, not the orchestrator",
        &jqr(
            r#"[.events[] | select(.kind == "ask_started")] | length"#,
            &export,
        )?,
        "0",
    );
    // A remote subagent's round shares no file, so nothing of the browser's run reaches the thread.
    sheet.expect(
        "no artifact with a file in the chat's thread: the screenshot stays with the browser (adam-rs ADR 0089 C4)",
        &jqr(
            r#"[.events[] | select(.kind == "artifact" and .data.file != null)] | length"#,
            &export,
        )?,
        "0",
    );
    sheet.expect(
        "and no vymalo.artifact in the run's AG-UI frames",
        &jqr(
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact")] | length"#,
            &live,
        )?,
        "0",
    );
    let answer = jqr(
        r#"[.events[] | select(.kind == "agent_message" and .data.final == true) | .data.text] | last // empty"#,
        &export,
    )?;
    sheet.say(format!("the chat said: {}", or_none(&answer, "<nothing>")));
    let source = format!("Source: {}", stack.page);
    sheet.check(
        names(&answer, &[CODE, COUNT, &source]),
        "the chat's final message names the page's code, its count and its URL",
        &format!("the chat's final message does not name '{CODE}', '{COUNT}' and '{source}'"),
    );
    if answer.contains("](") {
        sheet.bad("the chat's final message shows a picture, but no file of the browser's reached the chat");
    } else {
        sheet.check(
            answer.contains(or_none(shot, "<no screenshot named>")),
            &format!("and names the screenshot the browser kept ({shot}), with no picture"),
            &format!(
                "the chat's final message does not name the screenshot '{}'",
                or_none(shot, "<none named in the report>")
            ),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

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
        run(&env, sheet)
    }

    fn stack(prompt: &'static str) -> Result<String> {
        answering(move |_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"chat"},{"id":"browser"}]"#.to_string()
            } else if path.ends_with("runAgent") {
                r#"[{"kind":"event","event":{"type":"RUN_FINISHED"}}]"#.to_string()
            } else if path.ends_with("/__admin/requests") {
                format!(
                    r#"{{"requests":[{{"request":{{"body":"{{\"model\":\"mock-persona\",\"messages\":[{{\"content\":\"{prompt}\"}}]}}"}}}}]}}"#
                )
            } else {
                r#"{"state":"failed"}"#.to_string()
            };
            (200, body)
        })
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = stack("The helpers you can start a session on: `browser`")?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        for line in [
            "FAIL the thread ended done: expected 'done', got 'failed'",
            "FAIL two model requests: the start of browser and the answer: expected '2', got '1'",
            "FAIL the chat's final message does not name the screenshot '<none named in the report>'",
            "chat-browser e2e FAILED",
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
    fn a_stack_without_the_override_stops_at_the_prompt() -> Result<()> {
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&stack("no helper")?, &mut sheet)?, 1);
        let last = &sheet.lines[sheet.lines.len() - 2];
        assert!(last.contains("dev/compose.chat-browser.yaml"), "{last}");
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
