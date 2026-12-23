//! Mentions (ADR 0026), with the owner's own example (docs/vision.md, capability 4): "Help me
//! understand football in Europe from 2011 till 2019. @researcher first check for data from that
//! period and @browser you look for pictures to illustrate this experiment. And then @coder will plot
//! the whole thing."
//!
//! The agent addressed is `chat` (adam-agent, a folder, from the coder's pinned image) on the scripted
//! `mock-persona`, whose `[mock:football]` script (dev/wiremock/model/mappings/football*.json) calls
//! the thread tool `ask_agent` three times, one a turn and in order, then names the three answers it
//! finds in the results. The agents it asks are mocks: `mock-researcher` and `mock-browser` (WireMock
//! A2A agents, answering "Data: ..." and "Pictures: ...") and `mock-coder` (the WireMock `mock-agent`,
//! which answers a message that holds `[mock:football]` with "Plot: ..."). The person's labels are
//! @researcher, @browser and @coder; the references carry the ids.
//!
//! THE LIMIT OF WHAT IS ASSERTED. The asked agents answer with fixed words and cannot call a tool, so
//! no child step under `ask-<n>` can be asserted here (docs/api/thread-tools-v1.md, "The child task").
//! The Rust tests do (`cargo test -p orch-e2e --test ask_agent`, `-p orch-surface-thread-tools --test
//! ask`). The scenario prints how many `agent_step` events sit under an `ask-<n>` path ("note:") and
//! does not count them as a check. The checks:
//! * listAgents lists the four agents; the capabilities of `chat` list mentions/v1 and thread-tools/v1,
//!   those of the plain `mock-coder` have no mentions key;
//! * A MENTION OF NOBODY is refused by name, no thread is created and the model was never asked;
//! * THE FOOTBALL REQUEST, with three mentions (ASCII text, so an offset is a byte, a UTF-16 unit and
//!   a character): the run ends well and the thread `done`; the `user_message` holds the three
//!   references as sent, each label at its offset;
//! * the log has three `ask_started` by `main`, depth 1, in the order researcher, browser, coder, each
//!   `ask_finished` `completed` with the agent's own words, one ask after the other;
//! * each asked agent got exactly one request, with the bearer token of dev/agents.yaml, naming no
//!   context (ADR 0055), the words the model asked with and none of the conversation; the coder's
//!   message carries the first two answers;
//! * the thread holds no message, step or artifact of the asked agents, and no gate judged them;
//! * the chat's final message names the three answers; the model was offered `ask_agent` and asked four
//!   times, each later request ending with the result of the ask before it;
//! * the AG-UI stream, as the run streamed it and as the connect replay reads it: `sub-ask-1` to
//!   `sub-ask-3` under the chat agent's own invocation, and one `vymalo.ask` activity per ask;
//! * `mock-model` matched every request.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (dev@example.com),
//! `MOCK_MODEL_URL` (http://127.0.0.1:${MOCK_MODEL_PORT:-8094}), `MOCK_RESEARCHER_URL`
//! (http://127.0.0.1:${MOCK_RESEARCHER_PORT:-8086}), `MOCK_BROWSER_URL`
//! (http://127.0.0.1:${MOCK_BROWSER_PORT:-8087}), `MOCK_CODER_URL`
//! (http://127.0.0.1:${MOCK_AGENT_PORT:-8081}), `MOCK_AGENT_TOKEN` (dev-mock-token, what compose.yaml
//! sets the token of the mocks to), `TIMEOUT` (120, the seconds to wait for a thread to stop),
//! `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journals of `mock-model`, `mock-researcher`, `mock-browser` and `mock-agent`
//! first.

use std::time::Duration;

use anyhow::Result;

use super::browser::{NO_LOG, names};
use super::rpc::{Arg, Reply, Rpc, auth_header, events_of};
use super::talk::{asked, or_none, outcome, unmatched, with};
use super::{
    Env, Sheet, empty_journal, fetch, finished, head, jq, jqr, require_agents, require_tools,
    run_message, uuid, wait_state,
};

const MENTIONS: &str = "https://agents.vymalo.com/a2a/extensions/mentions/v1";
const THREAD_TOOLS: &str = "https://agents.vymalo.com/a2a/extensions/thread-tools/v1";
const FOOTBALL: &str = "[mock:football] Help me understand football in Europe from 2011 till 2019. @researcher first check for data from that period and @browser you look for pictures to illustrate this experiment. And then @coder will plot the whole thing.";
/// What the person calls each asked agent, and its id in dev/agents.yaml: a label is never an id.
const ASKED: [(&str, &str); 3] = [
    ("researcher", "mock-researcher"),
    ("browser", "mock-browser"),
    ("coder", "mock-coder"),
];

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "mentions e2e")
}

