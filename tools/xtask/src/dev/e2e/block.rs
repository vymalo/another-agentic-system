//! The kill switch (issue #295, docs/api/kill-switch.md): a person who holds `person.block` stops
//! another one, and lifts it.
//!
//! Start the `app` profile first. The people are users of dev/mock-oidc/users.json:
//! `moderator@example.com` has the role `moderator` of dev/orchestrator.yaml (`person.block`, no
//! `admin`), `blocked@example.com` and `dev@example.com` are users. The section `killSwitch` of the
//! same file turns the switch on. The agent is `chat`: its scripted `[mock:slow]` keeps a job working.
//!
//! What it checks:
//! * a person without `person.block` is 403 for the block, the lift and the list, and nothing of the
//!   list changes; the moderator's getMe lists `person.block` and no `admin`;
//! * the block cancels the job that works; a message on that thread and a new thread
//!   by the blocked person are refused 403, and the refused new thread was never made;
//! * the refusal never says the operator's reason; a second block is 409 `already_blocked`;
//! * the blocked person still reads their own thread, and another person still works;
//! * after the lift the person works again, and the list keeps who, when and why, for both.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `TIMEOUT` (120, the seconds to wait
//! for a thread), `OIDC_URL`, `RPC_TIMEOUT`. It lifts a block an earlier run left. Needs curl and jq.

use std::time::Duration;

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, error_code};
use super::{Env, Sheet, finished, of, run_message, uuid, wait, wait_state};

const MODERATOR: &str = "moderator@example.com";
const PERSON: &str = "blocked@example.com";
const BYSTANDER: &str = "dev@example.com";

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "block e2e")
}

struct People {
    moderator: Rpc,
    person: Rpc,
    bystander: Rpc,
    /// Seconds to wait for a thread.
    timeout: u64,
}

impl People {
    fn say(&self, who: &Rpc, thread: &str, text: &str) -> Result<Reply> {
        Ok(run_message(who, "chat", thread, text, "{}", self.timeout)?.1)
    }

    fn reaches(&self, thread: &str, state: &str) -> Result<bool> {
        let every = Duration::from_secs(1);
        let silent = Duration::from_secs(self.timeout);
        wait::for_state(&self.person, thread, state, every, self.timeout, silent)
    }

    fn finishes(&self, who: &Rpc, thread: &str) -> Result<String> {
        wait_state(who, thread, Duration::from_secs(1), self.timeout)
    }
}

/// `blockPerson` or `unblockPerson` for the person of this scenario.
fn switch(who: &Rpc, procedure: &str, reason: &str) -> Result<Reply> {
    let body = of(
        "",
        &[
            "-nc",
            "--arg",
            "person",
            PERSON,
            "--arg",
            "reason",
            reason,
            "{person: $person, reason: $reason}",
        ],
    )?;
    who.call(procedure, &[Arg::Json("body", &body)])
}

fn refused(sheet: &mut Sheet, name: &str, reply: &Reply, status: &str, code: &str) -> Result<()> {
    let got = format!("{} {}", reply.status, error_code(&reply.body)?);
    sheet.expect(name, &got, &format!("{status} {code}"));
    Ok(())
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let base = env.url("BASE_URL", &edge);
    let signed_in = |email: &str| Rpc::new(env, &base, auth_header(env, email)?);
    let people = People {
        moderator: signed_in(MODERATOR)?,
        person: signed_in(PERSON)?,
        bystander: signed_in(BYSTANDER)?,
        timeout: env.seconds("TIMEOUT", 120)?,
    };
    // An earlier run may have ended while the block stood: 404 when it did not.
    switch(
        &people.moderator,
        "unblockPerson",
        "left by an earlier scenario",
    )?;
    let reason = format!("scenario {}", uuid()?);
    who_may_switch(sheet, &people, &reason)?;
    let thread = blocked(sheet, &people, &reason)?;
    lifted(sheet, &people, &reason, &thread)
}

