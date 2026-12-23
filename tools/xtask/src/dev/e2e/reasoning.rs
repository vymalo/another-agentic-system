//! A model's reasoning on its way to the screen (ADR 0044, adam-rs ADR 0020): the agent's model
//! writes `reasoning_content` before its answer, the agent sends it as `text-stream/v1` chunks marked
//! `kind: "reasoning"`, the orchestrator relays them live and logs the reasoning once, and the AG-UI
//! stream carries it as a reasoning span before the words of the turn. The agent is `chat`:
//! `adam-agent` from the coder's pinned image on the scripted `mock-persona`, whose `[mock:think]`
//! script (dev/wiremock/model/mappings/persona-think*.json, ours) streams three pieces of
//! `reasoning_content` and then three of the answer.
//!
//! `cargo xtask dev e2e reasoning` needs the `app` profile (`docker compose --profile app up -d
//! --build --wait`). The pinned image must be at an adam-rs revision that has ADR 0020
//! (dev/coder/UPSTREAM): an older agent sends no reasoning, and the scenario says so in its first
//! failing check rather than failing on something later.
//!
//! It speaks AG-UI, as the web does (docs/api/agui/words/reasoning.md): one runAgent chat with a
//! message that carries `[mock:think]`. The checks:
//! * the capabilities of `chat` list text-stream/v1 (the orchestrator reads reasoning only from an
//!   agent that lists it, ADR 0008);
//! * the run ends with RUN_FINISHED success and the thread `done`;
//! * the run stream has the five reasoning events of one id, in the order AG-UI requires
//!   (REASONING_START, REASONING_MESSAGE_START, REASONING_MESSAGE_CONTENT, REASONING_MESSAGE_END,
//!   REASONING_END), live first (`vymalo.live` metadata, reported, not asserted: timing) and continued
//!   by the log's, all before the reply's TEXT_MESSAGE_START, and the content, put together, is what
//!   the model wrote;
//! * the reply is the model's words and holds none of the reasoning, and the thread has one assistant
//!   message, not two;
//! * the log (exportThread) has one `agent_reasoning` with the whole reasoning, not cut, and the text
//!   occurs nowhere else in it (not in the answer, a step, the status or the final detail);
//! * a reconnect (connectThread, mode run) says the same reasoning once, from the log, before the
//!   reply;
//! * a second message in the thread, which the model answers the same way: the requests the model got,
//!   both of them, carry no reasoning (it is never sent back), and `mock-model` matched every request.
//!
//! It EMPTIES the request journal of `mock-model` first, so run it on a stack you are not in the
//! middle of another scenario on. Variables (defaults match compose.yaml on one machine): `BASE_URL`,
//! `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com), `MOCK_MODEL_URL`, `MOCK_MODEL_PORT` (8094),
//! `TIMEOUT` (120, the seconds to wait for a thread to finish), `RPC_TIMEOUT` (60).

use std::time::{Duration, Instant};

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, events_of, frames_code};
use super::{
    Env, Sheet, Stop, code, fetch, head, jq, jq_or, jqr, reset_journal, uuid, wait_stopped,
};
use crate::util::which;

const TEXT_STREAM_URI: &str = "https://agents.vymalo.com/a2a/extensions/text-stream/v1";
const THOUGHT: &str =
    "The person wants a short answer. I should say what I am doing, and keep it to one line.";
const ANSWER: &str = "Thinking is on: this is the answer, after the reasoning.";

struct Config {
    rpc: Rpc,
    model: String,
    timeout: u64,
}

impl Config {
    fn of(env: &Env) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let model = format!("http://127.0.0.1:{}", env.or("MOCK_MODEL_PORT", "8094"));
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            model: env.url("MOCK_MODEL_URL", &model),
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }

    /// One AG-UI run (a message) on the thread: what `rpc_frames_code` printed, and the answer.
    fn run_message(&self, thread: &str, text: &str) -> Result<(String, Reply)> {
        let (run, message) = (uuid()?, uuid()?);
        let input = jq(
            &[
                "-n",
                "--arg",
                "thread",
                thread,
                "--arg",
                "run",
                &run,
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
        let reply = self.rpc.frames(
            "runAgent",
            &[Arg::Text("agentId", "chat"), Arg::Json("body", &input)],
            Some(self.timeout),
        )?;
        Ok((frames_code(&reply), reply))
    }

    /// Waits until the thread has ended a job, and says its state.
    fn wait_state(&self, thread: &str) -> Result<String> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        let state = wait_stopped(&self.rpc, thread, deadline)?;
        Ok(if state.is_empty() {
            "unknown".into()
        } else {
            state
        })
    }
}

