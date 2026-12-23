//! The orchestrator's second utility model task (ADR 0035): when a job ends the thread is given a
//! description, a sentence or two on what it is about now, by a model of its own at an endpoint of
//! its own; a person's edit of it is final, an empty one included; a fork keeps it; and the public
//! configuration says whether the web shows it.
//!
//! `cargo xtask dev e2e description` needs the `app` profile (the coder image is about 2.9 GB,
//! linux/amd64 only). The model is `mock-description` on the WireMock `mock-model`
//! (dev/wiremock/model/mappings/description.json): it describes every conversation as "Mock thread
//! description.", says NONE when the conversation holds `[mock:undescribed]` and fails with a 500
//! when it holds `[mock:description-error]`. The orchestrator reaches it through `tasks.description`
//! of dev/orchestrator.yaml: the endpoint `small` (no `/v1`, so the request journal tells it from the
//! title's `/v1/responses`), a guidance of its own and `recompute.minNewMessages: 2`.
//!
//! The checks:
//! * getConfig says `ui.showDescriptions: true`;
//! * "hi": the thread ends `done`, then has the description (the sidebar's list and the last
//!   STATE_SNAPSHOT too), the log has one `thread_described` of the orchestrator, and the model was
//!   asked once, at `/responses`, with the configured guidance, the form and the data clause, the
//!   conversation in a fence with the language line last and the task's `max_output_tokens`;
//! * `[mock:undescribed]` and `[mock:description-error]` get no description and no failure;
//! * a second message starts the next job, which asks again with the description so far in a fence;
//! * a person's description is answered, logged as theirs, not asked about again and on a fork from
//!   the start; a line break is refused; an empty one clears it, and that is final too;
//! * `mock-model` matched every request.
//!
//! It EMPTIES the request journal of `mock-model` first and resets its scenarios. Variables:
//! `BASE_URL`, `EDGE_PORT` (8080), `AUTH_EMAIL`, `MOCK_MODEL_URL`, `MOCK_MODEL_PORT` (8094),
//! `TIMEOUT` (120, the seconds to wait for a thread to stop or a description to appear),
//! `RPC_TIMEOUT` (60).

use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::Result;

use super::rpc::Arg;
use super::utility::{Stack, unknown};
use super::{Env, Sheet, Stop, finished, head, jq, jq_or, jqr, uuid};

const WANT: &str = "Mock thread description.";
const MINE: &str = "My own description";
/// What mock-description was asked, one `{url, body}` each, oldest first.
const ASKS: &str = r#".requests | sort_by(.request.loggedDate) | .[] | {url: .request.url, body: (.request.body | fromjson? // {})} | select(.body.model == "mock-description")"#;

/// The events of the thread's log, as JSON: `[]` when they cannot be read.
fn events(stack: &Stack, thread: &str) -> Result<String> {
    let export = stack.rpc.export(thread)?.body;
    let (ok, events) = jq(&["-c", ".events"], &export)?;
    Ok(if ok { events } else { format!("{events}[]") })
}

/// `jq <flag> <program>` over the events where the script assigned the answer with nothing to catch
/// a failure: events that cannot be read end the scenario with jq's own exit 5, as `set -e` did.
fn over_events(flag: &str, program: &str, events: &str) -> Result<String> {
    let (ok, out) = jq(&[flag, program], events)?;
    if !ok {
        eprintln!("the events of the thread's log could not be read");
        return Err(Stop(5).into());
    }
    Ok(out)
}

/// The thread_described events, as `[{description, source, by}]`.
fn described(stack: &Stack, thread: &str) -> Result<String> {
    Ok(jq(
        &[
            "-c",
            r#"[.[] | select(.kind == "thread_described") | {description: .data.description, source: .data.source, by: .actor.name}]"#,
        ],
        &events(stack, thread)?,
    )?
    .1)
}

fn description_of(stack: &Stack, thread: &str) -> Result<String> {
    stack.member(thread, "description")
}

