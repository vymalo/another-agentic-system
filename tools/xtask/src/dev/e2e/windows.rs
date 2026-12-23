//! The window tools (ADR 0092, slice 3, docs/api/windows-v1.md): the chat's scripted model opens a
//! window, looks at it and closes it through the tools the orchestrator serves on the thread's own
//! endpoint, on the FAKE adapter (made-up frames, no network). The agent is `chat` (adam-agent, a
//! folder, on the scripted `mock-model`); nothing here talks to the fake adapter but through the
//! orchestrator and the edge.
//!
//! `cargo xtask dev e2e windows` needs the `app` profile (`docker compose --profile app up -d --build
//! --wait`), with an orchestrator built with the Cargo feature `window-fake` (`ORCH_FEATURES` of
//! compose.yaml, and the build-args of the coder-e2e workflow). One without it serves no window tools
//! and its `getConfig` has no `windows`: the scenario says so and stops, a SKIP (exit 77) on a
//! machine, a failure when `CI` or `GITHUB_ACTIONS` is set or with `REQUIRE_WINDOWS=1`.
//!
//! The model of `chat` is `mock-persona` (dev/wiremock/model): a message with `[mock:window]` selects
//! the script, which, once `window_open` is among the tools it was offered, calls it on
//! `http://93.184.216.34/` (a public address: the fake adapter judges it as a real one must), then
//! `window_look` and `window_close` on the window the open result names (read from the requests the
//! agent sends back), then says it is done. The checks:
//! * `getConfig` says `windows: {adapters: ["fake"]}` (ADR 0092 decision 8), and the capabilities of
//!   `chat` list thread-tools/v1;
//! * the run ends with RUN_FINISHED, the thread `done`, and the answer is the script's;
//! * the model was offered the four tools beside the built-ins, and was asked five times;
//! * THE CHAIN, read from the requests the model was sent: the result of `window_open` names a window
//!   (`w-<n>`) and a frame handed over BY REFERENCE (`artifact:`, never the bytes); `window_look` on
//!   that window gave the frame back; `window_close` on the same window answered `{"closed":true}`.
//!
//! The tools, their errors, the refusal of an asked agent and the counting adapter are the Rust tests
//! (orchestrator/crates/surface-thread-tools/tests/windows.rs); this is the same chain on the stack.
//!
//! It EMPTIES the request journal of `mock-model` first, so run it on a stack you are not in the
//! middle of another scenario on. Variables (defaults match compose.yaml on one machine): `BASE_URL`,
//! `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com), `MOCK_MODEL_URL`, `MOCK_MODEL_PORT` (8094),
//! `TIMEOUT` (120, the seconds to wait for a thread to stop), `RPC_TIMEOUT` (60).

use anyhow::Result;

use super::rpc::{Arg, Rpc};
use super::scene::{
    capabilities, give_up, mock, not_answered, outcome, person, show, stop, verdict, wait_for,
};
use super::{
    Env, Sheet, Stop, empty_journal, fetch, head, jq, jq_or, jqr, require_agents, require_tools,
    run_message, uuid,
};

const TOOLS_URI: &str = "https://agents.vymalo.com/a2a/extensions/thread-tools/v1";

struct Config {
    rpc: Rpc,
    model: String,
    timeout: u64,
    /// A build without the feature is a failure, not a skip.
    required: bool,
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    verdict(sheet, body, "windows e2e")
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let config = Config {
        rpc: person(env, &env.or("AUTH_EMAIL", "dev@example.com"))?,
        model: mock(env, "MOCK_MODEL_URL", "MOCK_MODEL_PORT", "8094"),
        timeout: env.seconds("TIMEOUT", 120)?,
        required: env.get("CI").is_some()
            || env.get("GITHUB_ACTIONS").is_some()
            || env.get("REQUIRE_WINDOWS").as_deref() == Some("1"),
    };
    require_tools(&["curl", "jq"])?;
    require_agents(&config.rpc, &["chat"])?;
    the_deployment(&config, sheet)?;
    empty_journal(sheet, &config.model)?;
    the_run(&config, sheet)?;
    the_chain(&config, sheet)
}

fn the_deployment(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== getConfig");
    let reply = config.rpc.call("getConfig", &[])?;
    if !reply.ok() {
        let what = format!(
            "getConfig: {} {}",
            head(&reply.error, 300),
            head(&reply.body, 300)
        );
        return give_up(sheet, &what);
    }
    let adapters = jq(&["-c", ".windows.adapters // empty"], &reply.body)?.1;
    if adapters.is_empty() {
        let why = "getConfig has no `windows`: this orchestrator was not built with the Cargo feature window-fake (ORCH_FEATURES=window-fake, see the header)";
        // A skipped scenario is not a passing one: where it is required the missing feature fails.
        if config.required {
            return stop(1, &format!("FAIL {why}"));
        }
        sheet.say(format!("SKIP  {why}"));
        return Err(Stop(77).into());
    }
    sheet.expect(
        "the deployment says it serves windows, on the fake adapter",
        &adapters,
        r#"["fake"]"#,
    );
    sheet.expect(
        "the capabilities of chat list thread-tools/v1 (the agent is given the endpoint the tools are on)",
        &show(
            &capabilities(&config.rpc, "chat", "{}")?,
            &[Arg::Text("u", TOOLS_URI)],
            "(.custom // {}) | has($u)",
        )?,
        "true",
    );
    Ok(())
}

