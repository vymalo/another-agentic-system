//! Child sessions (child-sessions/v1, ADR 0072, docs/api/child-sessions-v1.md): a helper an agent runs
//! as a session is a thread of its own, nested under the parent's, whose log is the helper's round. The
//! parent's log says that it opened, reported and closed, once each; the helper's tokens are logged and
//! not counted, so the month holds the parent's totals alone; the AG-UI stream draws the session as a
//! subagent and a card in the parent's run.
//!
//! The agent is `mock-sessions` (dev/agents.yaml), a WireMock A2A agent (dev/wiremock/sessions) that
//! serves the extension as adam does (adam-a2a-runtime `subscribe.rs`, `session_events.rs`). A request
//! streams, over two seconds, a first Task that says its sessions (none yet), `working`, the event
//! `opened` (round 1), the step "Start planner", the helper's call report `h1` (glm-5.3-mini), the step
//! done, the parent's `p1` (glm-5.3) and `completed`. The helper still works when the parent ends: its
//! round (the task `<task>-s1`) is held for 2.5 s, then served by `SubscribeToTask` and `GetTask`, and
//! refused with InvalidParams to a request that does not activate the extension. So the parent ends
//! first, and the round's own object reports and closes the session.
//!
//! The first part checks that session, as `child-sessions@example.com` (dev/mock-oidc/users.json), which
//! no other scenario uses:
//! * both threads end `done`; the parent's log holds opened, its own `completed`, reported and closed,
//!   once each, naming the same child thread and session;
//! * there is exactly one child thread, nested under the parent and bound to `mock-sessions`, titled by
//!   the helper's description (the orchestrator's title model never titles a child); its log is the round
//!   and nothing the person sent, and its usage says `counted: false`;
//! * the agent was sent one message, the parent's, and nothing for the child; every call activated the
//!   extension;
//! * `getMyUsage` counts one more task and the parent's totals, written by hand from the mock: the
//!   helper's own totals are not counted a second time;
//! * the parent's AG-UI stream holds the subagent `planner`, suspended and then finished, and one
//!   `vymalo.session` card; the child's holds the `vymalo.job` card with the round.
//!
//! The second part is a person who drives a session (S3 of epic #332), as `PERSON_EMAIL` and with a
//! second parent: the refusals that cost the agent nothing, start, send, steer, stop, the agent's own
//! refusals, close, and the AG-UI cards. The mock keeps no state (the mappings 08*): the session id is
//! `<parent context>.keep-<true|false>.<message id>`, round 1 is the task of that id, held for 5 s, and
//! a message to the child context is always round 2, held for 8 s. A message that starts `[mock:hold]`
//! moves the WireMock scenario `sessions-hold`, so that round 2 is held 120 s (longer than the A2A
//! client's 75 s call timeout): a steer and a stop meet a round that still works, however slow the
//! runner is. A close of an idle session is a round of its own, so the mock's close is round 3.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL`
//! (child-sessions@example.com), `PERSON_EMAIL` (child-sessions-person@example.com), `MOCK_SESSIONS_URL`
//! (http://127.0.0.1:${MOCK_SESSIONS_PORT:-8102}), `TIMEOUT` (120, the seconds to wait for a thread to
//! stop), `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journal of `mock-sessions` first. A task is counted in the month of the latest
//! event that changed it (ADR 0065), so a run that crosses the end of a UTC month fails the usage check:
//! run it again. The orchestrator's side against the same mock is also `the_sessions_mock_*` of
//! orchestrator/crates/e2e/tests/wiremock_agent.rs.

use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::browser::NO_LOG;
use super::rail::invalid;
use super::rpc::{Arg, Reply, Rpc, auth_header, error_code};
use super::talk::with;
use super::{
    Env, Sheet, Stop, empty_journal, fetch, finished, jq, jq_or, jqr, message_input,
    require_agents, require_tools, reset_journal, run_message, uuid, wait_state,
};

const SESSIONS: &str = "https://agents.vymalo.com/a2a/extensions/child-sessions/v1";
const AGENT: &str = "mock-sessions";
const FIRST: &str = "child-sessions@example.com";
const EVERY: Duration = Duration::from_secs(1);

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let patience = Patience {
        titles: Duration::from_secs(15),
        messages: Duration::from_secs(30),
    };
    run_with(env, sheet, patience)
}

fn run_with(env: &Env, sheet: &mut Sheet, patience: Patience) -> Result<i32> {
    let body = body(env, sheet, patience);
    finished(sheet, body, "child sessions e2e")
}

/// How long the waits that `TIMEOUT` does not bound take at most.
struct Patience {
    /// For the orchestrator's own title and description.
    titles: Duration,
    /// For a message to reach the agent.
    messages: Duration,
}

struct Stack {
    rpc: Rpc,
    mock: String,
    timeout: u64,
    patience: Patience,
}

/// What the first line of `text` holds, at most `n` characters of it.
fn start_of(text: &str, n: usize) -> String {
    text.lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(n)
        .collect()
}

/// The JSON `value` after `program`, with `id` as `$id`.
fn edited(value: &str, id: &str, program: &str) -> Result<String> {
    Ok(jq(&["-c", "--arg", "id", id, program], value)?.1)
}

impl Stack {
    fn deadline(&self) -> Instant {
        Instant::now() + Duration::from_secs(self.timeout)
    }

    /// One run of `mock-sessions` on the thread, to its end: what `rpc_frames_code` printed, and the
    /// answer.
    fn message(&self, thread: &str, text: &str, props: &str) -> Result<(String, Reply)> {
        run_message(&self.rpc, AGENT, thread, text, props, self.timeout)
    }

    /// `<code> <the refusal's code>` of a run that is not to be accepted.
    fn refused(&self, thread: &str, text: &str, props: &str) -> Result<String> {
        let (code, reply) = self.message(thread, text, props)?;
        Ok(format!("{code} {}", error_code(&reply.body)?))
    }