/// The events of the frames, as an array.
fn events(frames: &str) -> Result<String> {
    Ok(jq(&["-s", "."], &events_of(frames)?)?.1)
}

/// How the run ended (`success`, `interrupt`, `error: <code>`, or empty).
fn outcome_of(events: &str) -> Result<String> {
    jqr(
        r#"[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last
    | if . == null then "" elif .type == "RUN_ERROR" then "error: \(.code // "")" else (.outcome.type // "success") end"#,
        events,
    )
}

/// The first run of `REASONING_MESSAGE_CONTENT ` words, said once (`sed -E 's/(X )+/X /'`).
fn once(spans: &str) -> String {
    const WORD: &str = "REASONING_MESSAGE_CONTENT ";
    let Some(at) = spans.find(WORD) else {
        return spans.to_string();
    };
    let mut rest = &spans[at + WORD.len()..];
    while let Some(next) = rest.strip_prefix(WORD) {
        rest = next;
    }
    format!("{}{WORD}{rest}", &spans[..at])
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    if body.is_ok() {
        sheet.say(if sheet.failed {
            "reasoning e2e FAILED"
        } else {
            "reasoning e2e passed"
        });
    }
    code(body, sheet)
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env)?;
    for tool in ["curl", "jq"] {
        if which(tool).is_none() {
            eprintln!("{tool} is required and was not found");
            return Err(Stop(2).into());
        }
    }

    // The stack, and the agent the scenario needs.
    let listed = config.rpc.call("listAgents", &[])?;
    let agents = jqr(r#"[.[].id] | join(" ")"#, &listed.body)?;
    if !format!(" {agents} ").contains(" chat ") {
        eprintln!(
            "the agent 'chat' is not listed by listAgents (it lists: {}): is this the app profile of compose.yaml, with dev/agents.yaml?",
            if agents.is_empty() { "none" } else { &agents }
        );
        return Err(Stop(2).into());
    }

    sheet.say("== what the agent says it can do, before anyone sends");
    let caps = config
        .rpc
        .call("getAgentCapabilities", &[Arg::Text("agentId", "chat")])?;
    let caps = if caps.ok() {
        caps.body
    } else {
        format!("{}{{}}", caps.body)
    };
    let (_, listed) = jq(
        &[
            "-r",
            "--arg",
            "u",
            TEXT_STREAM_URI,
            "(.custom // {}) | has($u)",
        ],
        &caps,
    )?;
    sheet.expect(
        "the capabilities of chat list text-stream/v1 (its card lists it: the orchestrator reads reasoning chunks only then)",
        &listed,
        "true",
    );

    let status = reset_journal(&config.model)?;
    sheet.check(
        status == "200",
        &format!("journal reset: {}", config.model),
        &format!("journal reset: {} answered HTTP {status}", config.model),
    );

    sheet.say("== a model that thinks, then answers");
    let thread = uuid()?;
    sheet.say(format!("thread {thread} (chat)"));
    let (status, reply) = config.run_message(&thread, "[mock:think] say something short")?;
    if status != "200" {
        sheet.bad(&format!(
            "runAgent chat answered HTTP {status}: {} {}",
            head(&reply.error, 300),
            head(&reply.body, 300)
        ));
        return Ok(());
    }
    let first = events(&reply.body)?;
    sheet.expect(
        "the run ended with RUN_FINISHED success",
        &outcome_of(&first)?,
        "success",
    );
    sheet.expect(
        "the thread ended done",
        &config.wait_state(&thread)?,
        "done",
    );

    let Some(id) = the_span(sheet, &first)? else {
        return Ok(());
    };
    the_log(&config, sheet, &thread, &id)?;
    a_reconnect(&config, sheet, &thread)?;
    a_second_message(&config, sheet, &thread, &id)
}

/// What the stream says about reasoning; the id of the span, `None` when there is none.
fn the_span(sheet: &mut Sheet, run: &str) -> Result<Option<String>> {
    let spans = jqr(
        r#"[.[] | select(.type | startswith("REASONING_")) | .type] | join(" ")"#,
        run,
    )?;
    let started = jqr(
        r#"[.[] | select(.type == "REASONING_START")] | length | select(. > 0)"#,
        run,
    )?;
    if started.is_empty() {
        sheet.bad("the stream has no REASONING_START: the agent sent no reasoning (is the coder image at an adam-rs revision with ADR 0020? dev/coder/UPSTREAM)");
        return Ok(None);
    }
    sheet.expect(
        "one reasoning span in the run (one id)",
        &jqr(
            r#"[.[] | select(.type == "REASONING_START") | .messageId] | unique | length"#,
            run,
        )?,
        "1",
    );
    let id = jqr(
        r#"[.[] | select(.type == "REASONING_START") | .messageId] | first"#,
        run,
    )?;
    // The span is the live one then the log's, which continues it: every START once, the content in
    // pieces, the ends once.
    sheet.expect(
        "the reasoning events are START, MESSAGE_START, MESSAGE_CONTENT (one or more), MESSAGE_END, END, in that order",
        &once(&spans),
        "REASONING_START REASONING_MESSAGE_START REASONING_MESSAGE_CONTENT REASONING_MESSAGE_END REASONING_END",
    );
    // The reply may open while the span is still open (the two lanes are independent,
    // docs/api/agui.md), never before it starts.
    sheet.expect(
        "the reply opens after the reasoning starts",
        &jqr(r#"[to_entries[] | select(.value.type == "REASONING_START") | .key][0] < [to_entries[] | select(.value.type == "TEXT_MESSAGE_START" and .value.role == "assistant") | .key][0]"#, run)?,
        "true",
    );
    // Whether the reasoning arrived live depends on timing, so it is reported and not asserted: the
    // tests of the orchestrator pin the live frames.
    let live = jqr(
        r#"[.[] | select(.type == "REASONING_START") | (.metadata["vymalo.live"] != null)] | first"#,
        run,
    )?;
    if live == "true" {
        sheet.ok("the reasoning arrived live (REASONING_START marked vymalo.live, the log's reasoning continued it)");
    } else {
        sheet.say("note the reasoning was said by the log alone (no live piece reached this connection first)");
    }
    let (_, content) = jq(
        &[
            "-r",
            "--arg",
            "id",
            &id,
            r#"[.[] | select(.type == "REASONING_MESSAGE_CONTENT" and .messageId == $id) | .delta] | join("")"#,
        ],
        run,
    )?;
    sheet.expect(
        "the content of the span, put together, is what the model wrote",
        &content,
        THOUGHT,
    );
    sheet.expect(
        "the reply is the model's words and none of the reasoning",
        &jqr(
            r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "assistant") | .messageId] as $ids
    | [.[] | select(.type == "TEXT_MESSAGE_CONTENT" and (.messageId | IN($ids[]))) | .delta] | join("")"#,
            run,
        )?,
        ANSWER,
    );
    sheet.expect(
        "one assistant message, not two (the reasoning is not a reply)",
        &jqr(
            r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "assistant")] | length"#,
            run,
        )?,
        "1",
    );
    Ok(Some(id))
}

