//! A person's schedules (docs/api/schedules-v1.md): a prompt is sent to an agent at a chosen time, in
//! one thread of the person's, and works with any A2A agent: it needs nothing from the agent.
//! `agent_schedules` shares the two people and the helpers of this module.
//!
//! The agent is `chat`, on the scripted mock model. The people are users of dev/mock-oidc/users.json:
//! schedules@example.com owns the schedules and schedules-other@example.com must never see them.
//!
//! What it checks:
//! * REFUSALS: an unknown agent, an empty prompt, a four-field cron, a cron that never fires, an
//!   unknown zone and an `at` in the past are each a 422 with their code, and nothing is stored;
//! * CREATE: a schedule with `at` eight seconds ahead has `source: orchestrator`, a `nextDue` and no
//!   `threadId`; a daily cron schedule is made beside it; the list has both and `agent=` narrows it;
//! * FIRING: within `FIRE_WAIT` the `at` schedule has a `threadId` and no `nextDue`, and that thread's
//!   history holds a user message with the prompt and the origin `schedule`;
//! * THE CRON ONE: it has not fired and still has a `nextDue`;
//! * NOBODY ELSE: the other person lists none, and gets 404 for a read and a delete of the id;
//! * DELETE: 200 for the owner, then 404; the fired thread stays.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `OWNER_EMAIL` (schedules@example.com),
//! `OTHER_EMAIL` (schedules-other@example.com), `FIRE_WAIT` (60, the seconds to wait for the firing),
//! `RPC_TIMEOUT` (60). Both people's schedules are deleted before and after.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header};
use super::{Env, Sheet, Stop, finished, jq};

const SECOND: Duration = Duration::from_secs(1);
pub(super) const CRON: &str = r#"{"kind":"cron","cron":"0 9 * * *","zone":"UTC"}"#;

/// The two people, and how long the firing may take.
pub(super) struct People {
    pub owner: Rpc,
    pub other: Rpc,
    pub fire_wait: u64,
}

impl People {
    pub(super) fn of(env: &Env, fire_wait: u64) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let person = |variable: &str, default: &str| -> Result<Rpc> {
            let auth = auth_header(env, &env.or(variable, default))?;
            Rpc::new(env, &base, auth)
        };
        Ok(Self {
            owner: person("OWNER_EMAIL", "schedules@example.com")?,
            other: person("OTHER_EMAIL", "schedules-other@example.com")?,
            fire_wait: env.seconds("FIRE_WAIT", fire_wait)?,
        })
    }

    /// Deletes every schedule of both people.
    pub(super) fn purge(&self) -> Result<()> {
        purge(&self.owner)?;
        purge(&self.other)
    }

    /// Looks at the schedule each second until it has a thread, for `fire_wait` looks: the last
    /// answer and the thread, empty when there is none.
    pub(super) fn firing(&self, id: &str) -> Result<(Reply, String)> {
        let mut last = Reply {
            status: String::new(),
            body: String::new(),
            error: String::new(),
        };
        for _ in 0..self.fire_wait {
            last = self
                .owner
                .call("getSchedule", &[Arg::Text("scheduleId", id)])?;
            let thread = taken(&last, ".threadId")?;
            if !thread.is_empty() {
                return Ok((last, thread));
            }
            std::thread::sleep(SECOND);
        }
        Ok((last, String::new()))
    }
}

fn purge(person: &Rpc) -> Result<()> {
    let list = person.call("listSchedules", &[])?;
    if list.status != "200" {
        return Ok(());
    }
    let (_, ids) = jq(&["-r", ".items[].id"], &list.body)?;
    for id in ids.split_whitespace() {
        person.call("deleteSchedule", &[Arg::Text("scheduleId", id)])?;
    }
    Ok(())
}

/// The member of an answer as `jq -r "(program) | select(. != null)"` printed it.
pub(super) fn field(reply: &Reply, program: &str) -> Result<String> {
    Ok(jq(&["-r", &selected(program)], &reply.body)?.1)
}

/// [`field`], where the script assigned it: an answer jq cannot read ends the scenario with jq's own
/// exit 5, as `set -e` did.
pub(super) fn taken(reply: &Reply, program: &str) -> Result<String> {
    let (ok, out) = jq(&["-r", &selected(program)], &reply.body)?;
    if ok { Ok(out) } else { Err(Stop(5).into()) }
}