    /// A procedure on a thread, with a body when there is one.
    fn post(&self, procedure: &str, thread: &str, body: Option<&str>) -> Result<Reply> {
        let mut args = vec![Arg::Text("threadId", thread)];
        args.extend(body.map(|body| Arg::Json("body", body)));
        self.rpc.call(procedure, &args)
    }

    /// `<status> <the refusal's code>` of a call that is not to be accepted.
    fn post_refused(&self, procedure: &str, thread: &str, body: &str) -> Result<String> {
        let reply = self.post(procedure, thread, Some(body))?;
        Ok(format!("{} {}", reply.status, error_code(&reply.body)?))
    }

    /// The state the thread stopped in, `none` without a thread.
    fn state(&self, thread: &str) -> Result<String> {
        if thread.is_empty() {
            return Ok("none".into());
        }
        wait_state(&self.rpc, thread, Duration::from_secs(2), self.timeout)
    }

    /// The body of a call, `otherwise` when it failed.
    fn body_or(&self, procedure: &str, args: &[Arg], otherwise: &str) -> Result<String> {
        let reply = self.rpc.call(procedure, args)?;
        Ok(if reply.ok() {
            reply.body
        } else {
            otherwise.into()
        })
    }

    fn thread(&self, thread: &str) -> Result<String> {
        self.body_or("getThread", &[Arg::Text("threadId", thread)], "{}")
    }

    fn list(&self) -> Result<String> {
        self.body_or("listThreads", &[Arg::Text("order", "rail")], "[]")
    }

    fn log(&self, thread: &str) -> Result<String> {
        self.rpc.export_or(thread, NO_LOG)
    }

    /// The thread's log once it holds `count` events of `kind`, or the last one read at `TIMEOUT`.
    fn log_with(&self, thread: &str, kind: &str, count: u64) -> Result<String> {
        let deadline = self.deadline();
        loop {
            let log = self.log(thread)?;
            let found = with(
                &log,
                &[("k", kind)],
                "[.events[] | select(.kind == $k)] | length",
            )?;
            if found.parse().unwrap_or(0) >= count || Instant::now() >= deadline {
                return Ok(log);
            }
            std::thread::sleep(EVERY);
        }
    }

    /// The thread's `childOf.state` once it is `want`, or the last one seen at `TIMEOUT`.
    fn session_state(&self, thread: &str, want: &str) -> Result<String> {
        let deadline = self.deadline();
        loop {
            let reply = self
                .rpc
                .call("getThread", &[Arg::Text("threadId", thread)])?;
            let state = jqr(".childOf.state // empty", &reply.body)?;
            if state == want || Instant::now() >= deadline {
                return Ok(state);
            }
            std::thread::sleep(EVERY);
        }
    }

    fn journal(&self) -> Result<String> {
        fetch(&format!("{}/__admin/requests", self.mock))
    }

    /// For each call of `method` the mock got, `<activated>|<task id>`: whether the A2A-Extensions
    /// header (its name in any case) names the extension, and the task the call named.
    fn calls(&self, method: &str) -> Result<Vec<String>> {
        let lines = with(
            &self.journal()?,
            &[("m", method), ("u", SESSIONS)],
            r#".requests[] | .request as $r | ($r.body | fromjson? // {}) as $b
    | select($b.method == $m)
    | ([$r.headers | to_entries[] | select(.key | ascii_downcase == "a2a-extensions") | .value
        | if type == "array" then join(",") else tostring end] | join(",") | contains($u)) as $a
    | "\($a)|\($b.params.id // "")""#,
        )?;
        Ok(lines.lines().map(String::from).collect())
    }