/// The log: one `agent_reasoning`, whole, and the text nowhere else.
fn the_log(config: &Config, sheet: &mut Sheet, thread: &str, id: &str) -> Result<()> {
    let reply = config.rpc.export(thread)?;
    let export = if reply.ok() { reply.body } else { "{}".into() };
    let (_, logged) = jq(
        &[
            "-r",
            "--arg",
            "id",
            id,
            r#"[.events[] | select(.kind == "agent_reasoning")] | map([.data.messageId == $id, .data.text, (.data.truncated // false)] | join(" | ")) | join(";")"#,
        ],
        &export,
    )?;
    sheet.expect(
        "the log has one agent_reasoning with the whole reasoning, not cut, under the id the screen had",
        &logged,
        &format!("true | {THOUGHT} | false"),
    );
    let (_, elsewhere) = jq(
        &[
            "-r",
            "--arg",
            "t",
            "person wants a short",
            r#"[.events[] | select(.kind != "agent_reasoning") | tojson | select(contains($t))] | length"#,
        ],
        &export,
    )?;
    sheet.expect(
        "the reasoning's words are nowhere else in the log (the answer, the steps and the status hold none of them)",
        &elsewhere,
        "0",
    );
    Ok(())
}

/// A reconnect: the log, from the start of the run, says the reasoning once, whole, before the reply.
fn a_reconnect(config: &Config, sheet: &mut Sheet, thread: &str) -> Result<()> {
    let frames = config.rpc.frames(
        "connectThread",
        &[Arg::Text("threadId", thread), Arg::Text("mode", "run")],
        None,
    )?;
    let replayed = events(&frames.body)?;
    sheet.expect(
        "a reconnect says the reasoning once, from the log: five events, then the reply",
        &jqr(r#"[.[] | select((.type | startswith("REASONING_")) or (.type == "TEXT_MESSAGE_START" and .role == "assistant")) | .type] | join(" ")"#, &replayed)?,
        "REASONING_START REASONING_MESSAGE_START REASONING_MESSAGE_CONTENT REASONING_MESSAGE_END REASONING_END TEXT_MESSAGE_START",
    );
    sheet.expect(
        "the replayed reasoning is the same text",
        &jqr(
            r#"[.[] | select(.type == "REASONING_MESSAGE_CONTENT") | .delta] | join("")"#,
            &replayed,
        )?,
        THOUGHT,
    );
    Ok(())
}

/// A second message: the reasoning is never sent back to the model.
fn a_second_message(config: &Config, sheet: &mut Sheet, thread: &str, id: &str) -> Result<()> {
    sheet.say("== a second message: the reasoning is never sent back to the model");
    let (status, reply) = config.run_message(thread, "[mock:think] and once more")?;
    if status != "200" {
        sheet.bad(&format!(
            "the second POST answered HTTP {status}: {}",
            head(&reply.body, 300)
        ));
    }
    sheet.expect(
        "the thread ended done again",
        &config.wait_state(thread)?,
        "done",
    );
    let second = events(&reply.body)?;
    let (_, another) = jq(
        &[
            "-r",
            "--arg",
            "id",
            id,
            r#"[.[] | select(.type == "REASONING_START" and .messageId != $id)] | length | . > 0"#,
        ],
        &second,
    )?;
    sheet.expect(
        "the second run has its own reasoning, another id",
        &another,
        "true",
    );

    let journal = fetch(&format!("{}/__admin/requests", config.model))?;
    let (ok, requests) = jq(
        &[
            "-c",
            r#"[.requests | reverse | .[].request.body | fromjson? | select(.model == "mock-persona")]"#,
        ],
        &journal,
    )?;
    let requests = if ok { requests } else { "[]".into() };
    sheet.expect(
        "the model got two requests, one for each message",
        &jqr("length", &requests)?,
        "2",
    );
    let (ok, history) = jq(
        &[
            "-r",
            "--arg",
            "a",
            ANSWER,
            r#".[1] | [.messages[] | select(.role == "assistant") | (.content // "")] | any(contains($a))"#,
        ],
        &requests,
    )?;
    sheet.expect(
        "the second request has the first answer's words in its history",
        if ok { &history } else { "false" },
        "true",
    );
    sheet.expect(
        "no request carries the reasoning (not its words, not a reasoning member on a message)",
        &jqr(r#"[.[] | tojson | select(contains("person wants a short") or contains("reasoning_content") or contains("\"reasoning\""))] | length"#, &requests)?,
        "0",
    );
    let unmatched = fetch(&format!("{}/__admin/requests/unmatched", config.model))?;
    sheet.expect(
        "mock-model matched every request",
        &jq_or(".requests | length", &unmatched, "?")?,
        "0",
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
            ("MOCK_MODEL_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "2"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"chat"}]"#
            } else if path.ends_with("runAgent") {
                r#"[{"kind":"event","event":{"type":"RUN_FINISHED","outcome":{"type":"success"}}}]"#
            } else {
                r#"{"state":"done"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL the stream has no REASONING_START"))
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("reasoning e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        let mut sheet = Sheet::new();
        // Without an answer to listAgents there is no scenario: exit 2, as the script.
        assert_eq!(run(&env(&silent()?), &mut sheet)?, 2);
        assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
        Ok(())
    }

    #[test]
    fn a_run_of_content_words_is_said_once() {
        let c = "REASONING_MESSAGE_CONTENT";
        assert_eq!(once(&format!("A {c} {c} {c} B")), format!("A {c} B"));
        assert_eq!(once("A B"), "A B");
    }
}
