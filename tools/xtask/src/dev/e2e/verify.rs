//! The verification gate (ADR 0018) of a running stack over AG-UI, the way the web does it, and what
//! a user would see. It needs `mock-coder-gated` (dev/agents.yaml: the WireMock coder under
//! `gate: {require: [agent-checks]}`) and its scenarios `red-once` and `red-always`
//! (dev/wiremock/agent, checked by `cargo xtask check mocks`).
//!
//! One run each (a run is one runAgent, streamed until it ends):
//!
//! 1. `red-once`: the agent's own checks fail, the orchestrator sends the agent back with the
//!    findings (a new A2A task in the same context), the second attempt passes. One run, two
//!    subagents, a `vymalo.check` that failed and one that passed, a `vymalo.rework`, and the run ends
//!    `RUN_FINISHED` success with `job.attempt` 2 in the final `STATE_SNAPSHOT`; the thread of the
//!    resource API is `done` and carries the same job, and its export holds the whole job with the
//!    commit that passed and the rework in the log.
//! 2. `red-always`: three attempts (the default), then `RUN_ERROR` with `code: "checks_failed"`;
//!    the thread is `failed`.
//! 3. A run may lower the attempts in `forwardedProps["vymalo.gate"]`: `maxAttempts: 2` ends after two.
//!    3b. An answer is not verified (ADR 0018, status note of 2026-10-04: only pushed work is verified).
//! 4. A run may not weaken the gate or ask for more than the deployment can honour: removing the
//!    source, more attempts than ORCH_MAX_ATTEMPTS_CAP, `ci` where no check is named and `verifier`
//!    where no verifier agent is configured are each a 400 problem before any stream, and no thread
//!    is created.
//!
//! Variables (all optional): `BASE_URL` (http://127.0.0.1:8080), `AGENT_ID` (mock-coder-gated),
//! `AUTH_EMAIL` (dev@example.com), `TIMEOUT` (90, the seconds a run may take), `RPC_TIMEOUT` (60),
//! and those of the token (`dev/auth-header.sh`). Exit status 0 when every assertion holds.

use anyhow::Result;

