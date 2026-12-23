//! A schedule the agent keeps (schedules/v1, docs/api/schedules-v1.md, `source: "agent"`).
//!
//! The agent is `mock-schedules` (dev/wiremock/schedules): its card lists schedules/v1, it keeps one
//! fixed schedule `mock-1`, and ListTasks returns one completed firing of it. The people are those of
//! [`super::schedules`].
//!
//! What it checks:
//! * OFFERED: a schedule for mock-schedules with no `source` is kept by the agent (`source: agent`);
//!   `source: orchestrator` is kept here even though the agent offers;
//! * NOT OFFERED: `source: agent` for `chat`, whose card lists no schedules/v1, is 422
//!   `agent_schedules_not_offered`;
//! * FIRING: within `FIRE_WAIT` the agent's schedule has a `threadId`, and that thread holds the
//!   prompt and the agent's answer `scheduled run complete`;
//! * NOBODY ELSE: the other person lists none and gets 404 for a read and a delete;
//! * DELETE: 200 for the owner (the agent is asked first), then 404.
//!
//! Variables: `BASE_URL`, `OWNER_EMAIL`, `OTHER_EMAIL`, `FIRE_WAIT` (90: the worker reads the agent
//! every 30 s), `RPC_TIMEOUT`. It ends with no verdict line: the exit code is the verdict.

use anyhow::Result;

use super::rpc::{Arg, Rpc};
use super::schedules::{
    CRON, People, code_of, create, field, held, history, run_id, schedule, taken,
};
use super::{Env, Sheet, code, jq};

/// A message is a `TEXT_MESSAGE_START` and its words are the `delta` of the `TEXT_MESSAGE_CONTENT`
/// events with its `messageId`. This opens a jq array of {role, text}.
const MESSAGES: &str = r#"[.frames[]?.event as $e | select($e.type == "TEXT_MESSAGE_START")
  | {role: $e.role, text: ([.frames[]?.event | select(.type == "TEXT_MESSAGE_CONTENT" and .messageId == $e.messageId) | .delta] | join(""))}"#;

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let people = People::of(env, 90)?;
    let body = body(&people, sheet);
    let code = code(body, sheet);
    people.purge()?;
    code
}

fn body(people: &People, sheet: &mut Sheet) -> Result<()> {
    let (owner, other) = (&people.owner, &people.other);
    people.purge()?;
    let run = run_id()?;
    let prompt = format!("agent scheduled hello {run}");

    let agent_id = offered(owner, sheet, &run, &prompt)?;
    not_offered(owner, sheet, &run, &prompt)?;

    sheet.say("== firing");
    let (_, thread) = people.firing(&agent_id)?;
    if thread.is_empty() {
        sheet.bad(&format!("no firing within {}s", people.fire_wait));
    } else {
        sheet.ok("the agent's firing reached a thread");
        let page = history(owner, &thread)?.body;
        let count = format!("{MESSAGES}| select(.text == $p)] | length");
        let (ok, seen) = jq(&["--arg", "p", &prompt, &count], &page)?;
        sheet.check(
            ok && seen.parse::<u64>().is_ok_and(|n| n >= 1),
            "the history has the prompt",
            "the prompt is not in the history",
        );
        let count = format!(r#"{MESSAGES}| select(.text == "scheduled run complete")] | length"#);
        let (ok, answered) = jq(&[&count], &page)?;
        sheet.check(
            ok && answered.parse::<u64>().is_ok_and(|n| n >= 1),
            "the history has the agent's answer",
            "the answer is not in the history",
        );
    }

    let id = [Arg::Text("scheduleId", &agent_id)];
    sheet.say("== nobody else");
    sheet.expect("the other person lists none", &held(other, &[])?, "0");
    sheet.expect("read", &other.status("getSchedule", &id)?, "404");
    sheet.expect("delete", &other.status("deleteSchedule", &id)?, "404");

    sheet.say("== delete");
    sheet.expect(
        "delete: status",
        &owner.status("deleteSchedule", &id)?,
        "200",
    );
    sheet.expect("then 404", &owner.status("getSchedule", &id)?, "404");
    Ok(())
}

/// The schedule the agent keeps, and one kept here beside it: the id of the first.
fn offered(owner: &Rpc, sheet: &mut Sheet, run: &str, prompt: &str) -> Result<String> {
    sheet.say("== offered");
    let reply = create(owner, &schedule("mock-schedules", prompt, CRON, "")?)?;
    sheet.expect("create at the agent: status", &reply.status, "200");
    let agent_id = taken(&reply, ".id")?;
    sheet.expect("kept by the agent", &field(&reply, ".source")?, "agent");
    sheet.expect("no thread yet", &field(&reply, ".threadId")?, "");
    let own = format!("own {run}");
    let reply = create(
        owner,
        &schedule("mock-schedules", &own, CRON, "orchestrator")?,
    )?;
    sheet.expect("explicit orchestrator: status", &reply.status, "200");
    sheet.expect("kept here", &field(&reply, ".source")?, "orchestrator");
    sheet.expect(
        "has a next due",
        &field(&reply, ".nextDue | type")?,
        "string",
    );
    sheet.expect("the list has both", &held(owner, &[])?, "2");
    Ok(agent_id)
}

fn not_offered(owner: &Rpc, sheet: &mut Sheet, run: &str, prompt: &str) -> Result<()> {
    sheet.say("== not offered");
    let reply = create(owner, &schedule("chat", prompt, CRON, "agent")?)?;
    sheet.expect(
        "source agent for a card without the extension: status",
        &reply.status,
        "422",
    );
    sheet.expect("code", &code_of(&reply)?, "agent_schedules_not_offered");
    sheet.expect("nothing more stored", &held(owner, &[])?, "2");
    let reply = create(owner, &schedule("chat", &format!("chat {run}"), CRON, "")?)?;
    sheet.expect(
        "plain agent gets the orchestrator's: status",
        &reply.status,
        "200",
    );
    sheet.expect(
        "source of a plain agent",
        &field(&reply, ".source")?,
        "orchestrator",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::testing::{answering, silent};
    use super::*;

    fn env(base: &str) -> Env {
        Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("FIRE_WAIT", "1"),
            ("RPC_TIMEOUT", "1"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| (200, r#"{"held":0,"items":[]}"#.into()))?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l == "FAIL the list has both: expected '2', got '0'"),
            "{:?}",
            sheet.lines
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(run(&env(&silent()?), &mut Sheet::new())?, 1);
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }
}
