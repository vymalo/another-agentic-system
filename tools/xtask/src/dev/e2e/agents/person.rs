//! A person drives a session of the REAL agent (child-sessions/v1, ADR 0072): the chat, `adam-agent`
//! over its folder, whose helper `planner` works on the scripted model (`[mock:person-*]`,
//! dev/wiremock/model/mappings/person-session.json). `child-sessions` asks the same of a mock agent,
//! whose answers this repository wrote; here every answer is adam's.
//!
//! * START, kept open: one child thread, its log begins with the person's words and holds the
//!   round's answer, the session is idle; the same request again starts nothing;
//! * STEER: a message into a working round is read by that round, which no message of the person
//!   turns into another one;
//! * STOP: the round ends `cancelled` long before the model answers, the session goes idle and
//!   takes the next message;
//! * the parent's next turn tells its model what the session's latest round produced, as the
//!   person's, and never what the person wrote;
//! * STOP of a session that closes when done: it is closed;
//! * the start past the agent's limit of working rounds ends `failed` with adam's own words, and a
//!   close with `cancel` stops a working round and closes its session.

use std::time::Instant;

use anyhow::Result;

use super::super::rpc::Pending;
use super::{
    Arg, NO_LOG, SECOND, Sheet, Stack, asked, ended_well, jq, jqr, message_input, or_none, uuid,
    wait_state, with,
};

/// The rounds adam lets work at once in one conversation (`SessionLimits`, its default).
const MAX_WORKING: usize = 4;
/// Less than the 45 s the model takes to answer `[mock:person-stop]`: a stop does not wait for it.
const STOPPED_WITHIN: u64 = 30;

/// A session the person started: its request, its child thread and its id.
struct Started {
    request: String,
    child: String,
    id: String,
}

pub(super) fn drives_a_session(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    sheet.say("== a person starts, steers and stops a session of the chat's planner");
    let Some(talk) = stack.say(sheet, "chat", "hi, I will ask the planner myself")? else {
        return Ok(false);
    };
    ended_well(sheet, "chat, person", &talk, "", "")?;
    let parent = talk.thread;
    let Some(session) = a_start(stack, sheet, &parent)? else {
        return Ok(false);
    };
    a_steer(stack, sheet, &session.child)?;
    a_stop(stack, sheet, &session.child)?;
    what_the_parent_learns(stack, sheet, &parent)?;
    a_stop_that_closes(stack, sheet, &parent)?;
    the_limit(stack, sheet, &parent)?;
    Ok(true)
}

impl Stack {
    /// The person asks for a session of the planner: the status of the answer and the request's id.
    fn ask_start(&self, parent: &str, text: &str, keep_open: bool) -> Result<(String, String)> {
        let request = uuid()?;
        let body = format!(
            r#"{{"id":"{request}","agent":"planner","description":"Find the writers","text":"{text}","keepOpen":{keep_open}}}"#
        );
        let reply = self.rpc.call(
            "startChildSession",
            &[Arg::Text("threadId", parent), Arg::Json("body", &body)],
        )?;
        Ok((reply.status, request))
    }

    /// The outcome of the start `request`, once the parent's log says it: `{}` at `TIMEOUT`.
    fn start_ended(&self, parent: &str, request: &str) -> Result<String> {
        let deadline = Instant::now() + SECOND * u32::try_from(self.timeout)?;
        loop {
            let ended = jq(
                &[
                    "-c",
                    "--arg",
                    "r",
                    request,
                    r#"[.events[] | select(.kind == "child_session_start_ended" and .data.request == $r) | .data] | first // {}"#,
                ],
                &self.rpc.export_or(parent, NO_LOG)?,
            )?
            .1;
            if ended != "{}" || Instant::now() >= deadline {
                return Ok(ended);
            }
            std::thread::sleep(SECOND);
        }
    }

    /// Starts a session and waits for its outcome; `None` (said) when it did not open.
    fn start(
        &self,
        sheet: &mut Sheet,
        parent: &str,
        text: &str,
        keep_open: bool,
    ) -> Result<Option<Started>> {
        let (_, request) = self.ask_start(parent, text, keep_open)?;
        let ended = self.start_ended(parent, &request)?;
        let opened = jqr(".outcome // empty", &ended)? == "opened";
        sheet.check(
            opened,
            &format!("chat, person: the agent opened the session ({text})"),
            &format!("chat, person: the agent opened no session ({text}): {ended}"),
        );
        if !opened {
            return Ok(None);
        }
        Ok(Some(Started {
            request,
            child: jqr(".thread // empty", &ended)?,
            id: jqr(".session // empty", &ended)?,
        }))
    }