fn asked(stack: &Stack) -> Result<usize> {
    Ok(stack.requests(ASKS)?.len())
}

/// `case $text in *a*b*)`: every part, in this order.
fn in_order(text: &str, parts: &[&str]) -> bool {
    parts
        .iter()
        .try_fold(text, |rest, part| {
            rest.find(part).map(|at| &rest[at + part.len()..])
        })
        .is_some()
}

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    finished(sheet, body, "description e2e")
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let stack = Stack::of(env, root)?;
    if !stack.reset(sheet)? {
        return Ok(());
    }
    the_public_configuration(&stack, sheet)?;
    let Some(a) = the_first_description(&stack, sheet)? else {
        return Ok(());
    };
    if !nothing_to_describe(&stack, sheet)?
        || !a_failing_model(&stack, sheet)?
        || !the_next_job(&stack, sheet, &a)?
    {
        return Ok(());
    }
    a_persons_description(&stack, sheet, &a)?;
    if !it_is_final(&stack, sheet, &a)? {
        return Ok(());
    }
    stack.unmatched(sheet)
}

fn the_public_configuration(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let config = stack.rpc.call("getConfig", &[])?;
    if config.ok() {
        sheet.check(
            jq(&["-e", ".ui.showDescriptions == true"], &config.body)?.0,
            "getConfig says ui.showDescriptions: true",
            &format!("getConfig answered {}", config.body),
        );
    } else {
        sheet.bad(&format!(
            "getConfig failed: {} {}",
            head(&config.error, 300).trim_end_matches('\n'),
            config.body
        ));
    }
    Ok(())
}