fn who_may_switch(sheet: &mut Sheet, people: &People, reason: &str) -> Result<()> {
    sheet.say("== a permission of its own");
    let me = people.moderator.call("getMe", &[])?;
    sheet.expect(
        "the moderator holds person.block and no admin",
        &of(
            &me.body,
            &[
                "-c",
                r#"[.permissions[].permission | select(IN("person.block", "admin"))]"#,
            ],
        )?,
        r#"["person.block"]"#,
    );
    for procedure in ["blockPerson", "unblockPerson"] {
        let reply = switch(&people.bystander, procedure, reason)?;
        sheet.expect(
            &format!("{procedure} without it is 403"),
            &reply.status,
            "403",
        );
    }
    let list = people.bystander.call("listBlocks", &[])?;
    sheet.expect("listBlocks without it is 403", &list.status, "403");
    Ok(())
}

/// The block, and what it stops. Gives the thread whose job it cancelled.
fn blocked(sheet: &mut Sheet, people: &People, reason: &str) -> Result<String> {
    sheet.say("== the block stops the job that works, and what comes next");
    let thread = uuid()?;
    let input = super::message_input(
        &thread,
        "[mock:slow] Refactor the parser, and take your time.",
        "{}",
    )?;
    let running = people.person.start_frames(
        "runAgent",
        &[Arg::Text("agentId", "chat"), Arg::Json("body", &input)],
        people.timeout,
    )?;
    sheet.check(
        people.reaches(&thread, "working")?,
        "the person has a job that works",
        "the person's slow job never worked",
    );
    let block = switch(&people.moderator, "blockPerson", reason)?;
    sheet.check(
        block.ok(),
        "the moderator blocks the person",
        &format!("blockPerson: {}", block.error),
    );
    sheet.check(
        people.reaches(&thread, "cancelled")?,
        "the job that worked is cancelled",
        "the job of the blocked person was not cancelled",
    );
    drop(running);
    let again = switch(&people.moderator, "blockPerson", reason)?;
    sheet.expect("a second block is 409", &again.status, "409");

    let message = people.say(&people.person, &thread, "hi")?;
    refused(
        sheet,
        "a message is refused",
        &message,
        "403",
        "person_blocked",
    )?;
    sheet.check(
        !message.body.contains(reason),
        "the refusal does not say the operator's reason",
        "the refusal says the operator's reason",
    );
    let new = uuid()?;
    let start = people.say(&people.person, &new, "hi")?;
    refused(
        sheet,
        "a new thread is refused",
        &start,
        "403",
        "person_blocked",
    )?;
    let read = |thread: &str| {
        people
            .person
            .call("getThread", &[Arg::Text("threadId", thread)])
    };
    sheet.expect("and was never made", &read(&new)?.status, "404");
    sheet.expect(
        "the person still reads their thread",
        &read(&thread)?.status,
        "200",
    );

    let other = uuid()?;
    people.say(&people.bystander, &other, "hi")?;
    sheet.expect(
        "another person still works",
        &people.finishes(&people.bystander, &other)?,
        "done",
    );
    Ok(thread)
}

fn lifted(sheet: &mut Sheet, people: &People, reason: &str, thread: &str) -> Result<()> {
    sheet.say("== the lift, and the record");
    let lift = switch(&people.moderator, "unblockPerson", "it was a test")?;
    sheet.check(
        lift.ok(),
        "the moderator lifts the block",
        &format!("unblockPerson: {}", lift.error),
    );
    let message = people.say(&people.person, thread, "hi")?;
    sheet.expect("a message is accepted again", &message.status, "200");
    sheet.expect(
        "and its job ends",
        &people.finishes(&people.person, thread)?,
        "done",
    );
    let list = people.moderator.call("listBlocks", &[])?;
    sheet.expect(
        "the list keeps who, when and why",
        &of(
            &list.body,
            &[
                "-c",
                "--arg",
                "reason",
                reason,
                "[.blocks[] | select(.reason == $reason)
                  | [.person, .state, .blockedBy, .liftedBy, .liftReason, (.blockedAt != null and .liftedAt != null)]]",
            ],
        )?,
        &format!(r#"[["{PERSON}","lifted","{MODERATOR}","{MODERATOR}","it was a test",true]]"#),
    );
    Ok(())
}