    /// The person's message to the child, left running once its round works.
    fn working_round(&self, child: &str, text: &str, job: u64) -> Result<Pending> {
        let sent = self.rpc.start_frames(
            "runAgent",
            &[
                Arg::Text("agentId", "chat"),
                Arg::Json("body", &message_input(child, text, "{}")?),
            ],
            self.timeout,
        )?;
        self.wait_for_events(child, "job_started", job)?;
        // The log says that the round was sent, not that the agent is in its model call.
        std::thread::sleep(3 * SECOND);
        Ok(sent)
    }

    fn cancel(&self, child: &str) -> Result<String> {
        self.rpc
            .status("cancelThread", &[Arg::Text("threadId", child)])
    }

    /// What the agent said in the thread, and how many jobs its log holds: `<jobs> <words>`.
    fn told(&self, child: &str) -> Result<String> {
        jqr(
            r#""\([.events[] | select(.kind == "job_started")] | length) \([.events[] | select(.kind == "agent_message") | .data.text // ""] | join(" / "))""#,
            &self.rpc.export_or(child, NO_LOG)?,
        )
    }
}

fn a_start(stack: &Stack, sheet: &mut Sheet, parent: &str) -> Result<Option<Started>> {
    let text = "List who writes the header. [mock:person-first]";
    let Some(session) = stack.start(sheet, parent, text, true)? else {
        return Ok(None);
    };
    let child = session.child.as_str();
    sheet.expect(
        "chat, person: round 1 ends done",
        &wait_state(&stack.rpc, child, SECOND, stack.timeout)?,
        "done",
    );
    sheet.expect(
        "chat, person: a kept-open session is idle after its round",
        &stack.wait_child_state(child, "idle")?,
        "idle",
    );
    let log = stack.rpc.export_or(child, NO_LOG)?;
    sheet.expect(
        "chat, person: the child's log holds the person's words once, before the round's answer",
        &with(
            &log,
            &[("t", text)],
            r#"[.events[] | select(.kind == "user_message" or .kind == "agent_message") | if .kind == "user_message" then "person:\(.data.text == $t)" else "agent:\(.data.text | startswith("First round:"))" end] | join(",")"#,
        )?,
        "person:true,agent:true",
    );
    let log = stack.wait_for_events(parent, "child_session_reported", 1)?;
    sheet.expect(
        "chat, person: the parent's log says the person opened the session, once, and round 1 reported done",
        &with(
            &log,
            &[("s", &session.id)],
            r#"[.events[] | select(.data.session == $s) | if .kind == "child_session_opened" then "opened:\(.data.by)" elif .kind == "child_session_reported" then "\(.data.round):\(.data.report)" else empty end] | join(",")"#,
        )?,
        "opened:person,1:done",
    );
    let again = format!(
        r#"{{"id":"{}","agent":"planner","description":"Find the writers","text":"{text}","keepOpen":true}}"#,
        session.request
    );
    sheet.expect(
        "chat, person: the same request again answers 200",
        &stack.rpc.status(
            "startChildSession",
            &[Arg::Text("threadId", parent), Arg::Json("body", &again)],
        )?,
        "200",
    );
    sheet.expect(
        "chat, person: and there is still one child thread",
        &stack.rail_children(parent)?,
        "1",
    );
    sheet.expect(
        "chat, person: the parent's stream draws the start as one card, starting then opened, and the session as the person's",
        &with(
            &stack.rpc.log_of(parent)?,
            &[("s", &session.id)],
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT")] | "\([.[] | select(.activityType == "vymalo.sessionStart") | .content.state] | join(">")) \([.[] | select(.activityType == "vymalo.session" and .content.session == $s)] | last | .content | "\(.by) \(.state)")""#,
        )?,
        "starting>opened person idle",
    );
    Ok(Some(session))
}

fn a_steer(stack: &Stack, sheet: &mut Sheet, child: &str) -> Result<()> {
    let sent = stack.working_round(child, "Now the editors. [mock:person-hold]", 2)?;
    let note = message_input(
        child,
        "Also the translators. [mock:person-note]",
        r#"{"vymalo.send":"steer"}"#,
    )?;
    let reply = stack.rpc.frames(
        "runAgent",
        &[Arg::Text("agentId", "chat"), Arg::Json("body", &note)],
        None,
    )?;
    sheet.expect(
        "chat, person: a message into the working round is accepted",
        if reply.ok() { "200" } else { "refused" },
        "200",
    );
    sent.wait()?;
    sheet.expect(
        "chat, person: the steered round ends done",
        &wait_state(&stack.rpc, child, SECOND, stack.timeout)?,
        "done",
    );
    let told = stack.told(child)?;
    sheet.check(
        told.starts_with("2 ") && told.contains("The note was read:"),
        "chat, person: the round read the message, and it is still round 2",
        &format!("chat, person: the round did not read the message in round 2: {told}"),
    );
    Ok(())
}

