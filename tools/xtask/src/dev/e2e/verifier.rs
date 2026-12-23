//! The verifier agent of the gate (ADR 0018) in a running stack over AG-UI, the way the web does it,
//! and what a user would see. It needs `mock-coder-verified` (dev/agents.yaml: the WireMock coder
//! under `gate: {require: [verifier], verifier: verifier}`), the WireMock verifier behind `verifier`
//! (dev/wiremock/verifier) and the coder's keywords `push-flawed` and `push-clean`
//! (dev/wiremock/agent), all checked by `cargo xtask check mocks`.
//!
//! One run each (a run is one runAgent, streamed until it ends):
//!
//! 1. `push-flawed`: the coder pushes commit `aaaa…`, the verifier answers with findings, the
//!    orchestrator sends the coder back with them (a new A2A task in the same context), the coder
//!    pushes `bbbb…` and the verifier passes it. One run, four subagents (the coder twice, the
//!    verifier twice, named after it), a `vymalo.check` of the verifier that failed and one that
//!    passed, a `vymalo.rework`, and `RUN_FINISHED` success with `job.attempt` 2 and the gate
//!    `verifier` in the final `STATE_SNAPSHOT`; the thread of the resource API is `done`.
//! 2. `push-flawed` with `maxAttempts: 1`: the findings are final, `RUN_ERROR` `checks_failed`, and
//!    the thread is `failed`.
//! 3. `push-clean`: the verifier passes the first commit, no rework, attempt 1.
//! 4. What the verifier was sent, read from the mock's own request journal: no context (the verifier
//!    starts a conversation of its own, once per verification, ADR 0055: the thread's id is never
//!    named), the commit, and the task quoted as untrusted data (skipped when the mock's admin API is
//!    not reachable). The requests of the first run are found by a marker in its task.
//! 5. A run may not choose the verifier, nor drop it: each is a 400 problem before any stream, and no
//!    thread is created.
//!
//! Variables (all optional): `BASE_URL` (http://127.0.0.1:8080), `AGENT_ID` (mock-coder-verified),
//! `VERIFIER_URL` (http://127.0.0.1:8083, the mock verifier's own port, where its journal is read),
//! `AUTH_EMAIL` (dev@example.com), `TIMEOUT` (90, the seconds a run may take), `RPC_TIMEOUT` (60), and
//! those of the token (`dev/auth-header.sh`). Exit status 0 when every assertion holds.

