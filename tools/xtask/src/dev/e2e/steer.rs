//! Sending while an agent works (ADR 0036, steer/v1): a message sent to a running task is read by it
//! at its next model turn, and Stop & send ends the task `canceled` within seconds and starts the
//! next one from where the stopped one was.
//!
//! The agent is `chat`: `adam-agent` from the coder's pinned image (the same adam-rs commit as the
//! coder: dev/coder/UPSTREAM; its card lists steer/v1) on the scripted `mock-persona`, whose
//! `[mock:slow]` script (dev/wiremock/model/mappings/persona-slow*.json, ours) has two phases for a
//! message that carries the keyword: at once a few words and a call of `ui_catalog` (a read-only tool
//! step), then, with its result in, an answer streamed over 20 s, so the task is `working` long
//! enough to be steered or stopped. The words before the tool call are there on purpose: adam
//! reports a run as `submitted` until its first commit, the orchestrator logs `agent_status: working`
//! only on a `working` status, and it steers only a task the log has seen working. What adam says
//! while a turn runs is the words the model wrote before a tool call (text-stream/v1). Without them a
//! steer during the turn is delivered after it, by design (ADR 0036). Nothing here talks to the
//! agent: the scenario speaks AG-UI to the orchestrator through the edge and reads what the model was
//! sent, from the request journal of `mock-model`.
//!
//! What it checks:
//! * the capabilities of `chat` list steer/v1 (ADR 0008);
//! * STEER: the slow call is in flight and the task `working`, then a second run with "steer": the
//!   log has the message with `delivery: steer`, the model's next request ends with it, once, with
//!   the first message still in front, three requests in all, one job, both runs end in success;
//! * STOP & SEND: the same, with "interrupt": the task ends `canceled` at most 5 s after the message,
//!   job 2 follows and ends completed, the abandoned job is never judged, and job 2's task is told
//!   what the cancelled one was (`referenceTaskIds`, ADR 0021);
//! * `mock-model` matched every request.
//!
//! It EMPTIES the request journal of `mock-model` before each part.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (dev@example.com),
//! `MOCK_MODEL_URL` (http://127.0.0.1:${MOCK_MODEL_PORT:-8094}), `TIMEOUT` (120, the seconds to wait
//! for a thread to finish), `RPC_TIMEOUT` (60).

use std::time::{Duration, Instant};

use anyhow::Result;

use super::rpc::{Arg, Pending, Reply, Rpc, auth_header, events_of, frames_code};
use super::{
    Env, Sheet, Stop, empty_journal, fetch, finished, head, jq, jq_or, jqr, message_input,
    require_agents, require_tools, uuid, wait,
};

const STEER_URI: &str = "https://agents.vymalo.com/a2a/extensions/steer/v1";
const SLOW_TEXT: &str = "[mock:slow] Refactor the parser, and take your time.";
const STEER_TEXT: &str = "you were wrong since line 1";
const NEXT_TEXT: &str = "forget the parser, rename the crate instead";
const SECOND: Duration = Duration::from_secs(1);
const STATE_EVERY: Duration = Duration::from_secs(2);

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "steer e2e")
}

/// The stack as this scenario sees it.
struct Stack {
    rpc: Rpc,
    model: String,
    timeout: u64,
}

/// A run (one message) left running while the scenario goes on.
struct Run {
    call: Option<Pending>,
    reply: Option<Reply>,
}

impl Run {
    /// Waits for the run to be over.
    fn wait(&mut self) -> Result<()> {
        if let Some(call) = self.call.take() {
            self.reply = Some(call.frames()?);
        }
        Ok(())
    }

    /// What a run that did not start said (its HTTP status and body), for a failure message; blank
    /// while it is still running.
    fn why_not(&mut self) -> Result<String> {
        if let Some(call) = &mut self.call
            && !call.running()?
        {
            self.wait()?;
        }
        Ok(match &self.reply {
            Some(reply) => format!(
                "HTTP {} {} {}",
                frames_code(reply),
                head(&reply.body, 300).trim_end_matches('\n'),
                head(&reply.error, 300).trim_end_matches('\n')
            ),
            None => "HTTP   ".into(),
        })
    }

