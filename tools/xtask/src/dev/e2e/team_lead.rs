//! A team lead that reads its thread (ADR 0074, docs/api/team-reading-v1.md; how-to:
//! docs/guides/run-a-team-chat-locally.md, "Read the thread as the lead"): the lead of a saved team
//! is `team-lead`, a folder agent on a scripted model (dev/agents/team-lead/agent,
//! dev/wiremock/model/mappings/team-lead.json). It calls the thread's own `read_thread` tool, which
//! a WireMock agent cannot (the `team` scenario).
//!
//! The preset `lead-reads` has two members: `lead` (agent `team-lead`) and `helper` (agent
//! `mock-team-writer`, which never gets a turn). It runs as `team@example.com`. What it checks:
//! * the preset is saved, and a chat started with it is the lead's;
//! * `[mock:team-read]` makes the lead read the thread's steps 30 times, one call a turn (every
//!   second call passes `cursor: "0.0"`, so that the agent does not refuse a third equal call). The
//!   log holds 60 `agent_step` events or more, the thread ends `done` with the lead's words, the
//!   model was offered the tool and the last result is a page of entries;
//! * `[mock:team-summary]` makes the lead ask for the summary. The log holds more than 50 events,
//!   so the orchestrator asks its `description` model and writes a `team_summary` event; the tool's
//!   result and the lead's words say the same text. That run is sent as the signing client with the
//!   person's prompt envelope (ADR 0123), which the orchestrator's own model calls need.
//!
//! Not here: the members' own tokens (only the lead's agent may call the team tools today).
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (team@example.com),
//! `MOCK_MODEL_URL` (http://127.0.0.1:${MOCK_MODEL_PORT:-8094}), `TIMEOUT` (180, the seconds to
//! wait for each step), `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journal of `mock-model` first. Needs curl, jq and python3 (the envelope).

use std::path::Path;

use anyhow::Result;

use super::rpc::{Rpc, auth_header};
use super::team::{Lab, Team};
use super::utility::envelope;
use super::{
    Env, Sheet, empty_journal, fetch, finished, message_input, of, require_agents, require_tools,
    taken, uuid,
};

const READS: i64 = 30;

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    finished(sheet, body, "team lead e2e")
}

struct Stack<'a> {
    root: &'a Path,
    lab: Lab,
    /// The same person as the signing client (`auth.signingClients`).
    signer: Rpc,
    model: String,
}

impl Stack<'_> {
    fn journal(&self) -> Result<String> {
        fetch(&format!("{}/__admin/requests", self.model))
    }

    /// What the last request of the lead's model whose body holds `marker` got back for the tool
    /// call `call`; `None` when no request holds one.
    fn tool_result(&self, marker: &str, call: &str) -> Result<Option<String>> {
        // The dot tells an empty result from none.
        let out = of(
            &self.journal()?,
            &[
                "-r",
                "--arg",
                "m",
                marker,
                "--arg",
                "id",
                call,
                r#"[.requests | reverse | .[] | (.request.body | fromjson? // {})
      | select(.model == "mock-team-lead" and ((.messages // []) | length) > 0 and ((.messages | tostring) | contains($m)))
      | (.messages[] | select(.role == "tool" and .tool_call_id == $id) | .content)] | last // empty | "." + tostring"#,
            ],
        )?;
        Ok(out.strip_prefix('.').map(str::to_string))
    }

    /// The names of the tools the model was offered in its first request.
    fn offered(&self) -> Result<String> {
        of(
            &self.journal()?,
            &[
                "-r",
                r#"[.requests | reverse | .[] | (.request.body | fromjson? // {}) | select(.model == "mock-team-lead")] | first | [.tools[]?.function.name] | join(" ")"#,
            ],
        )
    }

    /// One message of the person, to its end; with `sign`, as the signing client with the
    /// person's envelope.
    fn send(&self, thread: &str, text: &str, props: &str, sign: bool) -> Result<String> {
        let input = message_input(thread, text, props)?;
        let (as_who, envelope) = if sign {
            let message = of(&input, &["-r", ".messages[0].id"])?;
            let (envelope, _) = envelope(self.root, "team-lead", thread, &message, text)?;
            (&self.signer, Some(envelope))
        } else {
            (&self.lab.rpc, None)
        };
        let (code, _) = self
            .lab
            .send(as_who, "team-lead", thread, &input, envelope.as_deref())?;
        Ok(code)
    }

    /// Unless `state` is `done`, what the log says about the end of the turn, with anything that
    /// reads as a credential masked.
    fn why_not_done(&self, sheet: &mut Sheet, thread: &str, state: &str) -> Result<()> {
        if state == "done" {
            return Ok(());
        }
        let lines = of(
            &self.lab.log(thread)?,
            &[
                "-r",
                r#".events[] | select(.kind == "turn_finished" or .kind == "agent_status" or .kind == "error")
    | "     \(.kind): \(.data | tojson
        | gsub("(?i)(?<k>bearer|basic|token|secret|password|key)(?<s>[\"\\\\:= ]+)[^\"\\\\ ,}]{8,}"; "\(.k)\(.s)***")
        | gsub("eyJ[A-Za-z0-9_.-]{10,}"; "***") | .[0:600])""#,
            ],
        )?;
        if !lines.is_empty() {
            sheet.say(lines);
        }
        Ok(())
    }
}

