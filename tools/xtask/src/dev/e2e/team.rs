//! A team chat (ADR 0074, issue #377; docs/api/teams-v1.md; how-to:
//! docs/guides/run-a-team-chat-locally.md): a person saves a team of three agents, starts a chat
//! with it, answers a hand-off twice and a checkpoint once, and the log and the AG-UI stream say
//! who spoke at each step.
//!
//! The members `mock-team-planner`, `mock-team-writer` and `mock-team-reviewer` are one WireMock
//! A2A agent, `mock-team` (dev/wiremock/team). It answers as the member the orchestrator names
//! ("You are @planner,"): the planner ends with the line `@writer ...`, the writer with
//! `@reviewer ...` and the reviewer with `[checkpoint: ...]`. The orchestrator, not the mock, turns
//! those lines into hand-offs and a checkpoint.
//!
//! It runs as `team@example.com` (dev/mock-oidc/users.json). What it checks: the preset is saved,
//! listed and read back; a chat started with it is the lead's, ends in an interrupt and logs
//! `team_formed`, the turn and `handoff_proposed`; two approvals and one continued checkpoint; each
//! member got one message; the AG-UI cards and `vymalo.member`; the thread keeps its copy of the
//! team when the preset is deleted. Not here: `read_thread` and the summary (`team-lead`).
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (team@example.com),
//! `MOCK_TEAM_URL` (http://127.0.0.1:${MOCK_TEAM_PORT:-8108}), `TIMEOUT` (120, the seconds to wait
//! for each step), `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journal of `mock-team` first. Needs curl and jq.
//!
//! What a team chat and a lead that reads it share is here too: [`Lab`].

use std::time::{Duration, Instant};

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, events_of, frames_code};
use super::{
    Env, Sheet, empty_journal, fetch, finished, head, jq, message_input, of, require_agents,
    require_tools, taken, uuid, wait,
};

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "team e2e")
}

/// The person of a team scenario and how long each step is waited for.
pub(super) struct Lab {
    pub rpc: Rpc,
    pub timeout: u64,
}

/// What a preset's creation said.
pub(super) struct Team {
    pub id: String,
}

/// The limits getConfig says for a preset.
pub(super) struct Caps {
    pub max_handoffs: String,
    pub push_tokens: String,
}