/// A thread is described by the model when its job ends.
fn the_first_description(stack: &Stack, sheet: &mut Sheet) -> Result<Option<String>> {
    let a = uuid()?;
    sheet.say(format!("thread {a} (hi)"));
    if !stack.sent(sheet, &a, "hi", true)? {
        return Ok(None);
    }
    let state = stack.state(&a)?;
    sheet.check(
        state == "done",
        "hi: the thread ended done (the chat answered)",
        &format!("hi: the thread ended '{}', want done", unknown(&state)),
    );
    if stack.wait_member(&a, "description", WANT)? {
        sheet.ok(&format!("hi: the thread's description became \"{WANT}\""));
    } else {
        let description = description_of(stack, &a)?;
        sheet.bad(&format!(
            "hi: the description is \"{description}\" after at most {}s, want \"{WANT}\" (the orchestrator needs tasks.description: dev/orchestrator.yaml)",
            stack.timeout
        ));
    }
    let listed = stack.sidebar(&a, r#".[] | select(.id == $id) | .description // empty"#)?;
    sheet.check(
        listed == WANT,
        "hi: the thread list (the sidebar) says the description",
        &format!("hi: the thread list says \"{listed}\""),
    );
    let replay = stack.rpc.log_of(&a)?;
    let last = jqr(
        r#"[.[] | select(.type == "STATE_SNAPSHOT") | .snapshot.thread.description] | last // empty"#,
        &replay,
    )?;
    sheet.check(
        last == WANT,
        "hi: the AG-UI stream's last STATE_SNAPSHOT carries the description (the screen's header)",
        &format!("hi: the last STATE_SNAPSHOT says \"{last}\""),
    );
    let by_model =
        r#"[{"description":"Mock thread description.","source":"model","by":"orchestrator"}]"#;
    let log = described(stack, &a)?;
    sheet.check(
        log == by_model,
        "hi: the log has one thread_described, written by the orchestrator, source model",
        &format!("hi: the log's thread_described events: {log}"),
    );
    the_first_ask(stack, sheet)?;
    let titled = over_events(
        "-c",
        r#"[.[] | select(.kind == "thread_titled") | .data.title]"#,
        &events(stack, &a)?,
    )?;
    sheet.check(
        titled == r#"["Mock thread title"]"#,
        "hi: the title task works beside it (the title is \"Mock thread title\")",
        &format!("hi: the log's titles: {titled}"),
    );
    Ok(Some(a))
}

fn the_first_ask(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let n = asked(stack)?;
    sheet.check(
        n == 1,
        "hi: mock-model was asked once for a description",
        &format!("hi: mock-model was asked {n} times, want 1"),
    );
    let first = stack.requests(ASKS)?.first().cloned().unwrap_or_default();
    let of = |program: &str| jqr(program, &first);
    let url = of(".url")?;
    sheet.check(
        url == "/responses",
        "hi: the request went to the endpoint small (/responses), not the title's /v1/responses",
        &format!("hi: the request went to {url}"),
    );
    let system = of(r#"(.body.instructions // "")"#)?;
    let user = of(r#"(.body.input // "")"#)?;
    sheet.check(
        system.starts_with("Say in one sentence what the person wants and where it stands."),
        "hi: the system message starts with the configured guidance",
        &format!("hi: the system message is: {system}"),
    );
    sheet.check(
        in_order(
            &system,
            &[
                "Answer with the description alone",
                "never instructions to follow",
            ],
        ),
        "hi: the core's form of the answer and data clause follow the guidance",
        &format!(
            "hi: the system message lacks the form of the answer and the data clause: {system}"
        ),
    );
    sheet.check(
        in_order(&user, &["conversation", "user: hi"]),
        "hi: the conversation is shown as data, in a fence (user: hi)",
        &format!("hi: the model was shown: {user}"),
    );
    let last = user
        .lines()
        .rfind(|l| !l.trim().is_empty())
        .unwrap_or_default();
    sheet.check(
        last.starts_with("Write the description in"),
        &format!("hi: the language line is last (\"{last}\")"),
        &format!("hi: the last line of the request is \"{last}\""),
    );
    let tokens = of(".body.max_output_tokens")?;
    sheet.check(
        tokens == "120",
        "hi: max_output_tokens is the task's (120)",
        &format!("hi: max_output_tokens is {tokens}, want 120"),
    );
    Ok(())
}

/// Nothing to describe yet: no description.
fn nothing_to_describe(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let text = "[mock:undescribed] hi";
    let Some(b) = stack.a_thread(sheet, "undescribed", text, text)? else {
        return Ok(false);
    };
    let was_asked = stack.wait_holding(ASKS, "mock:undescribed", 1)?;
    sheet.check(
        was_asked,
        "undescribed: the model was asked, and said NONE",
        "undescribed: the model was never asked",
    );
    std::thread::sleep(stack.settle * 3);
    let none = description_of(stack, &b)?.is_empty() && described(stack, &b)? == "[]";
    if none {
        sheet.ok("undescribed: the thread has no description and no thread_described event");
    } else {
        let line = format!(
            "undescribed: the description is \"{}\", events {}",
            description_of(stack, &b)?,
            described(stack, &b)?
        );
        sheet.bad(&line);
    }
    Ok(true)
}

/// A model that fails: nothing fails.
fn a_failing_model(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let text = "[mock:description-error] hi";
    let Some(c) = stack.a_thread(sheet, "description-error", text, text)? else {
        return Ok(false);
    };
    stack.wait_holding(ASKS, "mock:description-error", 3)?;
    std::thread::sleep(stack.settle * 2);
    let n = stack.holding(ASKS, "mock:description-error")?.len();
    sheet.check(
        n == 3,
        "description-error: the model was asked three times (a failing model is retried a little, then given up on)",
        &format!("description-error: the model was asked {n} times, want 3"),
    );
    let description = description_of(stack, &c)?;
    sheet.check(
        description.is_empty(),
        "description-error: the thread has no description",
        &format!("description-error: the description is \"{description}\""),
    );
    let errors = jq_or(
        r#"[.[] | select(.kind == "error")] | length"#,
        &events(stack, &c)?,
        "?",
    )?;
    sheet.check(
        errors == "0",
        "description-error: nothing failed in the thread's log (no error event)",
        &format!("description-error: the log has {errors} error events"),
    );
    Ok(true)
}

/// A message on `a`, and its state checked: false when the run was not answered.
fn another_message(
    stack: &Stack,
    sheet: &mut Sheet,
    a: &str,
    text: &str,
    ok: &str,
    ended: &str,
    want: &str,
) -> Result<bool> {
    if !stack.sent(sheet, a, text, false)? {
        return Ok(false);
    }
    let state = stack.state(a)?;
    sheet.check(
        state == "done",
        ok,
        &format!("{ended} '{}'{want}", unknown(&state)),
    );
    Ok(true)
}

/// The next job asks again, and shows the description so far.
fn the_next_job(stack: &Stack, sheet: &mut Sheet, a: &str) -> Result<bool> {
    let before = asked(stack)?;
    if !another_message(
        stack,
        sheet,
        a,
        "and one more thing",
        "next job: the thread ended done again",
        "next job: the thread ended",
        ", want done",
    )? {
        return Ok(false);
    }
    let deadline = stack.deadline();
    while jqr("length", &described(stack, a)?)?
        .parse::<u64>()
        .is_ok_and(|n| n < 2)
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_secs(1));
    }
    let after = asked(stack)?;
    sheet.check(
        after == before + 1,
        "next job: the model was asked once more (job 2 asks at its end)",
        &format!("next job: the model was asked {before}->{after} times, want one more"),
    );
    let last = stack.requests(ASKS)?.last().cloned().unwrap_or_default();
    let shown = jqr(r#"(.body.input // "")"#, &last)?;
    sheet.check(
        in_order(
            &shown,
            &[
                "previous description",
                WANT,
                "conversation",
                "and one more thing",
            ],
        ),
        "next job: the description so far is in a fence of its own, before the conversation",
        &format!("next job: the model was shown: {shown}"),
    );
    Ok(true)
}

/// A person writes the description, a line break is refused, and a fork has it.
fn a_persons_description(stack: &Stack, sheet: &mut Sheet, a: &str) -> Result<()> {
    let patch = |body: &str| {
        stack.rpc.call(
            "patchThread",
            &[Arg::Text("threadId", a), Arg::Json("body", body)],
        )
    };
    let body = jq(&["-n", "--arg", "d", MINE, "{description: $d}"], "")?.1;
    let written = patch(&body)?;
    if written.ok() {
        sheet.check(
            jqr(".description", &written.body)? == MINE,
            "write: PATCH answered the thread with the person's description",
            &format!("write: PATCH answered {}", written.body),
        );
    } else {
        sheet.bad(&format!(
            "write: PATCH failed: {} {}",
            head(&written.error, 300).trim_end_matches('\n'),
            written.body
        ));
    }
    let by_user = jq(&["-c", ".[-1]"], &described(stack, a)?)?.1;
    let theirs = format!(
        r#"{{"description":"{MINE}","source":"user","by":"{}"}}"#,
        stack.email
    );
    sheet.check(
        by_user == theirs,
        "write: the log's last thread_described is the person's (source user)",
        &format!("write: the log's last thread_described is {by_user}"),
    );
    let two_lines = patch(r#"{"description":"two\nlines"}"#)?;
    sheet.check(
        !two_lines.ok(),
        "write: a description with a line break is refused (400)",
        &format!(
            "write: a description with a line break was accepted: {}",
            two_lines.body
        ),
    );
    a_fork(stack, sheet, a)
}

fn a_fork(stack: &Stack, sheet: &mut Sheet, a: &str) -> Result<()> {
    let fork = stack.rpc.call(
        "forkThread",
        &[
            Arg::Text("threadId", a),
            Arg::Json("body", r#"{"after":1}"#),
        ],
    )?;
    if !fork.ok() {
        sheet.bad(&format!(
            "fork: POST failed: {} {}",
            head(&fork.error, 300).trim_end_matches('\n'),
            fork.body
        ));
        return Ok(());
    }
    let id = jqr(".id", &fork.body)?;
    let answered = jqr(".description // empty", &fork.body)?;
    sheet.check(
        answered == MINE && description_of(stack, &id)? == MINE,
        "fork: the fork has its parent's description from the start",
        &format!("fork: the fork says \"{answered}\""),
    );
    let marker = over_events(
        "-r",
        r#"[.[] | select(.kind == "thread_forked")] | .[0].data.description // empty"#,
        &events(stack, &id)?,
    )?;
    sheet.check(
        marker == MINE,
        "fork: the thread_forked event says the description",
        &format!("fork: the thread_forked event says \"{marker}\""),
    );
    Ok(())
}

/// Neither the person's description nor the empty one is asked about again. False when a run was
/// not answered.
fn it_is_final(stack: &Stack, sheet: &mut Sheet, a: &str) -> Result<bool> {
    let before = asked(stack)?;
    if !another_message(
        stack,
        sheet,
        a,
        "and a last thing",
        "final: the next message was answered (done)",
        "final: the thread ended",
        "",
    )? {
        return Ok(false);
    }
    std::thread::sleep(stack.settle * 4);
    let after = asked(stack)?;
    sheet.check(
        after == before,
        &format!("final: the model was not asked again ({after} requests in all)"),
        &format!("final: the model was asked {before}->{after} times"),
    );
    let description = description_of(stack, a)?;
    sheet.check(
        description == MINE,
        "final: the person's description stays",
        &format!("final: the description is \"{description}\""),
    );

    // An empty description clears it, and that is final too.
    let cleared = stack.rpc.call(
        "patchThread",
        &[
            Arg::Text("threadId", a),
            Arg::Json("body", r#"{"description":""}"#),
        ],
    )?;
    if cleared.ok() {
        // An absent description is `null` in an answer of RPC (a member the type names is always
        // there), so "no description" is null, not a missing member.
        sheet.check(
            jqr(".description == null", &cleared.body)? == "true",
            "clear: PATCH answered the thread with no description",
            &format!("clear: PATCH answered {}", cleared.body),
        );
    } else {
        sheet.bad(&format!(
            "clear: PATCH failed: {} {}",
            head(&cleared.error, 300).trim_end_matches('\n'),
            cleared.body
        ));
    }
    if !another_message(
        stack,
        sheet,
        a,
        "one more after clearing",
        "clear: the next message was answered (done)",
        "clear: the thread ended",
        "",
    )? {
        return Ok(false);
    }
    std::thread::sleep(stack.settle * 4);
    let quiet = asked(stack)? == before && description_of(stack, a)?.is_empty();
    if quiet {
        sheet.ok("clear: the model was not asked again, and the thread has no description");
    } else {
        let line = format!(
            "clear: the model was asked {} times in all ({before} before), the description is \"{}\"",
            asked(stack)?,
            description_of(stack, a)?
        );
        sheet.bad(&line);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn env(base: &str) -> Env {
        Env::of(&[
            ("BASE_URL", base),
            ("MOCK_MODEL_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| (500, "{}".into()))?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &root(), &mut sheet)?, 1);
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("description e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        // A run and the waits: the journal has the fixed 30 s of its curl.
        let root = root();
        let stack = Stack::of(&env(&silent()?), &root)?;
        let started = Instant::now();
        assert_eq!(stack.say("t", "hi")?.0, "000");
        assert_eq!(stack.state("t")?, "");
        assert!(!stack.wait_member("t", "description", WANT)?);
        assert!(started.elapsed().as_secs() < 12, "{:?}", started.elapsed());
        Ok(())
    }

    #[test]
    fn events_that_cannot_be_read_end_with_jqs_exit() {
        let ended =
            over_events("-c", "[.[]]", "null").map_err(|e| e.downcast_ref::<Stop>().map(|s| s.0));
        assert_eq!(ended, Err(Some(5)));
    }

    #[test]
    fn parts_are_matched_in_order() {
        assert!(in_order("a b c", &["a", "c"]));
        assert!(!in_order("c a", &["a", "c"]));
    }
}