/// The member each `turn_started` names.
fn turns(log: &str) -> Result<String> {
    of(
        log,
        &[
            "-r",
            r#"[.events[] | select(.kind == "turn_started") | .data.member] | join(",")"#,
        ],
    )
}

const PRESET: &str = r#"{
  name: "lead-reads",
  title: "Lead reads",
  lead: "lead",
  members: [
    {name: "lead", target: {agentId: "team-lead"}, role: "Leads the team and reads what the thread has said."},
    {name: "helper", target: {agentId: "mock-team-writer"}, role: "Helps when the lead asks. It gets no turn in this example."}
  ],
  charter: "Read the thread when you are asked what the team has said.",
  maxHandoffs: $h,
  handoffApproval: "ask",
  pushTokens: $p
}"#;

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let base = env.url("BASE_URL", &edge);
    let email = env.or("AUTH_EMAIL", "team@example.com");
    let header = auth_header(env, &email)?;
    let signing = auth_header(&env.with("OIDC_AZP", "dev-signing"), &email)?;
    let model = format!("http://127.0.0.1:{}", env.or("MOCK_MODEL_PORT", "8094"));
    let stack = Stack {
        root,
        lab: Lab {
            rpc: Rpc::new(env, &base, header)?,
            timeout: env.seconds("TIMEOUT", 180)?,
        },
        signer: Rpc::new(env, &base, signing)?,
        model: env.url("MOCK_MODEL_URL", &model),
    };
    let lab = &stack.lab;
    require_tools(&["curl", "jq"])?;
    require_agents(&lab.rpc, &["team-lead", "mock-team-writer"])?;
    sheet.ok("listAgents lists the lead's agent and the helper's");
    let caps = lab.caps(sheet, &email)?;
    empty_journal(sheet, &stack.model)?;

    sheet.say("== a preset whose lead is a folder agent");
    lab.delete_named("lead-reads")?;
    let Some(team) = lab.create(sheet, &caps, PRESET)? else {
        return Ok(());
    };
    let thread = uuid()?;
    let Some(log) = reads_the_steps(&stack, sheet, &team, &thread)? else {
        return Ok(());
    };
    if !reads_the_summary(&stack, sheet, &thread, &log)? {
        return Ok(());
    }
    lab.clean_up(sheet, &team)
}