fn the_run(config: &Config, sheet: &mut Sheet) -> Result<()> {
    let thread = uuid()?;
    sheet.say(format!(
        "== a run on thread {thread} (chat): open a window, look at it, close it"
    ));
    let (code, reply) = run_message(
        &config.rpc,
        "chat",
        &thread,
        "[mock:window] Open a page, look at it and close it.",
        "{}",
        config.timeout,
    )?;
    if code != "200" {
        return not_answered(sheet, "chat", &code, &reply);
    }
    sheet.expect(
        "the run stream ended with RUN_FINISHED (success)",
        &outcome(&reply.body)?,
        "success",
    );
    sheet.expect(
        "the thread ended done (a chat answers, it does not wait)",
        &wait_for(&config.rpc, &thread, &["done", "blocked"], config.timeout)?,
        "done",
    );
    let export = config.rpc.export_or(&thread, r#"{"events":[]}"#)?;
    let answer = jqr(
        r#"[.events[] | select(.kind == "agent_message" and .data.final == true) | .data.text] | last // empty"#,
        &export,
    )?;
    sheet.say(format!(
        "the chat said: {}",
        if answer.is_empty() {
            "<nothing>"
        } else {
            &answer
        }
    ));
    if answer.starts_with("I opened a window, looked at it and closed it.") {
        sheet.ok("the answer is the script's: it opened, looked and closed");
    } else if answer.contains("No window tools are offered") {
        sheet.bad("the chat says no window tool is offered: the grant did not reach the agent, or the endpoint does not list the tools");
    } else {
        sheet.bad(r#"the answer is not "I opened a window, looked at it and closed it." (the chain stopped early)"#);
    }
    Ok(())
}

/// The bodies of the requests the model got for `mock-persona`, the oldest first (WireMock's journal
/// lists the newest first); an empty list when the journal is not read.
pub(super) fn persona_requests(model: &str) -> Result<String> {
    let journal = fetch(&format!("{model}/__admin/requests"))?;
    let (ok, requests) = jq(
        &[
            "-c",
            r#"[.requests | reverse | .[].request.body | fromjson? | select(.model == "mock-persona")]"#,
        ],
        &journal,
    )?;
    Ok(if ok && !requests.is_empty() {
        requests
    } else {
        "[]".into()
    })
}

pub(super) fn unmatched(sheet: &mut Sheet, model: &str) -> Result<()> {
    let journal = fetch(&format!("{model}/__admin/requests/unmatched"))?;
    let count = jq_or(".requests | length", &journal, "?")?;
    sheet.expect("mock-model matched every request", &count, "0");
    Ok(())
}

/// The content of the last tool result of request `n`.
fn result_of(requests: &str, n: &str) -> Result<String> {
    show(
        requests,
        &[Arg::Json("n", n)],
        r#"[.[$n].messages[] | select(.role == "tool") | .content] | last // empty"#,
    )
}

/// The name of the last call of request `n`, and its argument `member`.
fn call_of(requests: &str, n: &str, member: &str) -> Result<String> {
    show(
        requests,
        &[Arg::Json("n", n), Arg::Text("member", member)],
        r#"[.[$n].messages[] | select(.role == "assistant" and (.tool_calls // []) != []) | .tool_calls[0].function] | last // {}
    | [.name, (.arguments | fromjson | .[$member])] | join(" ")"#,
    )
}

fn the_chain(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== what the model was sent");
    let sent = persona_requests(&config.model)?;
    sheet.expect(
        "five model requests: the load, the open, the look, the close and the words",
        &jqr("length", &sent)?,
        "5",
    );
    sheet.expect(
        "the model was offered the four window tools",
        &jqr(
            r#"[.[1].tools // [] | .[].function.name | select(startswith("window_"))] | sort | join(" ")"#,
            &sent,
        )?,
        "window_act window_close window_look window_open",
    );

    let opened = result_of(&sent, "2")?;
    let window = jqr(".window // empty", &opened)?;
    sheet.check(
        window.starts_with("w-"),
        &format!("the result of window_open names a window ({window})"),
        &format!(
            "the result of window_open names no window (tool message: '{}')",
            head(&opened, 200)
        ),
    );
    let frame = jqr(".frame.url // empty", &opened)?;
    sheet.check(
        frame.starts_with("artifact:"),
        &format!("its frame is handed over by reference ({frame}), not as bytes"),
        &format!("its frame is not an artifact reference (frame.url: '{frame}')"),
    );
    sheet.expect(
        "the first call was window_open on the public address",
        &call_of(&sent, "2", "url")?,
        "window_open http://93.184.216.34/",
    );
    sheet.expect(
        "the second call was window_look on that window",
        &call_of(&sent, "3", "window")?,
        &format!("window_look {window}"),
    );
    sheet.expect(
        "window_look gave a frame back, the one of the window (the same reference: a look changes nothing)",
        &jqr(".frame.url // empty", &result_of(&sent, "3")?)?,
        &frame,
    );
    sheet.expect(
        "the third call was window_close on the same window",
        &call_of(&sent, "4", "window")?,
        &format!("window_close {window}"),
    );
    sheet.expect(
        "window_close answered closed",
        &jq(&["-c", "."], &result_of(&sent, "4")?)?.1,
        r#"{"closed":true}"#,
    );
    let bytes = sent.lines().filter(|l| l.contains("base64")).count();
    sheet.expect(
        "no frame was sent to the model as bytes (no base64 in what it was sent)",
        &bytes.to_string(),
        "0",
    );
    unmatched(sheet, &config.model)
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

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"chat"}]"#
            } else if path.contains("runAgent") {
                "[]"
            } else {
                r#"{"state":"done","windows":{"adapters":["fake"]}}"#
            };
            (200, body.into())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        let last = sheet.lines.last().map(String::as_str);
        assert_eq!(last, Some("windows e2e FAILED"), "{:?}", sheet.lines);
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_ends_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
        Ok(())
    }
}