fn selected(program: &str) -> String {
    format!("({program}) | select(. != null)")
}

/// The code that leads the message of a refusal (`sed 's/:.*//'`).
pub(super) fn code_of(reply: &Reply) -> Result<String> {
    let message = field(reply, ".message")?;
    Ok(message
        .lines()
        .map(|l| l.split(':').next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n"))
}

/// The body of createSchedule; `source` is left out when empty.
pub(super) fn schedule(agent: &str, prompt: &str, timetable: &str, source: &str) -> Result<String> {
    Ok(jq(
        &[
            "-cn",
            "--arg",
            "a",
            agent,
            "--arg",
            "p",
            prompt,
            "--argjson",
            "t",
            timetable,
            "--arg",
            "s",
            source,
            r#"{agent:$a,prompt:$p,timetable:$t} + (if $s == "" then {} else {source:$s} end)"#,
        ],
        "",
    )?
    .1)
}

pub(super) fn create(person: &Rpc, body: &str) -> Result<Reply> {
    person.call("createSchedule", &[Arg::Json("body", body)])
}

pub(super) fn held(person: &Rpc, args: &[Arg]) -> Result<String> {
    field(&person.call("listSchedules", args)?, ".held")
}

/// Letters that no other run has: the process and the time, their digits as a to j.
pub(super) fn run_id() -> Result<String> {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    Ok(format!("{}{seconds}", std::process::id())
        .bytes()
        .map(|b| char::from(b - b'0' + b'a'))
        .collect())
}

/// The history of a thread (`getThreadHistory`), the page of AG-UI frames (docs/api/history.md).
pub(super) fn history(person: &Rpc, thread: &str) -> Result<Reply> {
    person.call("getThreadHistory", &[Arg::Text("threadId", thread)])
}

/// A user message is a `TEXT_MESSAGE_START` (role `user`, `metadata["vymalo.origin"]` set when it was
/// not typed in the chat: `schedule` for a firing) and its words are the `delta` of the
/// `TEXT_MESSAGE_CONTENT` events with the same `messageId`. This opens a jq array of
/// {text, origin}, one per user message; a caller closes it with `| select(...)] | ...`.
const USER_PROMPTS: &str = r#"[.frames[]?.event as $e | select($e.type == "TEXT_MESSAGE_START" and $e.role == "user")
  | {origin: ($e.metadata["vymalo.origin"] // "chat"), text: ([.frames[]?.event | select(.type == "TEXT_MESSAGE_CONTENT" and .messageId == $e.messageId) | .delta] | join(""))}"#;

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let people = People::of(env, 60)?;
    let body = body(&people, sheet);
    let code = finished(sheet, body, "schedules e2e");
    people.purge()?;
    code
}

fn body(people: &People, sheet: &mut Sheet) -> Result<()> {
    let (owner, other) = (&people.owner, &people.other);
    sheet.say("== clean up");
    people.purge()?;
    let run = run_id()?;
    let prompt = format!("scheduled hello {run}");

    sheet.say("== refusals");
    refusals(owner, sheet, &prompt)?;

    sheet.say("== create");
    let at = jq(&["-rn", "now + 8 | floor | todate"], "")?.1;
    let at = format!(r#"{{"kind":"at","at":"{at}"}}"#);
    let reply = create(owner, &schedule("chat", &prompt, &at, "")?)?;
    sheet.expect("create at: status", &reply.status, "200");
    let at_id = taken(&reply, ".id")?;
    sheet.expect("source", &field(&reply, ".source")?, "orchestrator");
    sheet.expect(
        "has a next due",
        &field(&reply, ".nextDue | type")?,
        "string",
    );
    sheet.expect("no thread yet", &field(&reply, ".threadId")?, "");
    let reply = create(owner, &schedule("chat", &format!("daily {run}"), CRON, "")?)?;
    sheet.expect("create cron: status", &reply.status, "200");
    let cron_id = taken(&reply, ".id")?;
    sheet.expect("list has both", &held(owner, &[])?, "2");
    sheet.expect(
        "agent filter",
        &held(owner, &[Arg::Text("agent", "researcher")])?,
        "0",
    );

    sheet.say("== firing");
    let (last, thread) = people.firing(&at_id)?;
    if thread.is_empty() {
        sheet.bad(&format!("no firing within {}s", people.fire_wait));
    } else {
        sheet.ok("the schedule fired and has a thread");
    }
    sheet.expect("the at schedule is spent", &field(&last, ".nextDue")?, "");
    if !thread.is_empty() {
        the_fired_thread(owner, sheet, &thread, &prompt)?;
    }

    sheet.say("== the cron one");
    let reply = owner.call("getSchedule", &[Arg::Text("scheduleId", &cron_id)])?;
    sheet.expect("no thread", &field(&reply, ".threadId")?, "");
    sheet.expect("still armed", &field(&reply, ".nextDue | type")?, "string");

    let cron = [Arg::Text("scheduleId", &cron_id)];
    sheet.say("== nobody else");
    sheet.expect("other lists none", &held(other, &[])?, "0");
    sheet.expect(
        "other read is 404",
        &other.status("getSchedule", &cron)?,
        "404",
    );
    sheet.expect(
        "other delete is 404",
        &other.status("deleteSchedule", &cron)?,
        "404",
    );

    sheet.say("== delete");
    sheet.expect(
        "owner delete",
        &owner.status("deleteSchedule", &cron)?,
        "200",
    );
    sheet.expect(
        "again is 404",
        &owner.status("deleteSchedule", &cron)?,
        "404",
    );
    if !thread.is_empty() {
        sheet.expect(
            "the fired thread stays",
            &owner.status("getThread", &[Arg::Text("threadId", &thread)])?,
            "200",
        );
    }
    Ok(())
}

fn refusals(owner: &Rpc, sheet: &mut Sheet, prompt: &str) -> Result<()> {
    let cases = [
        ("unknown agent", "unknown_agent", "nobody", prompt, CRON),
        ("empty prompt", "empty_prompt", "chat", "  ", CRON),
        (
            "four fields",
            "bad_cron",
            "chat",
            prompt,
            r#"{"kind":"cron","cron":"* * * *"}"#,
        ),
        (
            "never fires",
            "never_fires",
            "chat",
            prompt,
            r#"{"kind":"cron","cron":"0 0 30 2 *"}"#,
        ),
        (
            "unknown zone",
            "bad_zone",
            "chat",
            prompt,
            r#"{"kind":"cron","cron":"* * * * *","zone":"Mars/Base"}"#,
        ),
        (
            "at in the past",
            "at_in_past",
            "chat",
            prompt,
            r#"{"kind":"at","at":"2020-01-01T00:00:00Z"}"#,
        ),
    ];
    for (what, code, agent, text, timetable) in cases {
        let reply = create(owner, &schedule(agent, text, timetable, "")?)?;
        sheet.expect(&format!("{what}: status"), &reply.status, "422");
        sheet.expect(&format!("{what}: code"), &code_of(&reply)?, code);
    }
    sheet.expect("nothing stored", &held(owner, &[])?, "0");
    Ok(())
}

fn the_fired_thread(owner: &Rpc, sheet: &mut Sheet, thread: &str, prompt: &str) -> Result<()> {
    let count = format!("{USER_PROMPTS}| select(.text == $p)] | length");
    let mut page = String::new();
    let mut seen = 0;
    for _ in 0..30 {
        page = history(owner, thread)?.body;
        let (ok, n) = jq(&["--arg", "p", prompt, &count], &page)?;
        seen = if ok { n.parse().unwrap_or(0) } else { 0 };
        if seen >= 1 {
            break;
        }
        std::thread::sleep(SECOND);
    }
    sheet.check(
        seen >= 1,
        "the history has the prompt",
        "the prompt is not in the thread's history",
    );
    let marked =
        format!(r#"{USER_PROMPTS}| select(.text == $p and .origin == "schedule")] | length > 0"#);
    let (ok, marked) = jq(&["-r", "--arg", "p", prompt, &marked], &page)?;
    let marked = if ok { marked } else { "false".into() };
    sheet.expect("marked as a schedule firing", &marked, "true");
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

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
                .any(|l| l == "FAIL unknown agent: status: expected '422', got '200'"),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("schedules e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(run(&env(&silent()?), &mut Sheet::new())?, 1);
        assert!(
            started.elapsed() < Duration::from_secs(40),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }

    #[test]
    fn an_answer_that_cannot_be_read_ends_in_jqs_exit_5() -> Result<()> {
        let base = answering(|_, _| (502, "<html>".into()))?;
        assert_eq!(run(&env(&base), &mut Sheet::new())?, 5);
        Ok(())
    }
}