    /// How the run ended: success, interrupt, `error: <code>`, or empty.
    fn outcome(&self) -> Result<String> {
        let body = self.reply.as_ref().map_or("", |r| r.body.as_str());
        let (_, outcome) = jq(
            &[
                "-rs",
                r#"[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last
    | if . == null then "" elif .type == "RUN_ERROR" then "error: \(.code // "")" else (.outcome.type // "success") end"#,
            ],
            &events_of(body)?,
        )?;
        Ok(outcome)
    }
}

/// Looks each second until `seen` says yes, for at most `seconds`.
fn wait_for(seconds: u64, mut seen: impl FnMut() -> Result<bool>) -> Result<bool> {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        if seen()? {
            return Ok(true);
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        std::thread::sleep(SECOND);
    }
}

impl Stack {
    fn start_run(&self, thread: &str, text: &str, props: &str) -> Result<Run> {
        let input = message_input(thread, text, props)?;
        let call = self.rpc.start_frames(
            "runAgent",
            &[Arg::Text("agentId", "chat"), Arg::Json("body", &input)],
            self.timeout,
        )?;
        Ok(Run {
            call: Some(call),
            reply: None,
        })
    }

    /// The thread's state once it is done, failed or cancelled, else the last one seen.
    fn end_state(&self, thread: &str) -> Result<String> {
        let limit = wait::Limit::Until(Instant::now() + Duration::from_secs(self.timeout));
        let (_, reply) = wait::for_thread(&self.rpc, thread, STATE_EVERY, limit, |reply| {
            let state = jqr(".state // empty", &reply.body)?;
            Ok(["done", "failed", "cancelled"].contains(&state.as_str()))
        })?;
        let state = jqr(".state // empty", &reply.body)?;
        Ok(if state.is_empty() {
            "unknown".into()
        } else {
            state
        })
    }

    /// Whether the thread's export (the whole log) satisfies the jq expression.
    fn export_has(&self, thread: &str, expression: &str) -> Result<bool> {
        let export = self.rpc.export(thread)?.body;
        Ok(jq(&["-e", expression], &export)?.0)
    }

    fn working_seen(&self, thread: &str) -> Result<bool> {
        self.export_has(
            thread,
            r#"any(.events[]; .kind == "agent_status" and .data.status == "working")"#,
        )
    }

    /// The bodies of the requests `mock-model` got for `mock-persona`, the oldest first.
    fn requests(&self) -> Result<String> {
        let journal = fetch(&format!("{}/__admin/requests", self.model))?;
        let (ok, requests) = jq(
            &[
                "-c",
                r#"[.requests | reverse | .[].request.body | fromjson? | select(.model == "mock-persona")]"#,
            ],
            &journal,
        )?;
        Ok(if ok { requests } else { "[]".into() })
    }

    /// Whether the slow request, the second phase of `[mock:slow]`, has arrived: the tool step is
    /// then committed and the slow model call is in flight.
    fn slow_seen(&self) -> Result<bool> {
        Ok(jq(
            &[
                "-e",
                r#"any(.[]; .messages[-1].role == "tool" and any(.messages[]; .role == "user" and ((.content // "") | tostring | contains("[mock:slow]"))))"#,
            ],
            &self.requests()?,
        )?
        .0)
    }