/// The log once the steps are in it, or `None` when they did not come.
fn reads_the_steps(
    stack: &Stack,
    sheet: &mut Sheet,
    team: &Team,
    thread: &str,
) -> Result<Option<String>> {
    let lab = &stack.lab;
    sheet.say(format!(
        "== the lead reads the steps of its thread, {READS} times"
    ));
    let props = of(
        "",
        &[
            "-nc",
            "--arg",
            "team",
            &team.id,
            r#"{"vymalo.team": $team}"#,
        ],
    )?;
    let text = "Read the whole thread, a page at a time, and say how many times you read it. [mock:team-read]";
    let code = stack.send(thread, text, &props, false)?;
    sheet.expect("runAgent with vymalo.team answers 200", &code, "200");
    let state = lab.wait_state(thread, "done")?;
    sheet.expect(
        "the thread ends done: the lead answered and nothing waits",
        &state,
        "done",
    );
    stack.why_not_done(sheet, thread, &state)?;
    // What the lead said and what its model was offered: the first thing to read when the steps
    // do not come.
    let log = lab.log(thread)?;
    let said = of(
        &log,
        &[
            "-r",
            r#"[.events[] | select(.kind == "agent_message") | .data.text] | last // "nothing" | .[0:200]"#,
        ],
    )?;
    sheet.say(format!("     the lead said: {said}"));
    let kinds = of(&log, &["-r", r#"[.events[].kind] | join(" ")"#])?;
    sheet.say(format!("     events: {kinds}"));
    sheet.say(format!("     the model was offered: {}", stack.offered()?));
    let steps = READS * 2;
    let what = format!("{steps} step events or more: two for each of the {READS} reads");
    if !lab
        .wait_log(
            sheet,
            thread,
            r#".kind == "agent_step""#,
            steps,
            &what,
            true,
        )?
        .0
    {
        return Ok(None);
    }
    let log = lab.log(thread)?;
    let read = |program: &str| of(&log, &["-r", program]);
    sheet.expect(
        "team_formed holds the preset's lead and its members, in order",
        &read(
            r#"[.events[] | select(.kind == "team_formed")] | first | "\(.data.lead) \([.data.members[].name] | join(","))""#,
        )?,
        "lead lead,helper",
    );
    sheet.expect("the only turn is the lead's", &turns(&log)?, "lead");
    sheet.expect(
        "the lead's words say how many times it read",
        &read(
            r#"[.events[] | select(.kind == "agent_message" and (.data.text // "" | contains("30 times")))] | length > 0"#,
        )?,
        "true",
    );
    let offered = stack.tool_result("[mock:team-read]", "tl-1")?;
    sheet.expect(
        "the model was offered read_thread, and the lead asked for the steps",
        &offered.is_some().to_string(),
        "true",
    );
    let last = stack
        .tool_result("[mock:team-read]", &format!("tl-{READS}"))?
        .unwrap_or_default();
    for (name, words) in [
        (
            "the last result is a page of entries (pieces), not a refusal",
            "pieces",
        ),
        ("the page frames what it holds as data (a notice)", "notice"),
        (
            "the thread is the lead's: the page names the person's first message",
            "Read the whole thread",
        ),
    ] {
        sheet.expect(name, &last.contains(words).to_string(), "true");
    }
    Ok(Some(log))
}

/// False when the summary or its words did not come.
fn reads_the_summary(stack: &Stack, sheet: &mut Sheet, thread: &str, steps: &str) -> Result<bool> {
    let lab = &stack.lab;
    sheet.say("== the lead reads the summary");
    let now = taken(steps, &["-r", ".events | length"])?;
    sheet.check(
        now.parse::<i64>().is_ok_and(|n| n >= 50),
        &format!("the log has {now} events: a summary can be written for 1 to 50"),
        &format!("the log has only {now} events, a summary needs 50"),
    );
    let text = "Now read the summary of the thread and say what it holds. [mock:team-summary]";
    let code = stack.send(thread, text, "{}", true)?;
    sheet.expect("the second message answers 200", &code, "200");
    if !lab
        .wait_log(
            sheet,
            thread,
            r#".kind == "team_summary""#,
            1,
            "a team_summary event",
            true,
        )?
        .0
    {
        return Ok(false);
    }
    let state = lab.wait_state(thread, "done")?;
    sheet.expect("the thread ends done again", &state, "done");
    stack.why_not_done(sheet, thread, &state)?;
    let log = lab.log(thread)?;
    let read = |program: &str| of(&log, &["-r", program]);
    sheet.expect(
        "team_summary covers the thread from event 1 to a multiple of 50",
        &read(
            r#"[.events[] | select(.kind == "team_summary")] | first | .data | "\(.from) \(.to % 50 == 0 and .to >= 50)""#,
        )?,
        "1 true",
    );
    sheet.expect(
        "the summary is the description model's text",
        &read(r#"[.events[] | select(.kind == "team_summary")] | first | .data.text"#)?,
        "Mock thread description.",
    );
    sheet.expect(
        "the summary was written once",
        &read(r#"[.events[] | select(.kind == "team_summary")] | length"#)?,
        "1",
    );
    let result = stack
        .tool_result("[mock:team-summary]", "tl-sum")?
        .unwrap_or_default();
    sheet.expect(
        "the tool's result holds the summary",
        &result.contains("Mock thread description.").to_string(),
        "true",
    );
    // The turns are read from the log this wait saw last.
    let (_, last) = lab.wait_log(
        sheet,
        thread,
        r#".kind == "agent_message" and ((.data.text // "") | contains("The summary says: Mock thread description."))"#,
        1,
        "the lead's words with the summary",
        true,
    )?;
    sheet.expect("the turns are the lead's, two", &turns(&last)?, "lead,lead");
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("MOCK_MODEL_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run(&env, &root(), sheet)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"team-lead"},{"id":"mock-team-writer"}]"#
            } else if path.ends_with("getConfig") {
                r#"{"teams":{"limit":1,"defaultMaxHandoffs":2,"defaultPushTokens":3}}"#
            } else {
                r#"{"items":[],"state":"done"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL the log has no 60 step events or more")),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("team lead e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }
}