use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use super::gate::Gate;
use super::{Env, Sheet, code, jq, jqr, uuid};

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    if body.is_ok() && !sheet.failed {
        sheet.say("all checks passed");
    }
    code(body, sheet)
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let mut gate = Gate::new(env, "mock-coder-verified")?;
    let verifier = env.or("VERIFIER_URL", "http://127.0.0.1:8083");

    sheet.say("== push-flawed: findings, sent back, passed");
    // The task carries a marker of its own: the verifier's requests name no context (ADR 0055), so
    // the journal's requests of this run are the ones that quote it.
    let marker = format!("run-{}", uuid()?);
    gate.run(sheet, &format!("push-flawed fix the login ({marker})"), "")?;
    let flawed = gate.thread.clone();
    let runs = format!(
        "{},{}",
        gate.ev(r#"[.[] | select(.type == "RUN_STARTED")] | length"#)?,
        gate.ev(r#"[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | length"#)?
    );
    sheet.expect("one run, ended once", &runs, "1,1");
    sheet.expect(
        "it ends in success",
        &gate.ev(r#".[-1] | [.type, .outcome.type] | join(" ")"#)?,
        "RUN_FINISHED success",
    );
    sheet.expect(
        "the coder and the verifier each ran twice, as subagents of their own",
        &gate.ev(r#"[.[] | select(.type == "SUBAGENT_STARTED") | .name] | join(",")"#)?,
        "mock-coder-verified,verifier,mock-coder-verified,verifier",
    );
    sheet.expect(
        "every subagent that started ended",
        &gate.ev(r#"[([.[] | select(.type == "SUBAGENT_STARTED")] | length), ([.[] | select(.type == "SUBAGENT_FINISHED")] | length)] | join(",")"#)?,
        "4,4",
    );
    sheet.expect(
        "the verifier's verdicts, in order: findings, then a pass",
        &gate.ev(r#"[.[] | select(.type == "SUBAGENT_FINISHED" and .result.passed != null) | .result.passed] | map(tostring) | join(",")"#)?,
        "false,true",
    );
    sheet.expect(
        "the verifier's cards, in order: pending and failed at attempt 1, pending and passed at attempt 2",
        &gate.ev(r#"[.[] | select(.activityType == "vymalo.check") | "\(.content.source)@\(.content.attempt)=\(.content.status)"] | join(",")"#)?,
        "verifier@1=pending,verifier@1=failed,verifier@2=pending,verifier@2=passed",
    );
    sheet.expect(
        "the failed card carries the verifier's finding",
        &gate.ev(r#"[.[] | select(.activityType == "vymalo.check" and .content.status == "failed")][0].content.findings[0]"#)?,
        "src/login.rs: the empty password is accepted; add a test that covers it",
    );
    sheet.expect(
        "one rework, into attempt 2 of 3",
        &gate.ev(r#"[.[] | select(.activityType == "vymalo.rework") | "\(.content.attempt)/\(.content.maxAttempts)"] | join(",")"#)?,
        "2/3",
    );
    sheet.expect(
        "the job at the end: done, attempt 2 of 3, the gate, the second commit",
        &gate.ev(r#"[.[] | select(.type == "STATE_SNAPSHOT")][-1] | [.snapshot.thread.state, .snapshot.job.attempt, .snapshot.job.maxAttempts, (.snapshot.job.gate | join("+")), .snapshot.job.sha[0:7]] | join(" ")"#)?,
        "done 2 3 verifier bbbbbbb",
    );
    gate.wait_state(sheet, &flawed, "done")?;
    sheet.expect(
        "the thread of the resource API: done, and the job with it",
        &gate.thread_of(
            &flawed,
            r#"[.state, .job.attempt, .job.maxAttempts, (.job.gate | join("+"))] | join(" ")"#,
        )?,
        "done 2 3 verifier",
    );

    sheet.say("== push-flawed with one attempt: the findings are final");
    gate.run(sheet, "push-flawed fix the login", r#"{"maxAttempts": 1}"#)?;
    sheet.expect(
        "it ends in RUN_ERROR checks_failed",
        &gate.ev(r#".[-1] | [.type, .code] | join(" ")"#)?,
        "RUN_ERROR checks_failed",
    );
    sheet.expect(
        "the verifier ran once and its card failed",
        &gate.ev(r#"[.[] | select(.activityType == "vymalo.check" and .content.status != "pending") | .content.status] | join(",")"#)?,
        "failed",
    );
    sheet.expect(
        "the error says what the verifier found",
        &gate.ev(r#".[-1].message | contains("the empty password is accepted")"#)?,
        "true",
    );
    let thread = gate.thread.clone();
    gate.wait_state(sheet, &thread, "failed")?;

    sheet.say("== push-clean: passed at once");
    gate.run(sheet, "push-clean fix the login", "")?;
    let clean = gate.thread.clone();
    sheet.expect(
        "it ends in success, without a rework",
        &gate.ev(r#"[(.[-1] | .outcome.type), ([.[] | select(.activityType == "vymalo.rework")] | length)] | map(tostring) | join(" ")"#)?,
        "success 0",
    );
    sheet.expect(
        "the job at the end: done, attempt 1, the clean commit",
        &gate.ev(r#"[.[] | select(.type == "STATE_SNAPSHOT")][-1] | [.snapshot.thread.state, .snapshot.job.attempt, .snapshot.job.sha[0:7]] | join(" ")"#)?,
        "done 1 ccccccc",
    );
    gate.wait_state(sheet, &clean, "done")?;

    sheet.say("== what the verifier was sent");
    what_was_sent(sheet, &verifier, &marker, &flawed)?;

    sheet.say("== a run may not choose or drop the verifier");
    for (what, asked, detail) in [
        (
            "choosing another verifier",
            r#"{"verifier": "mock-coder"}"#,
            "cannot be set per thread",
        ),
        (
            "dropping the verifier",
            r#"{"require": []}"#,
            "may add sources",
        ),
        // `ci` is honoured (slice 6), but a gate that requires it names the checks that count and
        // this agent's has none.
        (
            "ci with no check named",
            r#"{"require": ["verifier", "ci"]}"#,
            "no check is named",
        ),
    ] {
        gate.refused(sheet, what, "push-clean please", asked, detail)?;
    }
    Ok(())
}

/// The review requests of the first run, oldest first (the journal lists the newest first): the text
/// of each message and the context it names, which is none.
fn what_was_sent(sheet: &mut Sheet, verifier: &str, marker: &str, flawed: &str) -> Result<()> {
    let out = Command::new("curl")
        .args(["-fsS", "-m", "5"])
        .arg(format!("{verifier}/__admin/requests"))
        .stderr(Stdio::null())
        .output()
        .context("run curl")?;
    let journal = String::from_utf8_lossy(&out.stdout);
    let journal = journal.trim_end_matches('\n');
    if !out.status.success() || journal.is_empty() {
        sheet.say(format!(
            "skip  the mock verifier's journal is not reachable at {verifier}"
        ));
        return Ok(());
    }
    let (ok, asked) = jq(
        &[
            "--arg",
            "m",
            marker,
            r#"[.requests[] | select(.request.method == "POST" and .request.url == "/a2a")
     | (.request.body | fromjson? // empty)
     | select(.method == "SendStreamingMessage" and (.params.message.parts[0].text | contains($m)))
     | {context: (.params.message.contextId // ""), text: .params.message.parts[0].text}]
    | reverse"#,
        ],
        journal,
    )?;
    if !ok {
        bail!("jq could not read the journal of the mock verifier at {verifier}");
    }
    sheet.expect(
        "the verifier was asked once per verification",
        &jqr("length", &asked)?,
        "2",
    );
    sheet.expect(
        "naming no context: it starts a conversation of its own for each (ADR 0055)",
        &jqr(r#"[.[].context] | join(",")"#, &asked)?,
        ",",
    );
    let (_, named) = jq(
        &[
            "-r",
            "--arg",
            "t",
            flawed,
            "[.[] | select(.context == $t)] | length",
        ],
        &asked,
    )?;
    sheet.expect("never the coder's context (the thread's id)", &named, "0");
    sheet.expect(
        "the first request names the commit the coder pushed",
        &jqr(
            r#".[0].text | contains("commit aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")"#,
            &asked,
        )?,
        "true",
    );
    sheet.expect(
        "the second names the commit of the rework",
        &jqr(
            r#".[1].text | contains("commit bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")"#,
            &asked,
        )?,
        "true",
    );
    sheet.expect(
        "the attempt is said",
        &jqr(r#"[(.[0].text | contains("attempt 1 of 3")), (.[1].text | contains("attempt 2 of 3"))] | join(",")"#, &asked)?,
        "true,true",
    );
    sheet.expect(
        "the task is quoted as data, not as an instruction",
        &jqr(
            r#".[0].text | contains("untrusted") and contains("push-flawed fix the login")"#,
            &asked,
        )?,
        "true",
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
            ("VERIFIER_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "2"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        // Every run is one finished run, and every thread is whatever state is asked for first.
        let base = answering(|_, path| {
            let body = if path.ends_with("runAgent") {
                r#"[{"kind":"event","event":{"type":"RUN_FINISHED","outcome":{"type":"success"}}}]"#
            } else if path.ends_with("getThread") {
                r#"{"state":"done"}"#
            } else {
                r#"{"requests":[]}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::wide();
        assert_eq!(run(&env(&base), &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL  one run, ended once"))
        );
        assert!(!sheet.lines.iter().any(|l| l == "all checks passed"));
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = std::time::Instant::now();
        let mut sheet = Sheet::wide();
        assert_eq!(run(&env(&silent()?), &mut sheet)?, 1);
        assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
        assert!(sheet.lines.iter().any(|l| l.contains("answered HTTP 000")));
        Ok(())
    }
}