struct Stack {
    rpc: Rpc,
    model: String,
    /// The mocks of [`ASKED`], in its order.
    mocks: [String; 3],
    token: String,
    timeout: u64,
}

impl Stack {
    /// One message to the chat with these mentions, its run read to the end of its stream.
    fn message(&self, thread: &str, text: &str, mentions: &str) -> Result<(String, Reply)> {
        let props = format!(r#"{{"vymalo.mentions":{mentions}}}"#);
        run_message(&self.rpc, "chat", thread, text, &props, self.timeout)
    }
}

/// The reference to `label` where it stands in `text`, as JSON.
fn mention(text: &str, label: &str, id: &str) -> String {
    let start = text.find(label).unwrap_or(text.len());
    format!(
        r#"{{"agentId":"{id}","label":"{label}","start":{start},"end":{}}}"#,
        start + label.len()
    )
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let port = |name: &str, default: &str| format!("http://127.0.0.1:{}", env.or(name, default));
    let base = env.url("BASE_URL", &port("EDGE_PORT", "8080"));
    let header = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
    let stack = Stack {
        rpc: Rpc::new(env, &base, header)?,
        model: env.url("MOCK_MODEL_URL", &port("MOCK_MODEL_PORT", "8094")),
        mocks: [
            env.url("MOCK_RESEARCHER_URL", &port("MOCK_RESEARCHER_PORT", "8086")),
            env.url("MOCK_BROWSER_URL", &port("MOCK_BROWSER_PORT", "8087")),
            env.url("MOCK_CODER_URL", &port("MOCK_AGENT_PORT", "8081")),
        ],
        token: env.or("MOCK_AGENT_TOKEN", "dev-mock-token"),
        timeout: env.seconds("TIMEOUT", 120)?,
    };
    require_tools(&["curl", "jq"])?;
    require_agents(
        &stack.rpc,
        &["chat", "mock-researcher", "mock-browser", "mock-coder"],
    )?;
    sheet.ok("listAgents lists chat, mock-researcher, mock-browser and mock-coder");
    capabilities(&stack, sheet)?;
    empty_journal(sheet, &stack.model)?;
    for mock in &stack.mocks {
        empty_journal(sheet, mock)?;
    }
    nobody(&stack, sheet)?;

    let thread = uuid()?;
    let mentions = ASKED.map(|(label, id)| mention(FOOTBALL, &format!("@{label}"), id));
    let mentions = format!("[{}]", mentions.join(","));
    sheet.say(format!(
        "== the football request: thread {thread} (chat), mentioning @researcher @browser @coder"
    ));
    let (code, reply) = stack.message(&thread, FOOTBALL, &mentions)?;
    if code != "200" {
        sheet.bad(&format!(
            "runAgent chat answered HTTP {code}: {} {}",
            head(&reply.error, 300),
            head(&reply.body, 300)
        ));
        return Ok(());
    }
    let events = events_of(&reply.body)?;
    sheet.expect(
        "the run stream ended with RUN_FINISHED (success)",
        &outcome(&events)?,
        "success",
    );
    let state = wait_state(&stack.rpc, &thread, Duration::from_secs(2), stack.timeout)?;
    sheet.expect(
        "the thread ended done (a chat answers, it does not wait)",
        &state,
        "done",
    );
    let export = stack.rpc.export_or(&thread, NO_LOG)?;
    let replay = stack.rpc.log_of(&thread)?;
    let (ok, live) = jq(&["-s", "."], &events)?;
    let live = if ok { live } else { "[]".into() };

    the_log(sheet, &export, &mentions)?;
    the_answers(sheet, &export)?;
    asked_agents(&stack, sheet, &export)?;
    the_model(&stack, sheet)?;
    sheet.say("== what a live viewer reads (the AG-UI stream)");
    frames(sheet, "the run's stream", &live)?;
    frames(sheet, "the connect replay", &replay)?;
    sheet.expect(
        "mock-model matched every request",
        &unmatched(&stack.model)?,
        "0",
    );
    Ok(())
}

/// What an agent can do with a mention, before anyone sends.
fn capabilities(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== what an agent can do with a mention, before anyone sends");
    let of = |agent: &str, otherwise: &str| -> Result<String> {
        let reply = stack
            .rpc
            .call("getAgentCapabilities", &[Arg::Text("agentId", agent)])?;
        Ok(if reply.ok() {
            reply.body
        } else {
            otherwise.into()
        })
    };
    sheet.expect(
        "the capabilities of chat list mentions/v1 (the composer may offer agents) and thread-tools/v1 (ask_agent can reach it)",
        &with(
            &of("chat", "{}")?,
            &[("m", MENTIONS), ("t", THREAD_TOOLS)],
            r#"(.custom // {}) | [has($m), has($t)] | join(" ")"#,
        )?,
        "true true",
    );
    let plain = of("mock-coder", "none")?;
    sheet.expect(
        "the capabilities of the plain agent mock-coder were read (a document with its identity)",
        &jqr(r#".identity.name // "none""#, &plain)?,
        "Mock coder",
    );
    sheet.expect(
        "and have no mentions key (a card that does not list the extension gets the text as it is, and the web says so)",
        &jqr(
            r#"[(.custom // {}) | keys[] | select(contains("mentions"))] | length"#,
            &plain,
        )?,
        "0",
    );
    Ok(())
}

fn nobody(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== a mention of nobody");
    let thread = uuid()?;
    let text = "Hello @nobody, are you there? [mock:football]";
    let mentions = format!("[{}]", mention(text, "@nobody", "nobody"));
    let (code, reply) = stack.message(&thread, text, &mentions)?;
    sheet.expect(
        "a mention of an agent nobody knows is refused (a 422 on the route)",
        &code,
        "refused",
    );
    sheet.check(
        reply.body.contains("unknown agent 'nobody' in mentions"),
        "and says which one: unknown agent 'nobody' in mentions",
        &format!(
            "the 422 does not say \"unknown agent 'nobody' in mentions\": {}",
            head(&reply.body, 300)
        ),
    );
    sheet.expect(
        "nothing is written: no thread was created",
        &stack
            .rpc
            .status("getThread", &[Arg::Text("threadId", &thread)])?,
        "404",
    );
    sheet.expect(
        "and the model was never asked",
        &jqr("length", &asked(&stack.model, "mock-persona")?)?,
        "0",
    );
    Ok(())
}

fn the_log(sheet: &mut Sheet, export: &str, mentions: &str) -> Result<()> {
    sheet.say("== the log of the thread (the export)");
    let read = |program: &str| jqr(program, export);
    sheet.expect(
        "the export is a thread export",
        &read(".format")?,
        "another-agentic-system/thread-export",
    );
    sheet.expect(
        "the user_message holds the three references, as sent (ids, labels, offsets; keys in any order)",
        &jq(
            &[
                "-cS",
                r#"[.events[] | select(.kind == "user_message")][0].data.mentions"#,
            ],
            export,
        )?
        .1,
        &jq(&["-cS", "."], mentions)?.1,
    );
    sheet.expect(
        "each label stands at its offsets in the text",
        &read(r#"[.events[] | select(.kind == "user_message")][0] | .data.text as $t | [.data.mentions[] | $t[.start:.end]] | join(" ")"#)?,
        "@researcher @browser @coder",
    );
    let asks = |program: &str| {
        read(&format!(
            r#"[.events[] | select(.kind == "ask_started")] | {program}"#
        ))
    };
    sheet.expect(
        "three ask_started, the researcher, then the browser, then the coder",
        &asks(r#"map(.data.agent) | join(" ")"#)?,
        "mock-researcher mock-browser mock-coder",
    );
    sheet.expect(
        "numbered 1, 2, 3, as the steps ask-1, ask-2, ask-3 (the ask is a step of its own)",
        &asks(r#"map("\(.data.ask):\(.data.stepId)") | join(" ")"#)?,
        "1:ask-1 2:ask-2 3:ask-3",
    );
    sheet.expect(
        "every one is by main, at depth 1 (the addressed agent asked)",
        &asks(r#"map("\(.data.by):\(.data.depth)") | unique | join(" ")"#)?,
        "main:1",
    );
    sheet.expect(
        "and attributed to the agent that asked: chat",
        &asks(r#"map(.actor.name) | unique | join(" ")"#)?,
        "chat",
    );
    sheet.expect(
        "each ask is answered before the next is made: started, finished, started, finished, started, finished",
        &read(r#"[.events[] | select(.kind == "ask_started" or .kind == "ask_finished") | "\(.kind | sub("ask_"; ""))\(.data.ask)"] | join(" ")"#)?,
        "started1 finished1 started2 finished2 started3 finished3",
    );
    sheet.expect(
        "each ask_finished is completed",
        &read(
            r#"[.events[] | select(.kind == "ask_finished") | .data.state] | unique | join(" ")"#,
        )?,
        "completed",
    );
    sheet.expect(
        "attributed to the agent that answered",
        &read(r#"[.events[] | select(.kind == "ask_finished") | .actor.name] | join(" ")"#)?,
        "mock-researcher mock-browser mock-coder",
    );
    sheet.expect(
        "with the agents' own words: Data:, Pictures:, Plot:",
        &read(r#"[.events[] | select(.kind == "ask_finished") | .data.text | split(" ")[0]] | join(" ")"#)?,
        "Data: Pictures: Plot:",
    );
    sheet.expect(
        "the researcher's ask is the model's request for data, the browser's for pictures",
        &asks(r#"[(.[0].data.text | startswith("Find data on football")), (.[1].data.text | startswith("Find pictures"))] | join(" ")"#)?,
        "true true",
    );
    Ok(())
}

/// What the three agents answered, and what the chat made of it.
fn the_answers(sheet: &mut Sheet, export: &str) -> Result<()> {
    let read = |program: &str| jqr(program, export);
    let mut answers = Vec::new();
    for ask in 1..=3 {
        answers.push(read(&format!(
            r#"[.events[] | select(.kind == "ask_finished" and .data.ask == {ask})][0].data.text // """#
        ))?);
    }
    let said = |i: usize| or_none(&answers[i], "<nothing>");
    sheet.say(format!("the researcher said: {}", said(0)));
    sheet.say(format!("the browser said:    {}", said(1)));
    sheet.say(format!("the coder said:      {}", said(2)));
    let coders = read(r#"[.events[] | select(.kind == "ask_started")] | .[2].data.text"#)?;
    sheet.check(
        names(&coders, &[&answers[0], &answers[1]]),
        "the coder was asked with the researcher's and the browser's answers in its request (the results of ask 1 and 2 were used)",
        &format!(
            "the coder's request does not hold both answers, in order (data: '{}', pictures: '{}')",
            answers[0], answers[1]
        ),
    );
    sheet.expect(
        "the thread holds no message, step or artifact of the asked agents (their own words are read for the answer, never copied into it)",
        &read(r#"[.events[] | select((.kind == "agent_message" or .kind == "agent_step" or .kind == "artifact" or .kind == "agent_status") and (.actor.name | IN("mock-researcher", "mock-browser", "mock-coder")))] | length"#)?,
        "0",
    );
    sheet.expect(
        "no gate judged an asked agent: no check_result of the thread names one of them",
        &read(r#"[.events[] | select(.kind == "check_result" and ((.data | tostring) | test("mock-researcher|mock-browser|mock-coder")))] | length"#)?,
        "0",
    );
    sheet.say(format!(
        "note: {} agent_step events sit under an ask-<n> path (the relayed tool calls of the asked agents; the WireMock agents make none, see the header)",
        read(r#"[.events[] | select(.kind == "agent_step" and ((.data.path // []) | .[0] // "" | test("^ask-[0-9]+$")))] | length"#)?
    ));
    let mut answer = read(
        r#"[.events[] | select(.kind == "agent_message" and .data.final == true) | .data.text] | last // empty"#,
    )?;
    if answer.is_empty() {
        answer = read(
            r#"[.events[] | select(.kind == "agent_status" and .data.state == "completed") | .data.detail] | last // empty"#,
        )?;
    }
    sheet.say(format!("the chat said: {}", or_none(&answer, "<nothing>")));
    for ((who, _), said) in ASKED.iter().zip(&answers) {
        if said.is_empty() {
            sheet.bad(&format!("the {who}'s answer is empty"));
        } else {
            sheet.check(
                answer.contains(said),
                &format!("the chat's final message names the {who}'s answer"),
                &format!("the chat's final message does not name the {who}'s answer ('{said}')"),
            );
        }
    }
    sheet.check(
        !answer.contains("(missing)") && !answer.contains("ask_agent was not offered"),
        "the chat's final message is not the script's fallback",
        "the chat says an answer is missing or that ask_agent was not offered: the results did not go back to the model, or the tool did not reach it",
    );
    Ok(())
}

/// The A2A calls a WireMock agent got, oldest first, each with its bearer token.
fn a2a_calls(mock: &str) -> Result<String> {
    let (ok, calls) = jq(
        &[
            "-c",
            r#"[.requests | reverse | .[] | select(.request.url == "/a2a" and .request.method == "POST")
              | {auth: (.request.headers.Authorization // .request.headers.authorization // ""), body: (.request.body | fromjson? // {})}]"#,
        ],
        &fetch(&format!("{mock}/__admin/requests"))?,
    )?;
    Ok(if ok { calls } else { "[]".into() })
}

fn asked_agents(stack: &Stack, sheet: &mut Sheet, export: &str) -> Result<()> {
    sheet.say("== what the asked agents were sent");
    for (i, ((_, id), mock)) in ASKED.iter().zip(&stack.mocks).enumerate() {
        let calls = a2a_calls(mock)?;
        let sends = |program: &str| {
            jqr(
                &format!(r#"[.[] | select(.body.method == "SendStreamingMessage")] | {program}"#),
                &calls,
            )
        };
        sheet.expect(
            &format!("{id} got exactly one SendStreamingMessage"),
            &sends("length")?,
            "1",
        );
        sheet.expect(
            &format!("{id}: with the bearer token of dev/agents.yaml"),
            &sends(r#".[0].auth // """#)?,
            &format!("Bearer {}", stack.token),
        );
        sheet.expect(
            &format!("{id}: naming no context: the asked agent starts a conversation of its own (ADR 0055), never the thread's"),
            &sends(r#".[0].body.params.message.contextId // """#)?,
            "",
        );
        let sent = sends(r#".[0].body.params.message.parts[0].text // """#)?;
        sheet.expect(
            &format!("{id}: the words it was sent are the ask's own text in the log"),
            &sent,
            &jqr(
                &format!(
                    r#"[.events[] | select(.kind == "ask_started" and .data.ask == {})][0].data.text // """#,
                    i + 1
                ),
                export,
            )?,
        );
        let conversation = [
            "@researcher",
            "@browser",
            "@coder",
            "Help me understand",
            "[mock:football] Help",
        ];
        sheet.check(
            !conversation.iter().any(|words| sent.contains(words)),
            &format!("{id} was sent none of the conversation: the asked agent does not see it"),
            &format!("{id} was sent the person's conversation (a label or the person's words are in its message)"),
        );
    }
    Ok(())
}

fn the_model(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== what the model was sent");
    let requests = asked(&stack.model, "mock-persona")?;
    let read = |program: &str| jqr(program, &requests);
    sheet.expect(
        "four model requests: the three calls and the answer",
        &read("length")?,
        "4",
    );
    let offered = read(r#"[.[0].tools // [] | .[].function.name] | join(" ")"#)?;
    sheet.check(
        offered.split(' ').any(|tool| tool == "ask_agent"),
        &format!("the model was offered ask_agent, the tool of the thread's endpoint (tools: {offered})"),
        &format!(
            "the model was offered '{}', want ask_agent among them (did the grant of the thread's tools reach chat? did the run carry mentions?)",
            or_none(&offered, "no tool")
        ),
    );
    sheet.expect(
        "each request ends with the result of the ask before it: none, fb-call-1, fb-call-2, fb-call-3",
        &read(r#"[.[] | (.messages[-1] | if .role == "tool" then .tool_call_id else "none" end)] | join(" ")"#)?,
        "none fb-call-1 fb-call-2 fb-call-3",
    );
    sheet.expect(
        "the last request holds the three results, one per call",
        &read(r#"[.[3].messages[] | select(.role == "tool") | .tool_call_id] | join(" ")"#)?,
        "fb-call-1 fb-call-2 fb-call-3",
    );
    sheet.expect(
        "and each result is the asked agent's answer",
        &read(r#"[.[3].messages[] | select(.role == "tool") | (.content | tostring) | (if contains("Data: ") then "data" elif contains("Pictures: ") then "pictures" elif contains("Plot: ") then "plot" else "other" end)] | join(" ")"#)?,
        "data pictures plot",
    );
    sheet.expect(
        "the model was sent the person's words with the labels in them, as written (the text is not rewritten)",
        &read(r#"[.[0].messages[] | select(.role == "user") | .content | tostring] | last | contains("@researcher first check for data") and contains("@coder will plot")"#)?,
        "true",
    );
    Ok(())
}

/// That `events` (a JSON array) tell the football request as a chat agent with three subagents.
fn frames(sheet: &mut Sheet, label: &str, events: &str) -> Result<()> {
    let started =
        |program: &str| format!(r#"[.[] | select(.type == "SUBAGENT_STARTED")] | {program}"#);
    sheet.expect(
        &format!("{label}: SUBAGENT_STARTED sub-ask-1, sub-ask-2, sub-ask-3, in this order, named after the asked agents"),
        &jqr(&started(r#"map(select(.subagentRunId | startswith("sub-ask-"))) | map("\(.subagentRunId):\(.name)") | join(" ")"#), events)?,
        "sub-ask-1:mock-researcher sub-ask-2:mock-browser sub-ask-3:mock-coder",
    );
    sheet.expect(
        &format!("{label}: the chat agent's own invocation is the one other subagent, named chat, with no parent"),
        &jqr(&started(r#"map(select(.subagentRunId | startswith("sub-ask-") | not)) | map("\(.name):\(.parentSubagentRunId // "none")") | join(" ")"#), events)?,
        "chat:none",
    );
    let invocation = jqr(
        &started(
            r#"map(select(.subagentRunId | startswith("sub-ask-") | not)) | .[0].subagentRunId // "none""#,
        ),
        events,
    )?;
    let of_chat = [("p", invocation.as_str())];
    sheet.expect(
        &format!("{label}: each sub-ask has the chat agent's run ({invocation}) as parentSubagentRunId"),
        &with(events, &of_chat, &started(r#"map(select(.subagentRunId | startswith("sub-ask-"))) | map(.parentSubagentRunId == $p) | unique | join(" ")"#))?,
        "true",
    );
    sheet.expect(
        &format!("{label}: each sub-ask ends SUBAGENT_FINISHED completed, and none ends in SUBAGENT_ERROR"),
        &jqr(
            r#"([.[] | select(.type == "SUBAGENT_FINISHED" and (.subagentRunId | startswith("sub-ask-"))) | "\(.subagentRunId):\(.result.state)"] | join(" ")) as $finished
       | ([.[] | select(.type == "SUBAGENT_ERROR")] | length) as $errors | "\($finished) | \($errors)""#,
            events,
        )?,
        "sub-ask-1:completed sub-ask-2:completed sub-ask-3:completed | 0",
    );
    sheet.expect(
        &format!("{label}: one vymalo.ask activity per ask ends completed, with the agent and the answer, in the subagent of the agent that asked"),
        &with(
            events,
            &of_chat,
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.ask")] | group_by(.messageId) | map(last)
       | map("\(.messageId):\(.content.agent):\(.content.state):\(.content.by):\(.subagentRunId == $p):\(.content.answer | split(" ")[0])") | join(" ")"#,
        )?,
        "ask-1:mock-researcher:completed:main:true:Data: ask-2:mock-browser:completed:main:true:Pictures: ask-3:mock-coder:completed:main:true:Plot:",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let mut vars = vec![("AUTH_BEARER", "t"), ("TIMEOUT", "1"), ("RPC_TIMEOUT", "1")];
        vars.extend(
            [
                "BASE_URL",
                "MOCK_MODEL_URL",
                "MOCK_RESEARCHER_URL",
                "MOCK_BROWSER_URL",
                "MOCK_CODER_URL",
            ]
            .map(|name| (name, base)),
        );
        run(&Env::of(&vars), sheet)
    }

    #[test]
    fn a_reference_stands_where_its_label_does() {
        assert_eq!(
            mention("Hi @nobody!", "@nobody", "nobody"),
            r#"{"agentId":"nobody","label":"@nobody","start":3,"end":10}"#
        );
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"chat"},{"id":"mock-researcher"},{"id":"mock-browser"},{"id":"mock-coder"}]"#
            } else if path.ends_with("runAgent") {
                r#"[{"kind":"event","event":{"type":"RUN_FINISHED"}}]"#
            } else {
                r#"{"state":"failed"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        for line in [
            "FAIL a mention of an agent nobody knows is refused (a 422 on the route): expected 'refused', got '200'",
            "FAIL the thread ended done (a chat answers, it does not wait): expected 'done', got 'failed'",
            "FAIL the coder's answer is empty",
            "FAIL mock-browser got exactly one SendStreamingMessage: expected '1', got '0'",
            "mentions e2e FAILED",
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
    fn a_stack_that_never_answers_ends_with_2() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(started.elapsed() < Duration::from_secs(10));
        Ok(())
    }
}