use super::gate::Gate;
use super::{Env, Sheet, code};

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    if body.is_ok() && !sheet.failed {
        sheet.say("all checks passed");
    }
    code(body, sheet)
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let mut gate = Gate::new(env, "mock-coder-gated")?;

    sheet.say("== red-once: red, sent back, green");
    gate.run(sheet, "red-once fix the login", "")?;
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
        "the agent ran twice: two subagents, each finished",
        &gate.ev(r#"[([.[] | select(.type == "SUBAGENT_STARTED")] | length), ([.[] | select(.type == "SUBAGENT_FINISHED")] | length)] | join(",")"#)?,
        "2,2",
    );
    sheet.expect(
        "the checks, in order: failed at attempt 1, passed at attempt 2",
        &gate.ev(r#"[.[] | select(.activityType == "vymalo.check") | "\(.content.attempt)=\(.content.status)"] | join(",")"#)?,
        "1=failed,2=passed",
    );
    sheet.expect(
        "the failed check says what is wrong",
        &gate.ev(r#"[.[] | select(.activityType == "vymalo.check" and .content.status == "failed")][0].content.findings[0]"#)?,
        "red-once: tests::login fails: expected 200, got 500",
    );
    sheet.expect(
        "one rework, into attempt 2 of 3",
        &gate.ev(r#"[.[] | select(.activityType == "vymalo.rework") | "\(.content.attempt)/\(.content.maxAttempts)"] | join(",")"#)?,
        "2/3",
    );
    sheet.expect(
        "the job at the end: done, attempt 2 of 3, the gate, the second commit",
        &gate.ev(r#"[.[] | select(.type == "STATE_SNAPSHOT")][-1] | [.snapshot.thread.state, .snapshot.job.attempt, .snapshot.job.maxAttempts, (.snapshot.job.gate | join("+")), .snapshot.job.sha[0:7]] | join(" ")"#)?,
        "done 2 3 agent_checks 2222222",
    );
    let thread = gate.thread.clone();
    gate.wait_state(sheet, &thread, "done")?;
    sheet.expect(
        "the thread of the resource API: done, and the job with it",
        &gate.thread_of(
            &thread,
            r#"[.state, .job.attempt, .job.maxAttempts, (.job.gate | join("+"))] | join(" ")"#,
        )?,
        "done 2 3 agent_checks",
    );
    sheet.expect(
        "its export (cargo xtask dev export-thread): the whole job, the commit that passed, and a log with the rework in it",
        &gate.export_of(&thread, r#"[.format, .version, .job.attempt, .job.pushed.commit[0:7], (.events | length > 0), ([.events[] | select(.kind == "rework")] | length)] | join(" ")"#)?,
        "another-agentic-system/thread-export 1 2 2222222 true 1",
    );

    sheet.say("== red-always: three attempts, then checks_failed");
    gate.run(sheet, "red-always fix the login", "")?;
    sheet.expect(
        "it ends in RUN_ERROR checks_failed",
        &gate.ev(r#".[-1] | [.type, .code] | join(" ")"#)?,
        "RUN_ERROR checks_failed",
    );
    sheet.expect(
        "one check per attempt, all failed",
        &gate.ev(r#"[.[] | select(.activityType == "vymalo.check") | "\(.content.attempt)=\(.content.status)"] | join(",")"#)?,
        "1=failed,2=failed,3=failed",
    );
    sheet.expect(
        "two reworks: into attempts 2 and 3",
        &gate.ev(
            r#"[.[] | select(.activityType == "vymalo.rework") | .content.attempt] | join(",")"#,
        )?,
        "2,3",
    );
    sheet.expect(
        "the last state: failed at attempt 3 of 3",
        &gate.ev(r#"[.[] | select(.type == "STATE_SNAPSHOT")][-1] | [.snapshot.thread.state, .snapshot.job.attempt, .snapshot.job.maxAttempts] | join(" ")"#)?,
        "failed 3 3",
    );
    let thread = gate.thread.clone();
    gate.wait_state(sheet, &thread, "failed")?;
    sheet.expect(
        "the thread of the resource API: failed, at attempt 3",
        &gate.thread_of(&thread, r#"[.state, .job.attempt] | join(" ")"#)?,
        "failed 3",
    );

    sheet.say("== an answer: nothing pushed, so nothing verified");
    // The default script of the mock reports a pull request artifact and no `branch`, and no
    // `checks`: the gate has no pushed commit to judge, so the job is done on its first attempt.
    gate.run(sheet, "what is this repository about", "")?;
    sheet.expect(
        "it ends in success",
        &gate.ev(r#".[-1] | [.type, .outcome.type] | join(" ")"#)?,
        "RUN_FINISHED success",
    );
    sheet.expect(
        "no check and no rework: nothing was pushed, so there was nothing to verify",
        &gate.ev(r#"[.[] | select(.activityType == "vymalo.check" or .activityType == "vymalo.rework")] | length"#)?,
        "0",
    );
    sheet.expect(
        "the thread was never said to be verifying",
        &gate.ev(r#"[.[] | select(.type == "STATE_SNAPSHOT" and .snapshot.thread.state == "verifying")] | length"#)?,
        "0",
    );
    sheet.expect(
        "the job at the end: done at attempt 1 of 3, the gate in force, no commit",
        &gate.ev(r#"[.[] | select(.type == "STATE_SNAPSHOT")][-1] | [.snapshot.thread.state, .snapshot.job.attempt, .snapshot.job.maxAttempts, (.snapshot.job.gate | join("+")), (.snapshot.job.sha // "none")] | join(" ")"#)?,
        "done 1 3 agent_checks none",
    );
    let thread = gate.thread.clone();
    gate.wait_state(sheet, &thread, "done")?;
    sheet.expect(
        "the thread of the resource API: done at attempt 1",
        &gate.thread_of(&thread, r#"[.state, .job.attempt] | join(" ")"#)?,
        "done 1",
    );
    sheet.expect(
        "its export: no check_result, no rework and no error in the log",
        &gate.export_of(&thread, r#"[.events[] | select(.kind == "check_result" or .kind == "rework" or .kind == "error")] | length"#)?,
        "0",
    );

    sheet.say("== a run may lower the attempts");
    gate.run(sheet, "red-always fix the login", r#"{"maxAttempts": 2}"#)?;
    sheet.expect(
        "it fails after two attempts",
        &gate.ev(r#"[(.[-1] | .code), ([.[] | select(.activityType == "vymalo.check")] | length)] | join(" ")"#)?,
        "checks_failed 2",
    );

    sheet.say("== a run may not weaken the gate");
    for (what, asked, detail) in [
        (
            "removing the source",
            r#"{"require": []}"#,
            "may add sources",
        ),
        (
            "more attempts than the cap",
            r#"{"maxAttempts": 99}"#,
            "maxAttempts",
        ),
        (
            "ci with no check named",
            r#"{"require": ["agent-checks", "ci"]}"#,
            "no check is named",
        ),
        (
            "the verifier with no verifier agent",
            r#"{"require": ["agent-checks", "verifier"]}"#,
            "no verifier agent is configured",
        ),
    ] {
        gate.refused(sheet, what, "red-once please", asked, detail)?;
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
            ("TIMEOUT", "2"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        // A stack whose runs are one finished run, and whose threads are not the gate's.
        let base = answering(|_, path| {
            let body = if path.ends_with("runAgent") {
                r#"[{"kind":"event","event":{"type":"RUN_STARTED"}},{"kind":"event","event":{"type":"RUN_FINISHED","outcome":{"type":"success"}}}]"#
            } else {
                r#"{"state":"done"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::wide();
        // `red-always` is waited for as `failed`, which this stack never says.
        let exit = run(&env(&base), &mut sheet)?;
        assert_eq!(exit, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL  it ends in RUN_ERROR"))
        );
        assert!(!sheet.lines.iter().any(|l| l == "all checks passed"));
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = std::time::Instant::now();
        let mut sheet = Sheet::wide();
        assert_eq!(run(&env(&silent()?), &mut sheet)?, 1);
        // One run of TIMEOUT seconds, and nothing after it.
        assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.contains("runAgent mock-coder-gated answered HTTP 000"))
        );
        Ok(())
    }
}