impl Lab {
    /// The thread's log (the export); an empty one when it cannot be read.
    pub fn log(&self, thread: &str) -> Result<String> {
        self.rpc.export_or(thread, r#"{"events":[]}"#)
    }

    /// Waits until the log holds at least `want` events for which `filter` is true: whether it
    /// came, and the log as last read. After the time limit, `counted` says how many events it has.
    pub fn wait_log(
        &self,
        sheet: &mut Sheet,
        thread: &str,
        filter: &str,
        want: i64,
        what: &str,
        counted: bool,
    ) -> Result<(bool, String)> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        let program = format!("[.events[] | select({filter})] | length");
        loop {
            let log = self.log(thread)?;
            let (ok, n) = jq(&["-r", &program], &log)?;
            let n = if ok { n } else { "0".into() };
            if n.parse::<i64>().is_ok_and(|n| n >= want) {
                sheet.ok(&format!("the log has {what}"));
                return Ok((true, log));
            }
            if Instant::now() >= deadline {
                let mut bad = format!("the log has no {what} after {}s", self.timeout);
                if counted {
                    let (ok, events) = jq(&["-r", ".events | length"], &log)?;
                    let events = if ok { events } else { "0".into() };
                    bad.push_str(&format!(" (it has {events} events)"));
                }
                sheet.bad(&bad);
                return Ok((false, log));
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    }

    /// Waits until the thread is in the state `want`; the state it was last in.
    pub fn wait_state(&self, thread: &str, want: &str) -> Result<String> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        let state = |reply: &Reply| of(&reply.body, &["-r", ".state // empty"]);
        let (_, reply) = wait::for_thread(
            &self.rpc,
            thread,
            Duration::from_secs(2),
            wait::Limit::Until(deadline),
            |reply| Ok(state(reply)? == want),
        )?;
        let state = state(&reply)?;
        Ok(if state.is_empty() {
            "unknown".into()
        } else {
            state
        })
    }

    /// The `teams` of getConfig; exit 2 when there are none.
    pub fn caps(&self, sheet: &mut Sheet, email: &str) -> Result<Caps> {
        let reply = self.rpc.call("getConfig", &[])?;
        let config = if reply.ok() {
            reply.body
        } else {
            format!("{}\n{{}}", reply.body)
        };
        if of(&config, &["-r", ".teams.limit // empty"])?.is_empty() {
            eprintln!(
                "getConfig says no `teams` for {email}: is the orchestrator a build with team presets (docs/api/teams-v1.md), and {email} a user of dev/mock-oidc/users.json (rebuild mock-oidc)?"
            );
            return Err(super::Stop(2).into());
        }
        sheet.ok("getConfig says teams");
        Ok(Caps {
            max_handoffs: of(&config, &["-r", ".teams.defaultMaxHandoffs"])?,
            push_tokens: of(&config, &["-r", ".teams.defaultPushTokens"])?,
        })
    }

    /// Deletes the presets of this name: one an earlier run left, as a name is unique.
    pub fn delete_named(&self, name: &str) -> Result<()> {
        let listed = self.rpc.call("listTeams", &[])?;
        let (_, found) = jq(
            &[
                "-r",
                "--arg",
                "name",
                name,
                r#".items[] | select(.name == $name) | "\(.id):\(.revision)""#,
            ],
            &listed.body,
        )?;
        for old in found.split_whitespace() {
            let (id, revision) = old.split_once(':').unwrap_or((old, old));
            self.delete(id, revision)?;
        }
        Ok(())
    }

    /// `deleteTeam`; whether it was done.
    pub fn delete(&self, id: &str, revision: &str) -> Result<bool> {
        Ok(self
            .rpc
            .call(
                "deleteTeam",
                &[Arg::Text("teamId", id), Arg::Text("revision", revision)],
            )?
            .ok())
    }

    /// `createTeam` from the jq program of a preset; `None` when it was refused (said).
    pub fn create(&self, sheet: &mut Sheet, caps: &Caps, preset: &str) -> Result<Option<Team>> {
        let (ok, preset) = jq(
            &[
                "-n",
                "--argjson",
                "h",
                &caps.max_handoffs,
                "--argjson",
                "p",
                &caps.push_tokens,
                preset,
            ],
            "",
        )?;
        // jq's usage error: a limit getConfig did not say.
        if !ok {
            return Err(super::Stop(2).into());
        }
        let reply = self.rpc.call("createTeam", &[Arg::Json("body", &preset)])?;
        if !reply.ok() {
            sheet.bad(&format!(
                "createTeam failed: {} {}",
                head(&reply.error, 300),
                head(&reply.body, 300)
            ));
            return Ok(None);
        }
        let id = taken(&reply.body, &["-r", ".id // empty"])?;
        let revision = of(&reply.body, &["-r", ".revision"])?;
        sheet.ok(&format!("createTeam: {id} at revision {revision}"));
        Ok(Some(Team { id }))
    }

    /// Deletes the preset at the revision it has now, as a check.
    pub fn clean_up(&self, sheet: &mut Sheet, team: &Team) -> Result<()> {
        let reply = self.rpc.call("getTeam", &[Arg::Text("teamId", &team.id)])?;
        let revision = taken(&reply.body, &["-r", ".revision // empty"])?;
        sheet.check(
            self.delete(&team.id, &revision)?,
            "deleteTeam removes the preset",
            "deleteTeam failed",
        );
        Ok(())
    }

    /// One run of `agent` with `input` (and the person's envelope), read to its end as the plain
    /// person: what `rpc_frames_code` printed, and the frames.
    pub fn send(
        &self,
        as_who: &Rpc,
        agent: &str,
        thread: &str,
        input: &str,
        envelope: Option<&str>,
    ) -> Result<(String, String)> {
        let mut args = vec![Arg::Text("agentId", agent), Arg::Json("body", input)];
        if let Some(envelope) = envelope {
            args.push(Arg::Text("promptUserSignature", envelope));
        }
        let reply = as_who.frames("runAgent", &args, Some(self.timeout))?;
        let code = frames_code(&reply);
        let frames = self.rpc.run_to_end(thread, &reply.body, self.timeout)?;
        Ok((code, frames))
    }
}

/// The member each event of `kind` names, one a line.
fn members_of(log: &str, kind: &str) -> Result<String> {
    of(
        log,
        &[
            "-r",
            "--arg",
            "k",
            kind,
            ".events[] | select(.kind == $k) | .data.member // empty",
        ],
    )
}

/// The lines as `a,b,`, the way `tr` joined them.
fn joined(lines: &str) -> String {
    if lines.is_empty() {
        String::new()
    } else {
        format!("{},", lines.replace('\n', ","))
    }
}

/// How many lines hold `words`.
fn holding(text: &str, words: &str) -> String {
    text.lines()
        .filter(|l| l.contains(words))
        .count()
        .to_string()
}

struct Stack {
    lab: Lab,
    mock: String,
}

impl Stack {
    /// The text of each message the mock got, oldest first, one JSON string a line.
    fn mock_texts(&self) -> Result<String> {
        let journal = fetch(&format!("{}/__admin/requests", self.mock))?;
        of(
            &journal,
            &[
                "-c",
                r#".requests | reverse | .[] | (.request.body | fromjson? // {}) | select(.method == "SendStreamingMessage") | .params.message.parts[0].text"#,
            ],
        )
    }