    /// The first half of both parts: a slow run, and the second message sent while it works.
    fn interrupt_slow(
        &self,
        sheet: &mut Sheet,
        text: &str,
        delivery: &str,
    ) -> Result<(String, Run, Run)> {
        empty_journal(sheet, &self.model)?;
        let thread = uuid()?;
        sheet.say(format!("thread {thread} (chat)"));
        let mut first = self.start_run(&thread, SLOW_TEXT, "{}")?;
        if wait_for(60, || self.slow_seen())? {
            sheet.ok("the tool step is done and the slow model call is in flight (the mock got the slow request)");
        } else {
            let why = first.why_not()?;
            sheet.bad(&format!(
                "the model mock never got the slow request (the one that follows the tool step): {why}"
            ));
        }
        sheet.check(
            wait_for(60, || self.working_seen(&thread))?,
            "the log says the task works (the words before the tool call)",
            "the log never said the task works",
        );
        let props = format!(r#"{{"vymalo.send":"{delivery}"}}"#);
        let mut second = self.start_run(&thread, text, &props)?;
        let logged = format!(
            r#"any(.events[]; .kind == "user_message" and .data.delivery == "{delivery}")"#
        );
        if wait_for(30, || self.export_has(&thread, &logged))? {
            sheet.ok(&format!(
                "the second message is in the log with delivery: {delivery}"
            ));
        } else {
            let why = second.why_not()?;
            sheet.bad(&format!(
                "the second run did not log a message with delivery: {delivery}: {why}"
            ));
        }
        Ok((thread, first, second))
    }
}

/// Says how many requests the model got and what the last one ended with.
fn say_requests(sheet: &mut Sheet, requests: &str) -> Result<()> {
    let count = jqr("length", requests)?;
    let last = jqr(r#".[-1].messages[-1].content // "<nothing>""#, requests)?;
    sheet.say(format!(
        "the model got {count} requests; the last one ended with: {}",
        head(&last, 200).trim_end_matches('\n')
    ));
    Ok(())
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    require_tools(&["curl", "jq"])?;
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
    let model = format!("http://127.0.0.1:{}", env.or("MOCK_MODEL_PORT", "8094"));
    let stack = Stack {
        rpc: Rpc::new(env, &env.url("BASE_URL", &edge), auth)?,
        model: env.url("MOCK_MODEL_URL", &model),
        timeout: env.seconds("TIMEOUT", 120)?,
    };
    require_agents(&stack.rpc, &["chat"])?;

    sheet.say("== what the agent says it can do, before anyone sends");
    let reply = stack
        .rpc
        .call("getAgentCapabilities", &[Arg::Text("agentId", "chat")])?;
    // A failed call left its body on stdout, and `|| echo '{}'` added a second document.
    let capabilities = if reply.ok() {
        reply.body
    } else {
        format!("{}\n{{}}", reply.body)
    };
    let (_, listed) = jq(
        &["-r", "--arg", "u", STEER_URI, "(.custom // {}) | has($u)"],
        &capabilities,
    )?;
    sheet.expect(
        "the capabilities of chat list steer/v1 (its card lists it: a message to its running task is read by it)",
        &listed,
        "true",
    );

    steer(&stack, sheet)?;
    stop_and_send(&stack, sheet)?;

    let unmatched = jq_or(
        ".requests | length",
        &fetch(&format!("{}/__admin/requests/unmatched", stack.model))?,
        "?",
    )?;
    sheet.expect("mock-model matched every request", &unmatched, "0");
    Ok(())
}

fn steer(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== STEER: a message sent while the task works is read by the running task");
    let (thread, mut first, mut second) = stack.interrupt_slow(sheet, STEER_TEXT, "steer")?;
    let state = stack.end_state(&thread)?;
    sheet.expect("the thread ends done", &state, "done");
    first.wait()?;
    second.wait()?;
    sheet.expect(
        "the run that was open ends with RUN_FINISHED success (a message ends the run, not the thread)",
        &first.outcome()?,
        "success",
    );
    sheet.expect(
        "the run of the steered message ends with RUN_FINISHED success",
        &second.outcome()?,
        "success",
    );

    let export = stack.rpc.export_or(&thread, r#"{"events":[]}"#)?;
    let of = |program: &str| jqr(program, &export);
    sheet.expect(
        "the steered message is the person's words, as sent",
        &of(r#"[.events[] | select(.kind == "user_message" and .data.delivery == "steer") | .data.text] | join("|")"#)?,
        STEER_TEXT,
    );
    sheet.expect(
        "it is one job: no job_started (the message did not wait for the end of the turn, and start another)",
        &of(r#"[.events[] | select(.kind == "job_started")] | length"#)?,
        "0",
    );
    sheet.expect(
        "and one end: a single thread_state that ends a job, done",
        &of(r#"[.events[] | select(.kind == "thread_state" and (.data.state == "done" or .data.state == "failed" or .data.state == "cancelled")) | .data.state] | join(",")"#)?,
        "done",
    );
    sheet.expect(
        "the task ends completed",
        &of(r#"[.events[] | select(.kind == "agent_status") | .data.status] | last"#)?,
        "completed",
    );

    let requests = stack.requests()?;
    say_requests(sheet, &requests)?;
    let of = |program: &str| jqr(program, &requests);
    let of_text = |program: &str| -> Result<String> {
        Ok(jq(&["-r", "--arg", "t", STEER_TEXT, program], &requests)?.1)
    };
    sheet.expect(
        "the model got three requests (the tool call, the slow call, then the turn the steered message made)",
        &of("length")?,
        "3",
    );
    sheet.expect(
        "the first one ended with the first message, the one that asks for the tool step",
        &of(r#".[0].messages[-1] | [.role, ((.content // "") | tostring | contains("[mock:slow]"))] | join(" ")"#)?,
        "user true",
    );
    sheet.expect(
        "the second one is the slow call: it ends with the tool's result",
        &of(".[1].messages[-1].role")?,
        "tool",
    );
    sheet.expect(
        "the third one ends with the steered message: the model's next request quotes it",
        &of_text(
            r#".[2].messages[-1] | [.role, (.content | tostring | contains($t))] | join(" ")"#,
        )?,
        "user true",
    );
    sheet.expect(
        "and holds it once",
        &of_text(
            r#"[.[2].messages[] | select((.content // "") | tostring | contains($t))] | length"#,
        )?,
        "1",
    );
    sheet.expect(
        "the first message is still in front of it (the same task went on)",
        &of(r#"[.[2].messages[] | select((.content // "") | tostring | contains("[mock:slow]"))] | length"#)?,
        "1",
    );
    sheet.expect(
        "and so is the tool step (the call and its result)",
        &of(r#"[.[2].messages[] | select(.role == "tool" or ((.tool_calls // []) | length) > 0)] | length"#)?,
        "2",
    );
    Ok(())
}

fn stop_and_send(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say(
        "== STOP & SEND: the task is cancelled in seconds and the next one starts from where it was",
    );
    let (thread, mut first, mut second) = stack.interrupt_slow(sheet, NEXT_TEXT, "interrupt")?;
    // The 20 s model call is in flight; a stop that works ends the task long before it would have.
    let canceled = r#"any(.events[]; .kind == "agent_status" and .data.status == "canceled")"#;
    sheet.check(
        wait_for(25, || stack.export_has(&thread, canceled))?,
        "the task ended canceled",
        "the task never ended canceled (the stop did not reach the model call in flight?)",
    );
    let state = stack.end_state(&thread)?;
    sheet.expect(
        "the thread ends done (job 2 ran to its end)",
        &state,
        "done",
    );
    first.wait()?;
    second.wait()?;
    sheet.expect(
        "the run that was open ends with RUN_FINISHED success",
        &first.outcome()?,
        "success",
    );
    sheet.expect(
        "the run of the message ends with RUN_FINISHED success",
        &second.outcome()?,
        "success",
    );

    let export = stack.rpc.export_or(&thread, r#"{"events":[]}"#)?;
    the_stop_was_quick(sheet, &export)?;
    let (ok, order) = jq(
        &[
            "-r",
            r#"[.events[] | select((.kind == "user_message" and .data.delivery == "interrupt") or (.kind == "agent_status" and .data.status == "canceled") or .kind == "job_started"
    or (.kind == "agent_status" and .data.status == "completed")
    or (.kind == "thread_state" and (.data.state == "done" or .data.state == "failed" or .data.state == "cancelled")))
  | if .kind == "user_message" then "interrupt" elif .kind == "agent_status" then .data.status elif .kind == "job_started" then "job \(.data.job)" else "thread \(.data.state)" end] | join(", ")"#,
        ],
        &export,
    )?;
    if !ok {
        // The script's assignment had nothing to catch this under `set -e`: jq's own exit 5.
        return Err(Stop(5).into());
    }
    sheet.expect(
        "the order: the message, the task canceled, job 2, its task completed, and only then the thread done (the abandoned job is never judged)",
        &order,
        "interrupt, canceled, job 2, completed, thread done",
    );
    sheet.expect(
        "the next job's message is the person's words, as sent",
        &jqr(
            r#"[.events[] | select(.kind == "user_message" and .data.delivery == "interrupt") | .data.text] | join("|")"#,
            &export,
        )?,
        NEXT_TEXT,
    );

    let requests = stack.requests()?;
    say_requests(sheet, &requests)?;
    let of_text = |program: &str| -> Result<String> {
        Ok(jq(&["-r", "--arg", "t", NEXT_TEXT, program], &requests)?.1)
    };
    sheet.expect(
        "the last request is job 2's: it ends with the new message, once",
        &of_text(
            r#"[.[] | select((.messages[-1].content // "") | tostring | contains($t))] | length"#,
        )?,
        "1",
    );
    sheet.expect(
        "the cancelled task's first message is in front of it (job 2 continues the task it names in referenceTaskIds: ADR 0021)",
        &of_text(r#"[.[] | select((.messages[-1].content // "") | tostring | contains($t)) | .messages[] | select((.content // "") | tostring | contains("[mock:slow]"))] | length"#)?,
        "1",
    );
    Ok(())
}

/// The time from the interrupting message to the canceled status, on the orchestrator's own clock
/// (`at`), so that it is the stop's and not the poll's.
fn the_stop_was_quick(sheet: &mut Sheet, export: &str) -> Result<()> {
    let seconds = jq_or(
        r#"def ts: (sub("\\.[0-9]+"; "") | sub("\\+00:00$"; "Z") | fromdateiso8601) + ((capture("\\.(?<f>[0-9]+)") // {f: "0"}).f | ("0." + .) | tonumber);
  ([.events[] | select(.kind == "user_message" and .data.delivery == "interrupt") | .at | ts] | first) as $sent
  | ([.events[] | select(.kind == "agent_status" and .data.status == "canceled") | .at | ts] | first) as $stopped
  | if $sent == null or $stopped == null then "none" else ($stopped - $sent) | tostring end"#,
        export,
        "none",
    )?;
    sheet.say(format!(
        "the stop took {seconds}s from the message to the canceled status"
    ));
    if seconds == "none" {
        sheet.bad("the log has no interrupting message followed by a canceled status");
    } else {
        let within = seconds
            .parse::<f64>()
            .is_ok_and(|d| (0.0..=5.0).contains(&d));
        sheet.expect(
            "the task ended canceled within 5 s of the message",
            if within { "within 5 s" } else { "outside 5 s" },
            "within 5 s",
        );
    }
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
            ("MOCK_MODEL_URL", base),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ])
    }

    /// A stack whose waits are all met at once, and whose agent does not list steer/v1.
    fn without_steer(path: &str) -> String {
        if path.ends_with("listAgents") {
            r#"[{"id":"chat"}]"#.into()
        } else if path.ends_with("runAgent") {
            r#"[{"kind":"event","event":{"type":"RUN_FINISHED"}}]"#.into()
        } else if path.ends_with("getThread") {
            r#"{"state":"done"}"#.into()
        } else if path.ends_with("exportThread") {
            let events = r#"{"events":[{"kind":"agent_status","data":{"status":"working"}},{"kind":"agent_status","data":{"status":"canceled"}},{"kind":"user_message","data":{"delivery":"steer"}},{"kind":"user_message","data":{"delivery":"interrupt"}}]}"#;
            let bytes: Vec<String> = events.bytes().map(|b| b.to_string()).collect();
            format!(
                r#"[{{"kind":"head","size":{}}},{{"kind":"data","data":[{}]}}]"#,
                events.len(),
                bytes.join(",")
            )
        } else if path.ends_with("/__admin/requests") {
            r#"{"requests":[{"request":{"body":"{\"model\":\"mock-persona\",\"messages\":[{\"role\":\"user\",\"content\":\"[mock:slow]\"},{\"role\":\"tool\"}]}"}}]}"#.into()
        } else {
            "{}".into()
        }
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| (200, without_steer(path)))?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL the capabilities of chat list steer/v1")),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("steer e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(run(&env(&silent()?), &mut Sheet::new())?, 2);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }
}