fn a_stop(stack: &Stack, sheet: &mut Sheet, child: &str) -> Result<()> {
    let sent = stack.working_round(child, "Read every file. [mock:person-stop]", 3)?;
    sheet.expect(
        "chat, person: stop of the working round answers 200",
        &stack.cancel(child)?,
        "200",
    );
    sheet.expect(
        "chat, person: the round is cancelled before the model answered",
        &wait_state(&stack.rpc, child, SECOND, STOPPED_WITHIN)?,
        "cancelled",
    );
    sent.wait()?;
    sheet.expect(
        "chat, person: a kept-open session is idle after a stop",
        &stack.wait_child_state(child, "idle")?,
        "idle",
    );
    let next = stack.post("chat", child, "Go on. [mock:person-after]")?;
    sheet.expect(
        "chat, person: it takes the next message",
        if next.ok() { "200" } else { "refused" },
        "200",
    );
    sheet.expect(
        "chat, person: the round after the stop ends done",
        &wait_state(&stack.rpc, child, SECOND, stack.timeout)?,
        "done",
    );
    let told = stack.told(child)?;
    sheet.check(
        told.starts_with("4 ")
            && told.contains("Round after the stop:")
            && !told.contains("was not stopped"),
        "chat, person: round 4 answered, and round 3 never did",
        &format!("chat, person: want round 4's answer and none of round 3: {told}"),
    );
    Ok(())
}

/// docs/api/child-sessions-v1/start.md: the report is of the latest round, and never holds the
/// person's words.
fn what_the_parent_learns(stack: &Stack, sheet: &mut Sheet, parent: &str) -> Result<()> {
    let text = "What did the planner find?";
    stack.post("chat", parent, text)?;
    sheet.expect(
        "chat, person: the parent's next turn ends done",
        &wait_state(&stack.rpc, parent, SECOND, stack.timeout)?,
        "done",
    );
    let request = with(
        &asked(&stack.model, "mock-persona")?,
        &[("t", text)],
        r#"[.[] | select([.messages[] | select(.role == "user") | .content | tostring | contains($t)] | any) | .messages | tostring] | last // """#,
    )?;
    sheet.check(
        request.contains("round 4, started by the person")
            && request.contains("Round after the stop:"),
        "chat, person: the parent's model is told what the latest round produced, as the person's",
        &format!(
            "chat, person: the parent's model is not told the report: {}",
            or_none(&request, "no request")
        ),
    );
    sheet.check(
        !request.is_empty()
            && !request.contains("[mock:person-")
            && !request.contains("First round:"),
        "chat, person: and neither an earlier round nor anything the person wrote to the session",
        &format!(
            "chat, person: the parent's model reads an earlier round or the person's words: {}",
            or_none(&request, "no request")
        ),
    );
    Ok(())
}

fn a_stop_that_closes(stack: &Stack, sheet: &mut Sheet, parent: &str) -> Result<()> {
    let text = "Read it all once. [mock:person-stop]";
    let Some(session) = stack.start(sheet, parent, text, false)? else {
        return Ok(());
    };
    std::thread::sleep(3 * SECOND);
    sheet.expect(
        "chat, person: stop of a session that closes when done answers 200",
        &stack.cancel(&session.child)?,
        "200",
    );
    sheet.expect(
        "chat, person: its round is cancelled",
        &wait_state(&stack.rpc, &session.child, SECOND, STOPPED_WITHIN)?,
        "cancelled",
    );
    sheet.expect(
        "chat, person: and the session is closed",
        &stack.wait_child_state(&session.child, "closed")?,
        "closed",
    );
    Ok(())
}

fn the_limit(stack: &Stack, sheet: &mut Sheet, parent: &str) -> Result<()> {
    let text = "Read slowly. [mock:person-stop]";
    let mut working = Vec::new();
    for _ in 0..MAX_WORKING {
        working.extend(stack.start(sheet, parent, text, true)?);
    }
    let (status, request) = stack.ask_start(parent, text, true)?;
    let ended = stack.start_ended(parent, &request)?;
    sheet.expect(
        "chat, person: the start past the limit answers 200 and ends failed, in adam's words",
        &format!(
            "{status} {}",
            jqr(r#""\(.outcome) \(.reason // "" | .[0:28])""#, &ended)?
        ),
        &format!("200 failed {MAX_WORKING} rounds are already working"),
    );
    for session in &working {
        stack.rpc.status(
            "closeChildSession",
            &[
                Arg::Text("threadId", &session.child),
                Arg::Json("body", r#"{"cancel":true}"#),
            ],
        )?;
    }
    let mut closed = 0;
    for session in &working {
        if stack.wait_child_state(&session.child, "closed")? == "closed" {
            closed += 1;
        }
    }
    sheet.expect(
        "chat, person: a close with cancel closes each working session",
        &closed.to_string(),
        &MAX_WORKING.to_string(),
    );
    Ok(())
}