    fn decide(
        &self,
        procedure: &str,
        thread: &str,
        number: (&str, &str),
        body: &str,
    ) -> Result<Reply> {
        self.lab.rpc.call(
            procedure,
            &[
                Arg::Text("threadId", thread),
                Arg::Json(number.0, number.1),
                Arg::Json("body", body),
            ],
        )
    }
}

const PRESET: &str = r#"{
  name: "release-notes",
  title: "Release notes",
  lead: "planner",
  members: [
    {name: "planner", target: {agentId: "mock-team-planner"}, role: "Plans the work and hands it to the writer."},
    {name: "writer", target: {agentId: "mock-team-writer"}, role: "Writes the draft and hands it to the reviewer."},
    {name: "reviewer", target: {agentId: "mock-team-reviewer"}, role: "Checks the draft and asks the person to confirm."}
  ],
  charter: "Write short release notes. Work in this order: the planner, the writer, the reviewer.",
  maxHandoffs: $h,
  handoffApproval: "ask",
  pushTokens: $p
}"#;

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let base = env.url("BASE_URL", &edge);
    let email = env.or("AUTH_EMAIL", "team@example.com");
    let header = auth_header(env, &email)?;
    let mock = format!("http://127.0.0.1:{}", env.or("MOCK_TEAM_PORT", "8108"));
    let stack = Stack {
        lab: Lab {
            rpc: Rpc::new(env, &base, header)?,
            timeout: env.seconds("TIMEOUT", 120)?,
        },
        mock: env.url("MOCK_TEAM_URL", &mock),
    };
    let lab = &stack.lab;
    require_tools(&["curl", "jq"])?;
    require_agents(
        &lab.rpc,
        &[
            "mock-team-planner",
            "mock-team-writer",
            "mock-team-reviewer",
        ],
    )?;
    sheet.ok("listAgents lists the three members' agents");
    let caps = lab.caps(sheet, &email)?;
    empty_journal(sheet, &stack.mock)?;

    sheet.say("== a preset of three members");
    lab.delete_named("release-notes")?;
    let Some(team) = lab.create(sheet, &caps, PRESET)? else {
        return Ok(());
    };
    let listed = lab.rpc.call("listTeams", &[])?;
    sheet.expect(
        "listTeams holds the preset with three members and the lead planner",
        &of(
            &listed.body,
            &[
                "-r",
                "--arg",
                "id",
                &team.id,
                r#".items[] | select(.id == $id) | "\(.name) \(.lead) \(.memberCount)""#,
            ],
        )?,
        "release-notes planner 3",
    );
    let read = lab.rpc.call("getTeam", &[Arg::Text("teamId", &team.id)])?;
    sheet.expect(
        "getTeam reads the members back in order",
        &of(&read.body, &["-r", r#"[.members[].name] | join(",")"#])?,
        "planner,writer,reviewer",
    );

    let thread = uuid()?;
    if !the_chat(&stack, sheet, &caps, &team, &thread)? {
        return Ok(());
    }
    let Some(log) = approvals(&stack, sheet, &thread)? else {
        return Ok(());
    };
    who_ran_what(&stack, sheet, &log)?;
    the_stream(&stack, sheet, &thread)?;

    lab.clean_up(sheet, &team)?;
    let kept = lab.rpc.export(&thread)?;
    sheet.expect(
        "the thread keeps its team when the preset is gone (it holds a copy)",
        &of(
            &kept.body,
            &[
                "-r",
                r#"[.events[] | select(.kind == "team_formed")] | length"#,
            ],
        )?,
        "1",
    );
    Ok(())
}

/// What `jq -rs` reads of the run's events.
fn finished_run(frames: &str, program: &str) -> Result<String> {
    of(&events_of(frames)?, &["-rs", program])
}

/// The planner's turn and its hand-off. False when there is no proposal.
fn the_chat(
    stack: &Stack,
    sheet: &mut Sheet,
    caps: &Caps,
    team: &Team,
    thread: &str,
) -> Result<bool> {
    let lab = &stack.lab;
    sheet.say("== a chat with the team: the planner's turn and its hand-off");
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
    let input = message_input(thread, "Write the release notes for version 2.", &props)?;
    // Any agent may be named: the thread is the lead's.
    let (code, frames) = lab.send(&lab.rpc, "mock-team-planner", thread, &input, None)?;
    sheet.expect("runAgent with vymalo.team answers 200", &code, "200");
    sheet.expect(
        "the run ends in an interrupt: the hand-off waits for the person",
        &finished_run(
            &frames,
            r#"[.[] | select(.type == "RUN_FINISHED")] | last | .outcome.type // """#,
        )?,
        "interrupt",
    );
    sheet.expect(
        "the interrupt's reason is handoff",
        &finished_run(
            &frames,
            r#"[.[] | select(.type == "RUN_FINISHED")] | last | .outcome.interrupts[0].reason // """#,
        )?,
        "handoff",
    );
    sheet.expect(
        "the thread is blocked on the person",
        &lab.wait_state(thread, "blocked")?,
        "blocked",
    );
    let (came, log) = lab.wait_log(
        sheet,
        thread,
        r#".kind == "handoff_proposed""#,
        1,
        "a hand-off proposal",
        false,
    )?;
    if !came {
        return Ok(false);
    }
    let read = |program: &str| of(&log, &["-r", program]);
    sheet.expect(
        "team_formed holds the preset's lead and its members, in order",
        &read(
            r#"[.events[] | select(.kind == "team_formed")] | first | "\(.data.lead) \([.data.members[].name] | join(","))""#,
        )?,
        "planner planner,writer,reviewer",
    );
    sheet.expect(
        "team_formed holds a copy of the preset's cap",
        &read(r#"[.events[] | select(.kind == "team_formed")] | first | .data.maxHandoffs"#)?,
        &caps.max_handoffs,
    );
    let turns = members_of(&log, "turn_started")?;
    sheet.expect(
        "the first turn is the lead's",
        turns.lines().next().unwrap_or_default(),
        "planner",
    );
    sheet.expect(
        "handoff_proposed: proposal 1, from the planner to the writer, with the planner's note",
        &read(
            r#"[.events[] | select(.kind == "handoff_proposed")] | first | .data | "\(.proposal) \(.from) \([.to] | flatten | join(",")) \(.note)""#,
        )?,
        "1 planner writer Write the release notes for version 2 from this plan.",
    );
    sheet.expect(
        "the thread has no second turn before the person answers",
        &joined(&turns),
        "planner,",
    );
    let texts = stack.mock_texts()?;
    sheet.expect(
        "the mock got one message so far, for the planner",
        &holding(&texts, "You are @planner,"),
        "1",
    );
    sheet.check(
        texts.contains("@writer: Writes the draft") && texts.contains("(lead)"),
        "the planner was told who the team is, and who leads it",
        &format!("the planner was not told the team: {}", head(&texts, 400)),
    );
    Ok(true)
}

/// Both hand-offs, the checkpoint and the person's answer; the log then, or `None` when a wait
/// gave up.
fn approvals(stack: &Stack, sheet: &mut Sheet, thread: &str) -> Result<Option<String>> {
    let lab = &stack.lab;
    sheet.say("== the person approves hand-off 1: the writer's turn and its hand-off");
    let approve = r#"{"decision":"approve"}"#;
    let reply = stack.decide("decideHandoff", thread, ("proposal", "1"), approve)?;
    sheet.expect(
        "decideHandoff approve answers with the member it goes to",
        &of(
            &reply.body,
            &["-r", r#""\(.decision) \(.to | join(",")) \(.capped)""#],
        )?,
        "approve writer false",
    );
    let (came, log) = lab.wait_log(
        sheet,
        thread,
        r#".kind == "handoff_proposed""#,
        2,
        "a second hand-off proposal",
        false,
    )?;
    if !came {
        return Ok(None);
    }
    sheet.expect(
        "handoff_decided by the person: approve",
        &of(
            &log,
            &[
                "-r",
                r#"[.events[] | select(.kind == "handoff_decided")] | first | .data.decision | if type == "object" then .kind else . end"#,
            ],
        )?,
        "approve",
    );
    sheet.expect(
        "the writer's hand-off (proposal 2) goes to the reviewer",
        &of(
            &log,
            &[
                "-r",
                r#"[.events[] | select(.kind == "handoff_proposed")] | last | .data | "\(.proposal) \(.from) \([.to] | flatten | join(","))""#,
            ],
        )?,
        "2 writer reviewer",
    );
    let stale = stack.decide("decideHandoff", thread, ("proposal", "1"), approve)?;
    sheet.expect(
        "a second approve of proposal 1 is stale (409)",
        &stale.status,
        "409",
    );

    sheet.say("== the person approves hand-off 2: the reviewer's turn and its checkpoint");
    let reply = stack.decide("decideHandoff", thread, ("proposal", "2"), approve)?;
    sheet.expect(
        "decideHandoff approve of proposal 2 goes to the reviewer",
        &of(&reply.body, &["-r", r#""\(.decision) \(.to | join(","))""#])?,
        "approve reviewer",
    );
    let (came, log) = lab.wait_log(
        sheet,
        thread,
        r#".kind == "team_checkpoint" and .data.reason != null"#,
        1,
        "a checkpoint",
        false,
    )?;
    if !came {
        return Ok(None);
    }
    sheet.expect(
        "the checkpoint is the reviewer's, number 1, with the reason it wrote",
        &of(
            &log,
            &[
                "-r",
                r#"[.events[] | select(.kind == "team_checkpoint" and .data.reason != null)] | first | .data | "\(.member) \(.checkpoint) \(.reason)""#,
            ],
        )?,
        "reviewer 1 The notes are ready to publish. Please confirm.",
    );
    sheet.expect(
        "the checkpoint wins over a hand-off: no third proposal",
        &of(
            &log,
            &[
                "-r",
                r#"[.events[] | select(.kind == "handoff_proposed")] | length"#,
            ],
        )?,
        "2",
    );
    sheet.expect(
        "the thread is blocked on the checkpoint",
        &lab.wait_state(thread, "blocked")?,
        "blocked",
    );

    sheet.say("== the person continues the checkpoint");
    let reply = stack.decide(
        "decideCheckpoint",
        thread,
        ("checkpoint", "1"),
        r#"{"decision":"continue"}"#,
    )?;
    sheet.expect(
        "decideCheckpoint continue answers with the number",
        &of(&reply.body, &["-r", r#""\(.checkpoint) \(.decision)""#])?,
        "1 continue",
    );
    sheet.expect(
        "the thread ends idle: the floor is the person's",
        &lab.wait_state(thread, "idle")?,
        "idle",
    );
    let log = lab.log(thread)?;
    sheet.expect(
        "the person's answer is the second team_checkpoint, with a decision",
        &of(
            &log,
            &[
                "-r",
                r#"[.events[] | select(.kind == "team_checkpoint")] | map(if .data.decision != null then "decided" else "asked" end) | join(",")"#,
            ],
        )?,
        "asked,decided",
    );
    Ok(Some(log))
}

/// The log's account of the turns, and what each member was sent.
fn who_ran_what(stack: &Stack, sheet: &mut Sheet, log: &str) -> Result<()> {
    sheet.say("== who ran what");
    sheet.expect(
        "turns started, in order",
        &joined(&members_of(log, "turn_started")?),
        "planner,writer,reviewer,",
    );
    sheet.expect(
        "turns finished, in order",
        &joined(&members_of(log, "turn_finished")?),
        "planner,writer,reviewer,",
    );
    sheet.expect(
        "two hand-offs decided, both by approve",
        &of(
            log,
            &[
                "-r",
                r#"[.events[] | select(.kind == "handoff_decided") | .data.decision | if type == "object" then .kind else . end] | join(",")"#,
            ],
        )?,
        "approve,approve",
    );
    let texts = stack.mock_texts()?;
    for member in ["planner", "writer", "reviewer"] {
        sheet.expect(
            &format!("the mock got exactly one message for @{member}"),
            &holding(&texts, &format!("You are @{member},")),
            "1",
        );
    }
    let reviewers: Vec<&str> = texts
        .lines()
        .filter(|l| l.contains("You are @reviewer,"))
        .collect();
    sheet.expect(
        "a member is told only its hand-off note: the reviewer got the writer's, not the planner's",
        &holding(
            &reviewers.join("\n"),
            "Check the draft for tone and accuracy",
        ),
        "1",
    );
    Ok(())
}

/// What a client draws.
fn the_stream(stack: &Stack, sheet: &mut Sheet, thread: &str) -> Result<()> {
    sheet.say("== the AG-UI stream");
    let frames = stack.lab.rpc.log_of(thread)?;
    let read = |program: &str| of(&frames, &["-r", program]);
    sheet.expect(
        "the vymalo.team card names the lead and the three members",
        &read(
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.team")] | last | .content | "\(.lead) \([.members[].name] | join(","))""#,
        )?,
        "planner planner,writer,reviewer",
    );
    sheet.expect(
        "each member's card line names its agent",
        &read(
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.team")] | last | .content.members | map(.agent) | join(",")"#,
        )?,
        "mock-team-planner,mock-team-writer,mock-team-reviewer",
    );
    sheet.expect(
        "the vymalo.handoff cards are proposals 1 and 2",
        &read(
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.handoff") | .content.proposal] | unique | join(",")"#,
        )?,
        "1,2",
    );
    sheet.expect(
        "hand-off card 1 ends approved",
        &read(
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .messageId == "handoff-1")] | last | .content.state"#,
        )?,
        "approved",
    );
    sheet.expect(
        "the vymalo.checkpoint card ends continued, and names the reviewer",
        &read(
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .messageId == "checkpoint-1")] | last | .content | "\(.state) \(.member)""#,
        )?,
        "continued reviewer",
    );
    let member_frames = of(
        &frames,
        &[
            "-c",
            r#"[.[] | select(.type == "SUBAGENT_STARTED" or (.type == "TEXT_MESSAGE_START" and .role == "assistant")) | {t: .type, name: (.name // null), member: (.metadata["vymalo.member"] // null)}]"#,
        ],
    )?;
    sheet.say(format!(
        "     member frames: {}",
        head(&member_frames, 1500)
    ));
    sheet.expect(
        "each member's turn is a subagent that carries vymalo.member, in order",
        &read(
            r#"[.[] | select(.type == "SUBAGENT_STARTED") | .metadata["vymalo.member"] // empty] | .[0:3] | join(",")"#,
        )?,
        "planner,writer,reviewer",
    );
    sheet.expect(
        "each member's words carry vymalo.member, in order",
        &read(
            r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "assistant") | .metadata["vymalo.member"] // empty] | .[0:3] | join(",")"#,
        )?,
        "planner,writer,reviewer",
    );
    let log = stack.lab.log(thread)?;
    for words in [
        "Plan: write the notes",
        "Draft: Version 2",
        "Review: the draft",
    ] {
        let (held, _) = jq(
            &[
                "-e",
                "--arg",
                "w",
                words,
                "[.events[] | select(.data | tojson | contains($w))] | length >= 1",
            ],
            &log,
        )?;
        sheet.check(
            held,
            &format!("the log holds the words that start '{words}'"),
            &format!("the log does not hold the words that start '{words}'"),
        );
    }
    sheet.expect(
        "the person's own message carries no member",
        &read(
            r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "user") | .metadata["vymalo.member"] // empty] | length"#,
        )?,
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
            ("MOCK_TEAM_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run(&env, sheet)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"mock-team-planner"},{"id":"mock-team-writer"},{"id":"mock-team-reviewer"}]"#
            } else if path.ends_with("getConfig") {
                r#"{"teams":{"limit":1,"defaultMaxHandoffs":2,"defaultPushTokens":3}}"#
            } else {
                r#"{"items":[]}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l
                    == "FAIL getTeam reads the members back in order: expected 'planner,writer,reviewer', got ''"),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("team e2e FAILED")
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

    #[test]
    fn a_log_that_never_holds_it_is_given_up_at_the_time_limit() -> Result<()> {
        let lab = Lab {
            rpc: Rpc::new(&Env::of(&[("RPC_TIMEOUT", "1")]), &silent()?, "x: y".into())?,
            timeout: 1,
        };
        let mut sheet = Sheet::new();
        let started = Instant::now();
        assert!(
            !lab.wait_log(&mut sheet, "t", ".kind == \"x\"", 1, "an x", true)?
                .0
        );
        assert_eq!(lab.wait_state("t", "done")?, "unknown");
        assert!(sheet.failed);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }
}