    /// For each message the mock got, `<start|close|msg>|<task or ->|<activated by the message>`.
    fn messages(&self) -> Result<Vec<String>> {
        let lines = with(
            &self.journal()?,
            &[("u", SESSIONS)],
            r#".requests[] | (.request.body | fromjson? // {}) | select(.method == "SendStreamingMessage") | .params.message as $m
    | ($m.metadata // {})[$u] as $x
    | "\(if $x.start then "start" elif $x.close then "close" else "msg" end)|\($m.taskId // "-")|\(($m.extensions // []) | index($u) != null)""#,
        )?;
        Ok(lines.lines().map(String::from).collect())
    }

    /// How many messages are `want`, once there is one, or when the patience ends.
    fn messages_like(&self, want: &str) -> Result<String> {
        let deadline = Instant::now() + self.patience.messages;
        loop {
            let found = self.messages()?.iter().filter(|m| *m == want).count();
            if found >= 1 || Instant::now() >= deadline {
                return Ok(found.to_string());
            }
            std::thread::sleep(EVERY);
        }
    }

    /// How many messages asked to close a session.
    fn closes(&self) -> Result<usize> {
        let messages = self.messages()?;
        Ok(messages.iter().filter(|m| m.starts_with("close|")).count())
    }

    /// Puts the WireMock scenarios of the mock back at their start.
    fn reset_scenarios(&self) -> Result<()> {
        // Best effort, as in the script: the checks say when a round is not the one expected.
        Command::new("curl")
            .args(["-s", "-o", "/dev/null", "--max-time", "30", "-X", "POST"])
            .arg(format!("{}/__admin/scenarios/reset", self.mock))
            .status()
            .context("run curl")?;
        Ok(())
    }
}

/// The lines, sorted, each once, joined with commas (`sort -u | paste -sd,`).
fn once_each(mut lines: Vec<String>) -> String {
    lines.sort();
    lines.dedup();
    lines.join(",")
}

/// The two threads of the agent's own session.
struct Session {
    parent: String,
    child: String,
    session: String,
    task: String,
    parent_log: String,
}

fn body(env: &Env, sheet: &mut Sheet, patience: Patience) -> Result<()> {
    let port = |name: &str, default: &str| format!("http://127.0.0.1:{}", env.or(name, default));
    let base = env.url("BASE_URL", &port("EDGE_PORT", "8080"));
    let email = env.or("AUTH_EMAIL", FIRST);
    let mut stack = Stack {
        rpc: Rpc::new(env, &base, auth_header(env, &email)?)?,
        mock: env.url("MOCK_SESSIONS_URL", &port("MOCK_SESSIONS_PORT", "8102")),
        timeout: env.seconds("TIMEOUT", 120)?,
        patience,
    };
    require_tools(&["curl", "jq"])?;
    require_agents(&stack.rpc, &[AGENT])?;
    sheet.ok("listAgents lists mock-sessions");
    // The card's `agents[].config` (ADR 0054 decision 8, docs/api/child-sessions-v1.md section 1).
    let card = stack
        .rpc
        .call("getAgentCapabilities", &[Arg::Text("agentId", AGENT)])?;
    let config = jq(
        &[
            "-cS",
            "--arg",
            "u",
            SESSIONS,
            ".custom[$u].agents[0].config // empty",
        ],
        &card.body,
    )?
    .1;
    sheet.expect(
        "the card's agents[].config reaches the capabilities document",
        &config,
        r#"{"contextWindow":{"min":28000},"maxOutputTokens":{"max":4096,"min":256},"maxTurns":{"max":50,"min":1},"models":["alias-a"],"tools":["read_output","github__*"]}"#,
    );
    empty_journal(sheet, &stack.mock)?;
    let before = stack.body_or("getMyUsage", &[], "{}")?;
    if jqr(".currency // empty", &before)?.is_empty() {
        eprintln!(
            "getMyUsage did not answer a month for {email}: is the orchestrator a build with the usage ledger, ADR 0065, and {email} a user of dev/mock-oidc/users.json (rebuild mock-oidc)?"
        );
        return Err(Stop(2).into());
    }
    let nonce = uuid()?;
    let session = the_parent(&stack, sheet, &nonce)?;
    the_child(&stack, sheet, &session)?;
    what_was_asked(&stack, sheet, &session, &nonce)?;
    the_month(&stack, sheet, &before)?;
    the_streams(&stack, sheet, &session)?;

    // A second user and a second parent, so the checks above stay as they were.
    sheet.say("== a person drives a session: a second parent, a second user");
    let person = env.or("PERSON_EMAIL", "child-sessions-person@example.com");
    let other = stack.rpc;
    stack.rpc = Rpc::new(env, &base, auth_header(env, &person)?)?;
    // Another person is always the first one, whatever AUTH_EMAIL says.
    let other = if email == FIRST {
        other
    } else {
        Rpc::new(env, &base, auth_header(env, FIRST)?)?
    };
    let driven = Driven::start(&stack, sheet, &other, &person, &nonce)?;
    driven.send_steer_stop(&stack, sheet, &nonce)?;
    driven.refusals(&stack, sheet)?;
    driven.close(&stack, sheet)?;
    driven.cards(&stack, sheet)
}

fn the_parent(stack: &Stack, sheet: &mut Sheet, nonce: &str) -> Result<Session> {
    sheet.say("== mock-sessions: a parent task that opens one session and ends before it does");
    let parent = uuid()?;
    let (code, _) = stack.message(&parent, &format!("plan the migration ({nonce})"), "{}")?;
    sheet.expect("runAgent mock-sessions answers 200", &code, "200");
    sheet.expect(
        "the parent thread ends done",
        &stack.state(&parent)?,
        "done",
    );
    // The stack's title and description models write after the job: the log is read once they have.
    let deadline = Instant::now() + stack.patience.titles;
    let titled = loop {
        let titled = jq_or(
            r#"[.events[] | select(.kind == "thread_titled" or .kind == "thread_described") | .kind] | unique | length"#,
            &stack.log(&parent)?,
            "0",
        )?;
        if titled == "2" || Instant::now() >= deadline {
            break titled;
        }
        std::thread::sleep(EVERY);
    };
    sheet.say(format!(
        "     the orchestrator's own title and description after the job: {titled} of 2"
    ));
    // The helper works on after the parent ended: its round reports and closes some seconds later.
    let log = stack.log_with(&parent, "child_session_closed", 1)?;
    let read = |program: &str| jqr(program, &log);
    sheet.expect(
        "the parent's log: opened while it works, its own completed, then the round's report and the close, once each",
        &read(r#"[.events[] | select(.kind == "child_session_opened" or .kind == "child_session_reported" or .kind == "child_session_closed"
     or (.kind == "agent_status" and .data.status == "completed")) | if .kind == "agent_status" then "completed" else .kind end] | join(",")"#)?,
        "child_session_opened,completed,child_session_reported,child_session_closed",
    );
    let child = read(
        r#"[.events[] | select(.kind == "child_session_opened") | .data.thread] | first // """#,
    )?;
    let session = read(
        r#"[.events[] | select(.kind == "child_session_opened") | .data.session] | first // """#,
    )?;
    let task = read(r#"[.events[] | select(.kind == "model_usage") | .data.task] | first // """#)?;
    sheet.expect(
        "the session is the agent's: the id of the round, the parent task's id and -s1",
        &session,
        &format!("{task}-s1"),
    );
    sheet.expect(
        "opened: the helper planner, its description, not kept open, round 1",
        &read(r#"[.events[] | select(.kind == "child_session_opened") | .data | "\(.agent) | \(.description) | \(.keepOpen) | \(.round)"] | first // """#)?,
        "planner | Plan the migration | false | 1",
    );
    sheet.expect(
        "reported: round 1 done, and closed, each naming the same session and the same child thread",
        &with(
            &log,
            &[("c", &child), ("s", &session)],
            r#"[.events[] | select(.kind == "child_session_reported" or .kind == "child_session_closed")
     | select(.data.thread == $c and .data.session == $s) | if .kind == "child_session_reported" then "reported:\(.data.round):\(.data.report)" else "closed" end] | join(",")"#,
        )?,
        "reported:1:done,closed",
    );
    sheet.check(
        !child.is_empty(),
        "the parent names a child thread",
        "the parent names no child thread",
    );
    Ok(Session {
        parent,
        child,
        session,
        task,
        parent_log: log,
    })
}

fn the_child(stack: &Stack, sheet: &mut Sheet, of: &Session) -> Result<()> {
    let (parent, child, session) = (&of.parent, &of.child, &of.session);
    sheet.say("== the child thread");
    sheet.expect("the child thread ends done", &stack.state(child)?, "done");
    let thread = stack.thread(child)?;
    sheet.expect(
        "childOf names the parent, the session, the helper and its state closed",
        &jqr(
            r#".childOf | "\(.threadId) | \(.session) | \(.agent) | \(.state)""#,
            &thread,
        )?,
        &format!("{parent} | {session} | planner | closed"),
    );
    sheet.expect(
        "it is nested under the parent and bound to the agent mock-sessions",
        &jqr(r#""\(.nestedUnder) | \(.target.agentId)""#, &thread)?,
        &format!("{parent} | mock-sessions"),
    );
    sheet.expect(
        "its title is the helper's description",
        &jqr(".title", &thread)?,
        "Plan the migration",
    );
    let list = stack.list()?;
    let of_parent = [("p", parent.as_str())];
    sheet.expect(
        "the person's list has exactly one child of the parent, nested under it",
        &with(
            &list,
            &of_parent,
            r#"[.[] | select(.childOf.threadId == $p and .nestedUnder == $p) | .id] | join(",")"#,
        )?,
        child,
    );
    sheet.expect(
        "the parent is a top-level thread of the list: not nested, no childOf",
        &with(
            &list,
            &of_parent,
            r#"[.[] | select(.id == $p) | "\(.nestedUnder) \(.childOf)"] | first // """#,
        )?,
        "null null",
    );
    let log = stack.log(child)?;
    let read = |program: &str| jqr(program, &log);
    sheet.expect(
        "the child's log is the round: the job nobody sent, the step, the call, the step done, the one state change (the one-shot session closes), the totals, completed, done",
        &read(r#"[.events[] | if .kind == "agent_status" or .kind == "thread_state" then "\(.kind):\(.data.status // .data.state)" else .kind end] | join(",")"#)?,
        "job_started,agent_step,model_usage,agent_step,child_session_state,model_usage_total,agent_status:completed,thread_state:done",
    );
    sheet.expect(
        "it starts with job 1, round 1, and holds nothing the person sent",
        &read(r#"[(.events[0].data | "\(.job) \(.round.number)"), ([.events[] | select(.kind == "user_message")] | length | tostring)] | join(" | ")"#)?,
        "1 1 | 0",
    );
    sheet.expect(
        "its seq are consecutive from 1",
        &read("[.events[].seq] == [range(1; (.events | length) + 1)]")?,
        "true",
    );
    sheet.expect(
        "the orchestrator's own title model never titled or described it",
        &read(r#"[.events[] | select(.kind == "thread_titled" or .kind == "thread_described")] | length"#)?,
        "0",
    );
    sheet.expect(
        "the helper's call and totals are logged and not counted (counted: false), the model its own: glm-5.3-mini",
        &read(r#"[.events[] | select(.kind == "model_usage" or .kind == "model_usage_total") | "\(.kind) \(.data.counted) \(.data.call // "-") \(.data.model // (.data.totals | map(.model) | join(",")))"] | join(" | ")"#)?,
        "model_usage false h1 glm-5.3-mini | model_usage_total false - glm-5.3-mini",
    );
    sheet.expect(
        "the parent's own calls and totals say nothing of it: they count (the helper's call h1 and the parent's p1, then the totals of both models)",
        &jqr(
            r#"[.events[] | select(.kind == "model_usage" or .kind == "model_usage_total") | "\(.kind) \(.data | has("counted")) \(.data.call // "-") \(.data.model // (.data.totals | map(.model) | join(",")))"] | join(" | ")"#,
            &of.parent_log,
        )?,
        "model_usage false h1 glm-5.3-mini | model_usage false p1 glm-5.3 | model_usage_total false - glm-5.3,glm-5.3-mini",
    );
    Ok(())
}

fn what_was_asked(stack: &Stack, sheet: &mut Sheet, of: &Session, nonce: &str) -> Result<()> {
    sheet.say("== what mock-sessions was asked: the parent's message, activated; the round by task, and nothing sent for the child");
    let task = &of.task;
    sheet.expect(
        "one message was sent to the agent in all, the parent's, activated by the header and by the message",
        &with(
            &stack.journal()?,
            &[("n", nonce), ("u", SESSIONS)],
            r#"[.requests[] | .request as $r | ($r.body | fromjson? // {}) as $b
   | select($b.method == "SendStreamingMessage")
   | ([$r.headers | to_entries[] | select(.key | ascii_downcase == "a2a-extensions") | .value
       | if type == "array" then join(",") else tostring end] | join(",") | contains($u)) as $h
   | "\($h)|\(($b.params.message.extensions // []) | index($u) != null)|\([$b.params.message.parts[]?.text // ""] | join(" ") | contains($n))"] | join(",")"#,
        )?,
        "true|true|true",
    );
    let gets = stack.calls("GetTask")?;
    let subscribes = stack.calls("SubscribeToTask")?;
    let read = format!("true|{task}");
    let reads = gets.iter().filter(|call| **call == read).count();
    sheet.check(
        reads >= 1,
        &format!("the parent task was read for its sessions (GetTask {task}, activated: {reads})"),
        &format!("the parent task was not read (GetTask {task}, activated)"),
    );
    let refused = [&gets, &subscribes]
        .into_iter()
        .flatten()
        .filter(|call| call.starts_with("false|"))
        .count();
    sheet.expect(
        "every GetTask and SubscribeToTask the agent got activated the extension (none was refused)",
        &refused.to_string(),
        "0",
    );
    sheet.expect(
        &format!("the round was subscribed to by its task, {task}-s1, and nothing else was"),
        &once_each(subscribes),
        &format!("true|{task}-s1"),
    );
    let journal = stack.journal()?;
    sheet.expect(
        "the agent got these methods and no others: SendStreamingMessage (the parent's), GetTask and SubscribeToTask: nothing was sent for the child",
        &jqr(
            r#"[.requests[] | (.request.body | fromjson? // {}) | .method // empty] | unique | join(",")"#,
            &journal,
        )?,
        "GetTask,SendStreamingMessage,SubscribeToTask",
    );
    sheet.expect(
        "and the one SendStreamingMessage is the only message",
        &jqr(
            r#"[.requests[] | (.request.body | fromjson? // {}) | select(.method == "SendStreamingMessage")] | length"#,
            &journal,
        )?,
        "1",
    );
    Ok(())
}

fn the_month(stack: &Stack, sheet: &mut Sheet, before: &str) -> Result<()> {
    sheet.say("== getMyUsage counts the parent's totals, which hold the helper's tokens, once");
    let after = stack.body_or("getMyUsage", &[], "{}")?;
    let both = format!("{after}\n{before}");
    let read = |program: &str| Ok::<_, anyhow::Error>(jq(&["-rs", program], &both)?.1);
    sheet.expect(
        "one more task",
        &read("(.[0].tasks // 0) - (.[1].tasks // 0)")?,
        "1",
    );
    // The constants are the mock's, by hand. The helper's own totals say glm-5.3-mini 450 again with
    // `counted: false`: counting them too would make it 900.
    sheet.expect(
        "glm-5.3: 1000 in, 100 out, 1100 more; glm-5.3-mini: 400 in, 50 out, 450 more; no other model",
        &read(r#". as [$a, $b]
     | def at($d; $m): [($d.models // [])[] | select(.model == $m)] | first // {inputTokens: 0, outputTokens: 0, totalTokens: 0};
     def delta($m): at($a; $m) as $x | at($b; $m) as $y | "\($x.inputTokens - $y.inputTokens)/\($x.outputTokens - $y.outputTokens)/\($x.totalTokens - $y.totalTokens)";
     "\(delta("glm-5.3")) \(delta("glm-5.3-mini")) \([($a.models // [])[] | .model] | map(select(. != "glm-5.3" and . != "glm-5.3-mini")) | length)""#)?,
        "1000/100/1100 400/50/450 0",
    );
    Ok(())
}

fn the_streams(stack: &Stack, sheet: &mut Sheet, of: &Session) -> Result<()> {
    let (child, session) = (&of.child, &of.session);
    sheet.say("== AG-UI: the session is a subagent and a card in the parent's run, a job with a round in the child's");
    let frames = stack.rpc.log_of(&of.parent)?;
    let read = |program: &str| jqr(program, &frames);
    sheet.expect(
        "two SUBAGENT_STARTED named planner (sub-session-<seq>, then sub-session-<seq>-<seq>), each carrying the child thread and the session",
        &read(r#"[.[] | select(.type == "SUBAGENT_STARTED" and .name == "planner") | "\(.subagentRunId | test("^sub-session-[0-9]+(-[0-9]+)?$")) \(.metadata["vymalo.childThread"]) \(.metadata["vymalo.session"])"] | join(",")"#)?,
        &format!("true {child} {session},true {child} {session}"),
    );
    sheet.expect(
        "the first subagent is suspended when the parent's run ends with the helper working, the second finishes with the report done on round 1",
        &read(r#". as $all | [.[] | select(.type == "SUBAGENT_STARTED" and .name == "planner") | .subagentRunId] as $ids
     | [$all[] | select(.type == "SUBAGENT_FINISHED" and (.subagentRunId == $ids[0] or .subagentRunId == $ids[1]))
        | "\(.subagentRunId == $ids[0]) \(.outcome.type // "-") \(.result.report // "-") \(.result.round // "-")"] | join(",")"#)?,
        "true suspended - -,false - done 1",
    );
    sheet.expect(
        "three vymalo.session cards on one message id: working, idle with the report done, closed",
        &read(r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.session")] | "\(map(.messageId) | unique | length) \(map(.content.state) | join(",")) \(map(.content.report // "-") | join(","))""#)?,
        "1 working,idle,closed -,done,done",
    );
    sheet.expect(
        "the last card says the thread, the helper, the description, not kept open, round 1 and the report",
        &read(r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.session")] | last | .content | "\(.threadId) | \(.session) | \(.agent) | \(.description) | \(.keepOpen) | \(.round) | \(.report)""#)?,
        &format!("{child} | {session} | planner | Plan the migration | false | 1 | done"),
    );
    sheet.expect(
        "the run's RUN_FINISHED.usage is the parent's totals: glm-5.3 1000 in, 100 out, 1100 and glm-5.3-mini 400 in, 50 out, 450",
        &read(r#"[.[] | select(.type == "RUN_FINISHED" and has("usage")) | .usage | map("\(.model):\(.inputTokens):\(.outputTokens):\(.totalTokens)") | sort | join(" ")] | join(",")"#)?,
        "glm-5.3-mini:400:50:450 glm-5.3:1000:100:1100",
    );
    let frames = stack.rpc.log_of(child)?;
    sheet.expect(
        "the child's stream: the vymalo.job card says job 1 and round 1",
        &jqr(
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.job") | "\(.content.job) \(.content.round.number)"] | join(",")"#,
            &frames,
        )?,
        "1 1",
    );
    sheet.expect(
        "the child's stream: its usage frames, the call and the totals, say counted false",
        &jqr(
            r#"[.[] | select(.type == "CUSTOM" and (.name | startswith("vymalo.usage"))) | "\(.name):\(.value.counted)"] | join(",")"#,
            &frames,
        )?,
        "vymalo.usage:false,vymalo.usage_total:false",
    );
    Ok(())
}

/// The session a person started.
struct Driven {
    parent: String,
    child: String,
    session: String,
    /// The start that opened it, as JSON, and its id.
    start: String,
    request: String,
}

impl Driven {
    fn start(
        stack: &Stack,
        sheet: &mut Sheet,
        other: &Rpc,
        person: &str,
        nonce: &str,
    ) -> Result<Self> {
        reset_journal(&stack.mock)?;
        stack.reset_scenarios()?;
        let parent = uuid()?;
        let (code, _) = stack.message(
            &parent,
            &format!("plan the second migration ({nonce})"),
            "{}",
        )?;
        sheet.expect(
            "the second parent: runAgent mock-sessions answers 200",
            &code,
            "200",
        );
        sheet.expect(
            "the second parent thread ends done",
            &stack.state(&parent)?,
            "done",
        );
        let log = stack.log_with(&parent, "child_session_closed", 1)?;
        let agents = jqr(
            r#"[.events[] | select(.kind == "child_session_opened") | .data.thread] | first // """#,
            &log,
        )?;
        sheet.check(
            !agents.is_empty(),
            "the agent's own session of the second parent has a child thread",
            "the second parent has no child thread of the agent's own",
        );
        reset_journal(&stack.mock)?;

        let words = uuid()?;
        let request = uuid()?;
        let start = format!(
            r#"{{"id":"{request}","agent":"planner","description":"Find the writers","text":"List every place the writers are named ({words})","keepOpen":true}}"#
        );
        free_refusals(stack, sheet, other, &parent, &agents, &start)?;

        sheet.say(
            "== a person starts a session from the parent: 202 and the outcome in the parent's log",
        );
        let reply = stack.post("startChildSession", &parent, Some(&start))?;
        sheet.expect(
            "startChildSession answers 200 (202 on the route)",
            &reply.status,
            "200",
        );
        sheet.expect(
            "  the body names the request",
            &jqr(".request // empty", &reply.body)?,
            &request,
        );
        let reply = stack.post("startChildSession", &parent, Some(&start))?;
        sheet.expect(
            "the same request again is the same answer (200, the same request) and writes nothing",
            &format!(
                "{} {}",
                reply.status,
                jqr(".request // empty", &reply.body)?
            ),
            &format!("200 {request}"),
        );
        let log = stack.log_with(&parent, "child_session_start_ended", 1)?;
        let read = |program: &str| jqr(program, &log);
        sheet.expect(
            "the parent's log: the ask, the outcome opened, once each, and the session opened by the person",
            &format!(
                "{} {}",
                with(&log, &[("r", &request)], r#"[.events[] | select((.kind == "child_session_start_asked" or .kind == "child_session_start_ended") and .data.request == $r) | .kind] | sort | join(",")"#)?,
                read(r#"[.events[] | select(.kind == "child_session_opened") | .data.by // "-"] | last"#)?
            ),
            "child_session_start_asked,child_session_start_ended person",
        );
        sheet.expect(
            "the ask says the helper, the description and keepOpen, and the person's text is nowhere in the parent's log",
            &format!(
                "{} | {}",
                read(r#"[.events[] | select(.kind == "child_session_start_asked") | .data | "\(.agent) | \(.description) | \(.keepOpen)"] | first // """#)?,
                with(&log, &[("n", &words)], "tostring | contains($n)")?
            ),
            "planner | Find the writers | true | false",
        );
        let opened = |member: &str| {
            read(&format!(
                r#"[.events[] | select(.kind == "child_session_start_ended") | .data | select(.outcome == "opened") | .{member}] | first // """#
            ))
        };
        let driven = Self {
            child: opened("thread")?,
            session: opened("session")?,
            parent,
            start,
            request,
        };
        sheet.check(
            !driven.child.is_empty(),
            "the outcome names a child thread",
            &format!(
                "the outcome names no child thread: {}",
                jq(
                    &[
                        "-c",
                        r#"[.events[] | select(.kind == "child_session_start_ended")]"#
                    ],
                    &log
                )?
                .1
            ),
        );
        driven.first_round(stack, sheet, person, &words)?;
        Ok(driven)
    }

    /// Round 1: what the agent was sent, the thread and its log.
    fn first_round(
        &self,
        stack: &Stack,
        sheet: &mut Sheet,
        person: &str,
        words: &str,
    ) -> Result<()> {
        let (parent, child, session) = (&self.parent, &self.child, &self.session);
        sheet.check(
            session.contains(".keep-true."),
            &format!("the session is the mock's: {session}"),
            &format!("the session is not the mock's (<context>.keep-true.<message>): '{session}'"),
        );
        sheet.expect(
            "the agent was sent exactly one start, activated, and nothing else",
            &stack.messages()?.join(","),
            "start|-|true",
        );
        sheet.expect(
            "the child thread ends done (round 1)",
            &stack.state(child)?,
            "done",
        );
        let thread = stack.thread(child)?;
        sheet.expect(
            "childOf: the parent, the session, the helper, kept open, idle, not closing",
            &jqr(r#".childOf | "\(.threadId) | \(.session) | \(.agent) | \(.keepOpen) | \(.state) | \(.closing // false)""#, &thread)?,
            &format!("{parent} | {session} | planner | true | idle | false"),
        );
        sheet.expect(
            "the child is nested under the parent",
            &jqr(".nestedUnder", &thread)?,
            parent,
        );
        sheet.expect(
            "the child's log begins with the person's prompt, by the person, and holds it once",
            &with(
                &stack.log(child)?,
                &[("n", words)],
                r#"[.events[] | select(.kind == "user_message")] | "\(length) \(.[0].actor.name) \(.[0].data.text | contains($n))""#,
            )?,
            &format!("1 {person} true"),
        );
        sheet.expect(
            "the helper's round was followed: the round's task is the session and nobody sent it twice",
            &once_each(stack.calls("SubscribeToTask")?),
            &format!("true|{session}"),
        );
        Ok(())
    }

    fn send_steer_stop(&self, stack: &Stack, sheet: &mut Sheet, nonce: &str) -> Result<()> {
        let child = &self.child;
        let round = format!("{}.r2", self.session);
        sheet.say("== a person sends: the next round, then a steer into it, then stops it");
        let input = message_input(
            child,
            &format!("[mock:hold] now the editors ({nonce})"),
            "{}",
        )?;
        let sent = stack.rpc.start_frames(
            "runAgent",
            &[Arg::Text("agentId", AGENT), Arg::Json("body", &input)],
            stack.timeout,
        )?;
        sheet.expect(
            "the message to an idle session is a message with no task, activated (the agent starts round 2)",
            &stack.messages_like("msg|-|true")?,
            "1",
        );
        stack.log_with(child, "job_started", 2)?;
        let reply = stack
            .rpc
            .call("getThread", &[Arg::Text("threadId", child)])?;
        sheet.expect("the child works", &jqr(".state", &reply.body)?, "working");
        let (code, _) = stack.message(
            child,
            &format!("also the translators ({nonce})"),
            r#"{"vymalo.send":"steer"}"#,
        )?;
        sheet.expect(
            "a steer while the round works: the run answers 200",
            &code,
            "200",
        );
        sheet.expect(
            &format!("the steer reached the agent as a message naming the round's task ({round}), activated"),
            &stack.messages_like(&format!("msg|{round}|true"))?,
            "1",
        );
        sheet.expect(
            "stop the round: cancelThread answers 200 (202 on the route)",
            &stack.post("cancelThread", child, None)?.status,
            "200",
        );
        // How the stream ended is not judged: the thread's state says it.
        sent.wait()?;
        let stopped = stack.state(child)?;
        sheet.expect("the child is stopped: cancelled", &stopped, "cancelled");
        let of_round = [("t", round.as_str())];
        if stopped != "cancelled" {
            sheet.say(format!("  the methods the mock got for {round}, in order:"));
            let methods = with(
                &stack.journal()?,
                &of_round,
                r#"[.requests[] | (.request.body | fromjson? // {}) | select((.params.id // .params.message.taskId // "") == $t) | .method] | reverse | join(" ")"#,
            )?;
            sheet.say(format!("    {methods}"));
        }
        sheet.expect(
            "a kept-open session goes idle when its round is stopped",
            &stack.session_state(child, "idle")?,
            "idle",
        );
        sheet.expect(
            "the agent was asked to cancel the round",
            &with(
                &stack.journal()?,
                &of_round,
                r#"[.requests[] | (.request.body | fromjson? // {}) | select(.method == "CancelTask" and .params.id == $t)] | length"#,
            )?,
            "1",
        );
        stack.reset_scenarios()
    }

    fn refusals(&self, stack: &Stack, sheet: &mut Sheet) -> Result<()> {
        let (parent, child) = (&self.parent, &self.child);
        sheet.say("== the refusals of a send");
        sheet.expect(
            "a mention in a child: refused child_mentions",
            &stack.refused(
                child,
                "@coder what do you think",
                r#"{"vymalo.mentions":[{"agentId":"mock-coder","label":"@coder","start":0,"end":6}]}"#,
            )?,
            "refused child_mentions",
        );

        sheet.say("== a session that closes when done: Stop & send is refused (422), and the agent's own refusals reach the person in its words");
        let one_shot = edited(
            &self.start,
            &uuid()?,
            r#".id = $id | .keepOpen = false | .description = "Plan the work""#,
        )?;
        sheet.expect(
            "start a one-shot session: 200",
            &stack
                .post("startChildSession", parent, Some(&one_shot))?
                .status,
            "200",
        );
        let log = stack.log_with(parent, "child_session_start_ended", 2)?;
        let one_shot = jqr(
            r#"[.events[] | select(.kind == "child_session_start_ended") | .data | select(.outcome == "opened") | .thread] | last // """#,
            &log,
        )?;
        sheet.expect(
            "Stop & send on a session that is not kept open: refused session_closes_on_stop",
            &stack.refused(
                &one_shot,
                "stop and go on",
                r#"{"vymalo.send":"interrupt"}"#,
            )?,
            "refused session_closes_on_stop",
        );
        let too_many = edited(
            &self.start,
            &uuid()?,
            r#".id = $id | .text = "[mock:refuse-working] too many""#,
        )?;
        sheet.expect(
            "a start the agent refuses (its working-rounds limit) is still 200",
            &stack
                .post("startChildSession", parent, Some(&too_many))?
                .status,
            "200",
        );
        let log = stack.log_with(parent, "child_session_start_ended", 3)?;
        let reason = jqr(
            r#"[.events[] | select(.kind == "child_session_start_ended") | .data | select(.outcome == "failed") | .reason] | last // """#,
            &log,
        )?;
        sheet.expect(
            "its outcome is failed, with adam's words",
            &start_of(&reason, 30),
            "4 rounds are already working i",
        );
        sheet.expect(
            "and no child thread was made for it: two session threads of a person (and the agent's own)",
            &with(
                &stack.list()?,
                &[("p", parent)],
                "[.[] | select(.childOf.threadId == $p)] | length",
            )?,
            "3",
        );
        stack.state(child)?;
        stack.message(child, "[mock:refuse-rounds] one more", "{}")?;
        sheet.expect(
            "a message the agent refuses (its round limit) fails the child's job with its words",
            &stack.state(child)?,
            "failed",
        );
        sheet.expect(
            "  and the error is in the child's log in adam's words",
            &jqr(
                r#"[.events[] | select(.kind == "error") | .data.message] | last // "" | .[0:30]"#,
                &stack.log(child)?,
            )?,
            "session S has had 20 rounds, t",
        );
        Ok(())
    }

    fn close(&self, stack: &Stack, sheet: &mut Sheet) -> Result<()> {
        let child = &self.child;
        sheet.say("== a person closes the session");
        let reply = stack.post("closeChildSession", child, Some(r#"{"cancel":false}"#))?;
        let state = jqr(".state // empty", &reply.body)?;
        let state = match state.as_str() {
            "closing" | "closed" => "closed-or-closing",
            other => other,
        };
        sheet.expect(
            "closeChildSession answers 200 (202 on the route) and says the state",
            &format!("{} {state}", reply.status),
            "200 closed-or-closing",
        );
        sheet.expect(
            "the session ends closed",
            &stack.session_state(child, "closed")?,
            "closed",
        );
        let messages = stack.messages()?;
        sheet.expect(
            "the close reached the agent once, in a message to the child context, activated",
            &messages
                .iter()
                .filter(|m| *m == "close|-|true")
                .count()
                .to_string(),
            "1",
        );
        let status = stack.post("closeChildSession", child, Some("{}"))?.status;
        sheet.expect(
            "closing it again is 202 and writes nothing: the agent got no second close",
            &format!("{status} {}", stack.closes()?),
            "200 1",
        );
        sheet.expect(
            "a message to the closed session: refused session_closed",
            &stack.refused(child, "anything", "{}")?,
            "refused session_closed",
        );
        sheet.expect(
            "the child's log has the close asked by the person and the state closed, once each",
            &jqr(
                r#"[.events[] | select(.kind == "child_session_close_asked" or (.kind == "child_session_state" and .data.state == "closed")) | .kind] | join(",")"#,
                &stack.log(child)?,
            )?,
            "child_session_close_asked,child_session_state",
        );
        Ok(())
    }

    fn cards(&self, stack: &Stack, sheet: &mut Sheet) -> Result<()> {
        let (child, session) = (&self.child, &self.session);
        sheet.say(
            "== AG-UI: the start is a card in the parent's stream, the close the child's own card",
        );
        let frames = stack.rpc.log_of(&self.parent)?;
        sheet.expect(
            "vymalo.sessionStart: one card per request, starting then opened (and failed for the refused one)",
            &jqr(
                r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.sessionStart")] | group_by(.messageId) | map(map(.content.state) | join(">")) | sort | join(" ")"#,
                &frames,
            )?,
            "starting>failed starting>opened starting>opened",
        );
        sheet.expect(
            "the opened card names the child thread and the session, and no prompt",
            &with(
                &frames,
                &[("r", &self.request)],
                r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.sessionStart" and .messageId == "session-start-\($r)")] | last | .content | "\(.threadId) | \(.session) | \(.agent) | \(.description) | \(has("text") or has("prompt"))""#,
            )?,
            &format!("{child} | {session} | planner | Find the writers | false"),
        );
        sheet.expect(
            "the failed card says adam's words",
            &jqr(
                r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.sessionStart" and .content.state == "failed")] | last | .content.reason | .[0:30]"#,
                &frames,
            )?,
            "4 rounds are already working i",
        );
        sheet.expect(
            "the person's session is a vymalo.session card that says by person",
            &with(
                &frames,
                &[("s", session)],
                r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.session" and .content.session == $s)] | last | .content.by"#,
            )?,
            "person",
        );
        sheet.expect(
            "the child's own card (session-self) ends closed, close asked, not closing",
            &jqr(
                r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .messageId == "session-self")] | last | .content | "\(.state) \(.closeAsked) \(.closing) \(.keepOpen) \(.agent)""#,
                &stack.rpc.log_of(child)?,
            )?,
            "closed true false true planner",
        );
        Ok(())
    }
}

/// The refusals that cost the agent nothing: the API decides before anything is written.
fn free_refusals(
    stack: &Stack,
    sheet: &mut Sheet,
    other: &Rpc,
    parent: &str,
    agents_child: &str,
    start: &str,
) -> Result<()> {
    sheet.say(
        "== the refusals that cost the agent nothing (the API decides before anything is written)",
    );
    // `description` is a required member of the typed body, so a start without one is refused by the
    // schema layer (its status is that layer's to say) before the handler can say `bad_description`.
    let reply = stack.post(
        "startChildSession",
        parent,
        Some(&edited(start, "", "del(.description)")?),
    )?;
    sheet.expect(
        "a start with no description is refused (invalid)",
        invalid(&reply.status),
        "invalid",
    );
    sheet.expect(
        "a start with a blank description: 422 bad_description",
        &stack.post_refused(
            "startChildSession",
            parent,
            &edited(start, "", r#".description = "   ""#)?,
        )?,
        "422 bad_description",
    );
    sheet.expect(
        "a start of a helper the card does not list: 422 unknown_helper",
        &stack.post_refused(
            "startChildSession",
            parent,
            &edited(start, "", r#".agent = "nobody""#)?,
        )?,
        "422 unknown_helper",
    );
    sheet.expect(
        "a start from a child thread: 422 child_thread",
        &stack.post_refused("startChildSession", agents_child, start)?,
        "422 child_thread",
    );
    sheet.expect(
        "a close of a thread that is no child: 422 not_child_thread",
        &stack.post_refused("closeChildSession", parent, "{}")?,
        "422 not_child_thread",
    );
    // A member the typed body does not name is dropped before the handler sees it, so a start with an
    // unknown field is a start: it is not checked here, because it would send the agent a message.
    sheet.expect(
        "another person's start is a 404 (nothing is said of the thread)",
        &other.status(
            "startChildSession",
            &[Arg::Text("threadId", parent), Arg::Json("body", start)],
        )?,
        "404",
    );
    sheet.expect(
        "none of these sent the agent anything",
        &stack.messages()?.len().to_string(),
        "0",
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
            ("MOCK_SESSIONS_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "0"),
            ("RPC_TIMEOUT", "1"),
        ]);
        let patience = Patience {
            titles: Duration::ZERO,
            messages: Duration::ZERO,
        };
        run_with(&env, sheet, patience)
    }

    fn stack(month: &'static str) -> Result<String> {
        answering(move |_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"mock-sessions"}]"#
            } else if path.ends_with("getMyUsage") {
                month
            } else {
                r#"{"state":"failed"}"#
            };
            (200, body.to_string())
        })
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&stack(r#"{"currency":"EUR"}"#)?, &mut sheet)?, 1);
        for line in [
            "FAIL the parent thread ends done: expected 'done', got 'failed'",
            "FAIL the parent names no child thread",
            "FAIL one more task: expected '1', got '0'",
            "FAIL the outcome names no child thread: []",
            "child sessions e2e FAILED",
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
    fn a_person_with_no_month_ends_with_2() -> Result<()> {
        assert_eq!(scenario(&stack("{}")?, &mut Sheet::new())?, 2);
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_ends_with_2() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(started.elapsed() < Duration::from_secs(10));
        Ok(())
    }

    #[test]
    fn the_first_words_of_a_reason_are_cut() {
        assert_eq!(start_of("4 rounds are\nmore", 5), "4 rou");
        assert_eq!(start_of("", 5), "");
    }
}
