//! The agents beside the coder (MVP slice 2): the stack lists three agents (Adam, the coder, `chat`,
//! `researcher`), and each answers in its role on the mocks, through the orchestrator.
//!
//! The scenario speaks AG-UI as the UI does: one `runAgent` per thread, the thread's state from
//! `getThread`, and the agent's words from the thread's frames (`connectThread`, mode run). The
//! models are scripts on WireMock (dev/wiremock/model, the `mock-model` service): `mock-persona`
//! greets from the first two lines of the agent's instructions, and `mock-researcher` calls
//! `search__web_search` and names the first link of what comes back. The checks:
//! * listAgents lists `adam chat researcher` first, in that order, and the card of each of the two
//!   new agents was read (the orchestrator gives its description);
//! * CHAT, "hi": the thread ends `done` (a chat answers, it does not wait), the run stream ends with
//!   RUN_FINISHED, the words say "I'm <name>" and the one-sentence summary of the folder, and do not
//!   ask for a repository; no artifact; the model's system prompt is the folder's instructions; it
//!   was offered no tool of the coder or of the search, and `turn_output`;
//! * RESEARCHER, "Who won the football world cup in 2014?": `done`, the words cite a link of the mock
//!   web search, which was called exactly once with the person's words; the model got the tool of the
//!   folder's mcp.json and the results back; the call is one step (`vymalo.step`, kind tool) labelled
//!   with the tool's title, `Web search`, whose start carries the call's `input` and whose end its
//!   `output` (docs/api/steps-v1.md, "Input and output");
//! * CHAT, a plan (`[mock:plan]`, ADR 0050): the chat was offered its three helpers, the sub-agents
//!   of its folder, through `subagent_start` and the prompt's *Child sessions* section that names
//!   them (adam-rs ADR 0089 slice C4); it starts `planner` with `wait: true`, which runs as a run of
//!   its own with its own prompt; the call is one sub-agent step; the plan comes back as the round's
//!   report, and the chat shows its goal and its questions and asks the person to say go;
//! * CHAT, the planner as a kept-open session (`[mock:plan-session]`, adam-rs ADR 0045 slice 6, ADR
//!   0072): the session is ONE child thread of the parent, however many rounds it has; the person
//!   sends it a second round, then closes it, and a message to it is then refused; the AG-UI stream
//!   has the session's card in the parent and `session-self` closed in the child;
//! * CHAT, the planner as a session the PERSON starts, steers and stops ([`person`]);
//! * ADAM (the coder), "hi", the contrast: `blocked`, and the words say "I'm Adam" (its folder's
//!   name, vendored);
//! * `mock-model` matched every request.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (dev@example.com),
//! `MOCK_MODEL_URL` (http://127.0.0.1:${MOCK_MODEL_PORT:-8094}), `MOCK_MCP_SEARCH_URL`
//! (http://127.0.0.1:${MOCK_MCP_SEARCH_PORT:-8096}), `CHAT_AGENT_DIR` (dev/agents/chat/agent) and
//! `RESEARCHER_AGENT_DIR` (dev/agents/researcher/agent), the folders the agents run on, `TIMEOUT`
//! (120, the seconds to wait for a thread to stop), `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journal of `mock-model` and the call journal of `mock-mcp-search` first.

mod person;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;

use super::greeting::persona;
use super::rpc::{Arg, Reply, Rpc, auth_header, error_code, events_of};
use super::talk::{all_matched, asked, or_none, outcome, said_logged, why, with};
use super::{
    Env, Sheet, Stop, empty_journal, empty_search_journal, fetch, finished, head, jq, jq_or, jqr,
    message_input, uuid, wait, wait_state, wait_stopped,
};

const SECOND: Duration = Duration::from_secs(1);
const NO_LOG: &str = r#"{"events":[]}"#;
const LINK: &str = "https://example.org/mock-search/";

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    finished(sheet, body, "agents e2e")
}

struct Stack {
    rpc: Rpc,
    model: String,
    search: String,
    chat_dir: PathBuf,
    researcher_dir: PathBuf,
    timeout: u64,
}

/// One thread whose first message was sent and answered.
struct Talk {
    thread: String,
    /// How the run stream ended.
    outcome: String,
    /// The state the thread ended in; empty when it was never read.
    state: String,
    /// The words of every assistant message of the thread, joined.
    said: String,
    /// The events of the thread, a JSON array.
    events: String,
}

impl Stack {
    fn of(env: &Env, root: &Path) -> Result<Self> {
        let port =
            |name: &str, default: &str| format!("http://127.0.0.1:{}", env.or(name, default));
        let base = env.url("BASE_URL", &port("EDGE_PORT", "8080"));
        let header = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let dir = |name: &str, default: &str| {
            env.get(name)
                .map_or_else(|| root.join(default), PathBuf::from)
        };
        Ok(Self {
            rpc: Rpc::new(env, &base, header)?,
            model: env.url("MOCK_MODEL_URL", &port("MOCK_MODEL_PORT", "8094")),
            search: env.url("MOCK_MCP_SEARCH_URL", &port("MOCK_MCP_SEARCH_PORT", "8096")),
            chat_dir: dir("CHAT_AGENT_DIR", "dev/agents/chat/agent"),
            researcher_dir: dir("RESEARCHER_AGENT_DIR", "dev/agents/researcher/agent"),
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }

    /// One new thread for the agent whose first message is `text`, once it has stopped; `None` when
    /// the run was not accepted (said).
    fn say(&self, sheet: &mut Sheet, agent: &str, text: &str) -> Result<Option<Talk>> {
        let thread = uuid()?;
        sheet.say(format!("thread {thread} ({agent}): {text}"));
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        let reply = self.post(agent, &thread, text)?;
        if !reply.ok() {
            sheet.bad(&format!(
                "runAgent {agent} answered HTTP {}: {} {}",
                reply.status,
                head(&reply.error, 300),
                head(&reply.body, 300)
            ));
            return Ok(None);
        }
        let outcome = outcome(&events_of(&reply.body)?)?;
        let state = wait_stopped(&self.rpc, &thread, 2 * SECOND, deadline)?;
        let events = self.rpc.log_of(&thread)?;
        let said = said_logged(&events)?;
        sheet.say(format!("the {agent} said: {}", or_none(&said, "<nothing>")));
        Ok(Some(Talk {
            thread,
            outcome,
            state,
            said,
            events,
        }))
    }

    fn post(&self, agent: &str, thread: &str, text: &str) -> Result<Reply> {
        self.rpc.frames(
            "runAgent",
            &[
                Arg::Text("agentId", agent),
                Arg::Json("body", &message_input(thread, text, "{}")?),
            ],
            Some(self.timeout),
        )
    }

    /// The export of the thread once its log holds `count` events of `kind`, or `TIMEOUT` seconds
    /// have passed.
    fn wait_for_events(&self, thread: &str, kind: &str, count: u64) -> Result<String> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        loop {
            let export = self.rpc.export_or(thread, NO_LOG)?;
            let seen = with(
                &export,
                &[("k", kind)],
                "[.events[] | select(.kind == $k)] | length",
            )?;
            if seen.parse::<u64>().unwrap_or(0) >= count || Instant::now() >= deadline {
                return Ok(export);
            }
            std::thread::sleep(SECOND);
        }
    }

    /// Waits until the thread's `childOf.state` is `want`; the last one it saw.
    fn wait_child_state(&self, thread: &str, want: &str) -> Result<String> {
        let state = |reply: &Reply| jqr(".childOf.state // empty", &reply.body);
        let limit = wait::Limit::Until(Instant::now() + Duration::from_secs(self.timeout));
        let (_, reply) = wait::for_thread(&self.rpc, thread, SECOND, limit, |reply| {
            Ok(state(reply)? == want)
        })?;
        state(&reply)
    }

    /// How many threads of the person's list are children of the parent. The list is shared with
    /// every other thread of the person, so the page is large.
    fn rail_children(&self, parent: &str) -> Result<String> {
        let page = self.rpc.call(
            "listThreads",
            &[Arg::Text("order", "rail"), Arg::Json("limit", "100")],
        )?;
        let (ok, count) = jq(
            &[
                "-r",
                "--arg",
                "p",
                parent,
                "[.[] | select(.childOf.threadId == $p)] | length",
            ],
            &page.body,
        )?;
        Ok(if ok { count } else { "?".into() })
    }
}

/// The run ended with RUN_FINISHED (success) and the thread `done`; `why_done` follows the words of
/// the second.
fn ended_well(
    sheet: &mut Sheet,
    who: &str,
    talk: &Talk,
    after: &str,
    why_done: &str,
) -> Result<()> {
    sheet.check(
        talk.outcome == "success",
        &format!("{who}: the run stream ended with RUN_FINISHED (success)"),
        &format!(
            "{who}: the run stream ended with '{}', want RUN_FINISHED (success)",
            or_none(&talk.outcome, "no terminal event")
        ),
    );
    sheet.check(
        talk.state == "done",
        &format!("{who}: the thread ended done{why_done}"),
        &format!(
            "{who}: the thread ended '{}'{after}, want done",
            or_none(&talk.state, "unknown")
        ),
    );
    if talk.state != "done" {
        why(sheet, &talk.events)?;
    }
    Ok(())
}

/// The name and the summary of an agent folder's instructions; exit 1 when it has none.
fn persona_of(sheet: &mut Sheet, dir: &Path) -> Result<(String, String)> {
    let instructions = dir.join("instructions.md");
    let Ok(text) = std::fs::read_to_string(&instructions) else {
        sheet.bad(&format!(
            "{} does not exist (the folder that holds instructions.md)",
            instructions.display()
        ));
        return Err(Stop(1).into());
    };
    let (name, summary) = persona(&text);
    if name.is_empty() || summary.is_empty() {
        sheet.bad(&format!(
            "{} has no 'display_name:' var or no 'In one sentence: <summary>.' line",
            instructions.display()
        ));
        return Err(Stop(1).into());
    }
    Ok((name, summary))
}

/// Whether `text` holds each of `parts`, one after the other.
fn in_order(text: &str, parts: &[&str]) -> bool {
    let mut rest = text;
    parts.iter().all(|part| match rest.split_once(part) {
        Some((_, after)) => {
            rest = after;
            true
        }
        None => false,
    })
}

/// The names of the tools the first of `requests` offered, space separated.
fn offered(requests: &str) -> Result<String> {
    jqr(
        r#"[.[0].tools // [] | .[].function.name] | join(" ")"#,
        requests,
    )
}

fn offers(offered: &str, tool: &str) -> bool {
    offered.split(' ').any(|name| name == tool)
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let stack = Stack::of(env, root)?;
    if !listed(&stack, sheet)? {
        return Ok(());
    }
    empty_journal(sheet, &stack.model)?;
    empty_search_journal(sheet, &stack.search)?;
    let went_on = the_chat(&stack, sheet)?
        && the_researcher(&stack, sheet)?
        && a_plan(&stack, sheet)?
        && a_session(&stack, sheet)?
        && person::drives_a_session(&stack, sheet)?
        && adam(&stack, sheet)?;
    if went_on {
        all_matched(sheet, "mock-model", &stack.model)?;
    }
    Ok(())
}

fn listed(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let agents = stack.rpc.call("listAgents", &[])?;
    if !agents.ok() {
        sheet.bad(&format!(
            "listAgents: {} {}",
            head(&agents.error, 300),
            agents.body
        ));
        return Ok(false);
    }
    let first = jqr(r#"[.[].id] | .[0:3] | join(" ")"#, &agents.body)?;
    if first != "adam chat researcher" {
        sheet.bad(&format!(
            "listAgents starts with '{first}', want 'adam chat researcher' (all: {})",
            jq(&["-c", "[.[].id]"], &agents.body)?.1
        ));
        return Ok(false);
    }
    sheet.ok("listAgents starts with adam chat researcher (Adam, the coder, is the default)");
    for agent in ["chat", "researcher"] {
        let description = with(
            &agents.body,
            &[("a", agent)],
            ".[] | select(.id == $a) | .description // empty",
        )?;
        sheet.check(
            !description.is_empty(),
            &format!("{agent}'s card was read: \"{description}\""),
            &format!("{agent} has no description in listAgents: its card could not be read (is the {agent} service healthy? docker compose --profile app logs {agent})"),
        );
    }
    Ok(true)
}

fn the_chat(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let (name, summary) = persona_of(sheet, &stack.chat_dir)?;
    sheet.say(format!(
        "persona of {}: {name}, \"{summary}\"",
        stack.chat_dir.display()
    ));
    let Some(talk) = stack.say(sheet, "chat", "hi")? else {
        return Ok(false);
    };
    let after = format!(" (after at most {}s)", stack.timeout);
    ended_well(
        sheet,
        "chat",
        &talk,
        &after,
        " (a chat answers, it does not wait)",
    )?;
    sheet.check(
        talk.said.contains(&format!("I'm {name}")),
        &format!("chat: it says its name: I'm {name}"),
        &format!("chat: the answer does not say \"I'm {name}\""),
    );
    sheet.check(
        talk.said.contains(&summary),
        &format!("chat: it says what it does: {summary}"),
        &format!("chat: the answer does not say what it does (\"{summary}\")"),
    );
    sheet.check(
        !talk.said.contains("Repositor") && !talk.said.contains("repositor"),
        "chat: no repository talk",
        "chat: the answer talks about a repository (that is the coder's greeting, not a chat's)",
    );
    let artifacts = jqr(
        r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact") | .content.name] | join(" ")"#,
        &talk.events,
    )?;
    sheet.check(
        artifacts.is_empty(),
        "chat: no tool ran: no artifact",
        &format!("chat: a greeting produced artifacts: {artifacts}"),
    );

    let requests = asked(&stack.model, "mock-persona")?;
    let prompt = jqr(".[0].messages[0].content // empty", &requests)?;
    sheet.check(
        in_order(
            &prompt,
            &[
                &format!("Your name is {name}."),
                &format!("In one sentence: {summary}"),
            ],
        ),
        "chat: the model's system prompt is the folder's instructions (its two persona lines)",
        &format!("chat: mock-model saw no mock-persona request whose system prompt holds \"Your name is {name}.\" and the one-sentence line (is the folder mounted at /etc/adam/agent the one in CHAT_AGENT_DIR?)"),
    );
    // A chat has no tool of the coder and no search of its own: what a model is offered is what the
    // folder and the binary give.
    let offered = offered(&requests)?;
    let shown = or_none(&offered, "none");
    let unwanted = [
        "prepare_workspace",
        "run_checks",
        "commit_and_push",
        "open_pull_request",
        "search__web_search",
    ];
    sheet.check(
        !unwanted.iter().any(|tool| offers(&offered, tool)),
        &format!("chat: the model was offered no code tool and no search (tools: {shown})"),
        &format!("chat: the model was offered a tool the chat must not have: {offered}"),
    );
    // ...but it has three helpers, the sub-agents of its folder (agent/subagents/, ADR 0050). No
    // tool is named after a subagent: the section *Child sessions* that adam appends to its prompt
    // names the helpers it may start, each in backticks.
    sheet.check(
        offers(&offered, "subagent_start"),
        "chat: the model was offered subagent_start, which starts its helpers",
        &format!("chat: the model was not offered subagent_start (tools: {shown}; is the folder's subagents/ mounted and valid?)"),
    );
    let helpers = prompt
        .lines()
        .find(|line| line.contains("The helpers you can start a session on:"))
        .unwrap_or_default();
    for helper in ["researcher", "writer", "planner"] {
        sheet.check(
            helpers.contains(&format!("`{helper}`")),
            &format!("chat: the model was offered its helper {helper} (the prompt's Child sessions section names it)"),
            &format!("chat: the model was not offered its helper {helper} (helpers line: '{}'; is the folder's subagents/ mounted and valid?)", or_none(helpers, "none")),
        );
    }
    // The thread's own tool: the orchestrator lists it in the grant of every message and adam-agent
    // offers it to the model. The mock model does not call it: its reply is the answer.
    sheet.check(
        offers(&offered, "turn_output"),
        "chat: the model was offered turn_output, the thread's tool for the answer",
        &format!("chat: the model was not offered turn_output (tools: {shown}; did the grant of the thread's tools reach the chat?)"),
    );
    Ok(true)
}

fn the_researcher(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let (name, _) = persona_of(sheet, &stack.researcher_dir)?;
    let question = "Who won the football world cup in 2014?";
    let Some(talk) = stack.say(sheet, "researcher", question)? else {
        return Ok(false);
    };
    let after = format!(" (after at most {}s)", stack.timeout);
    ended_well(sheet, "researcher", &talk, &after, "")?;
    sheet.check(
        talk.said.contains(LINK),
        "researcher: the answer cites a source of the mock web search",
        &format!("researcher: the answer cites no link of {LINK}"),
    );
    let calls = fetch(&format!("{}/__journal", stack.search))?;
    let count = jq_or(".calls | length", &calls, "?")?;
    let (read, shown) = jq(&["-c", ".calls"], &calls)?;
    sheet.check(
        count == "1",
        "researcher: mock-mcp-search got exactly one call",
        &format!(
            "researcher: mock-mcp-search got {count} calls, want exactly one ({})",
            if read { &shown } else { &calls }
        ),
    );
    let tool = jqr(".calls[0].tool // empty", &calls)?;
    let query = jqr(".calls[0].arguments.query // empty", &calls)?;
    sheet.check(
        tool == "web_search" && !query.is_empty(),
        &format!("researcher: the call was web_search with the query \"{query}\""),
        &format!(
            "researcher: the call was '{}' with the query '{query}', want web_search and a non-empty query",
            or_none(&tool, "none")
        ),
    );
    sheet.check(
        query.contains("football"),
        "researcher: the query holds the person's words",
        &format!("researcher: the query \"{query}\" does not hold the person's words (football)"),
    );
    let requests = asked(&stack.model, "mock-researcher")?;
    let turns = jqr("length", &requests)?;
    sheet.check(
        turns == "2",
        "researcher: two model requests, the call and then the answer",
        &format!("researcher: {turns} model requests, want 2 (the tool call, then the answer)"),
    );
    let offered = offered(&requests)?;
    sheet.check(
        offers(&offered, "search__web_search"),
        &format!("researcher: the model was offered search__web_search, the tool of its mcp.json (tools: {offered})"),
        &format!("researcher: the model was offered '{}', want search__web_search (is mock-mcp-search up, and MCP_ALLOW_INSECURE set?)", or_none(&offered, "no tool")),
    );
    sheet.check(
        offers(&offered, "turn_output"),
        "researcher: the model was offered turn_output, the thread's tool for the answer",
        &format!(
            "researcher: the model was not offered turn_output (tools: {})",
            or_none(&offered, "none")
        ),
    );
    let prompt = jqr(".[0].messages[0].content // empty", &requests)?;
    sheet.check(
        prompt.contains(&format!("Your name is {name}.")),
        "researcher: the model's system prompt is the folder's instructions",
        &format!("researcher: the system prompt does not hold \"Your name is {name}.\" (is the folder mounted at /etc/adam/agent the one in RESEARCHER_AGENT_DIR?)"),
    );
    let result = jqr(
        r#"[.[1].messages // [] | .[] | select(.role == "tool") | .content] | last // empty"#,
        &requests,
    )?;
    sheet.check(
        result.contains(LINK),
        "researcher: the results of the search went back to the model",
        &format!(
            "researcher: the second model request holds no search result (tool message: '{}')",
            or_none(&result, "none")
        ),
    );
    the_step(sheet, &talk.events)?;
    Ok(true)
}

/// Each `vymalo.step` snapshot of a thread's events; a program goes on from it.
const STEPS: &str =
    r#"def steps: .[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.step"); "#;

/// The researcher's call as a step (steps/v1). The replay holds one snapshot per report of the step,
/// the start first and the end last. The mock search server gives `Web search` as the title of its
/// one tool, so that is the label; without a title it would be `search__web_search`.
fn the_step(sheet: &mut Sheet, events: &str) -> Result<()> {
    let (ok, steps) = jq(
        &[
            "-c",
            &format!(
                r#"{STEPS}[steps | select(.content.kind == "tool" and .content.label == "Web search")]"#
            ),
        ],
        events,
    )?;
    let steps = if ok { steps } else { "[]".into() };
    let count = jq_or("map(.content.id) | unique | length", &steps, "0")?;
    if count == "1" {
        sheet.ok("researcher: the call is one step, labelled with the tool's title: Web search");
    } else {
        let seen = jqr(
            &format!(
                r#"{STEPS}[steps | select(.content.kind == "tool") | .content.label] | unique | join(" ")"#
            ),
            events,
        )?;
        sheet.bad(&format!(
            "researcher: {count} tool steps labelled 'Web search', want exactly one (tool steps seen: {}; is the label the MCP tool's title?)",
            or_none(&seen, "none")
        ));
    }
    let state = jqr("last | .content.state // empty", &steps)?;
    sheet.check(
        state == "completed",
        "researcher: the step ended completed",
        &format!(
            "researcher: the Web search step ended '{}', want completed",
            or_none(&state, "none")
        ),
    );
    let query = jqr("first | .content.input.query // empty", &steps)?;
    sheet.check(
        query.contains("football"),
        &format!("researcher: the step's start carries the call's input, the query \"{query}\""),
        &format!("researcher: the step's start carries no input with the person's words (input.query: '{}'; steps/v1 input, adam-rs d56dd94)", or_none(&query, "none")),
    );
    let output = jqr("last | .content.output.text // empty", &steps)?;
    let error = jqr("last | .content.output.error // false", &steps)?;
    if !output.contains(LINK) {
        sheet.bad(&format!("researcher: the step's end carries no output with a link of the mock web search (output.text: '{}'; steps/v1 output, adam-rs d56dd94)", or_none(&output, "none")));
    } else {
        sheet.check(
            error == "false",
            "researcher: the step's end carries the output, the links of the mock web search (not an error)",
            &format!("researcher: the step's output is marked as an error: {output}"),
        );
    }
    Ok(())
}

/// A sub-agent started by the chat: the script `[mock:plan]` of `mock-persona` calls
/// `subagent_start` with `wait: true`, the helper's run is answered with a one-line plan, its report
/// is the call's result, and the chat shows it and waits for the person.
fn a_plan(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let text = "Help me organise a team offsite. [mock:plan]";
    let Some(talk) = stack.say(sheet, "chat", text)? else {
        return Ok(false);
    };
    ended_well(sheet, "chat, planner", &talk, "", "")?;
    sheet.check(
        in_order(
            &talk.said,
            &[
                "Goal: Organise a team offsite for twelve people",
                "Questions: Which dates work and what is the budget?",
                "say go",
            ],
        ),
        "chat, planner: the answer shows the helper's goal and questions and waits for the person",
        "chat, planner: the answer does not show the planner's goal and questions and ask the person to say go",
    );
    let count = jq_or(
        &format!(
            r#"{STEPS}[steps | select(.content.kind == "subagent" and ((.content.label // "") + " " + (.content.id // "") + " " + (.content.input.agent // "") | test("planner"; "i"))) | .content.id] | unique | length"#
        ),
        &talk.events,
        "0",
    )?;
    if count == "1" {
        sheet.ok("chat, planner: the call of the helper is one sub-agent step");
    } else {
        let seen = jqr(
            &format!(
                r#"{STEPS}[steps | "\(.content.kind):\(.content.label)"] | unique | join(" | ")"#
            ),
            &talk.events,
        )?;
        sheet.bad(&format!(
            "chat, planner: {} sub-agent steps name the planner, want one (steps seen: {})",
            or_none(&count, "0"),
            or_none(&seen, "none")
        ));
    }
    let requests = asked(&stack.model, "mock-persona")?;
    let child = jqr(
        r#"[.[] | select(.messages[0].content // "" | startswith("You are the planner")) | .messages[-1].content] | first // empty"#,
        &requests,
    )?;
    sheet.check(
        child.starts_with("[mock:plan-sub] "),
        "chat, planner: the helper ran as a run of its own, with its own prompt and the chat's message",
        &format!("chat, planner: no model request had the planner's system prompt and the chat's message last (seen: '{}')", or_none(&child, "none")),
    );
    // The result of `subagent_start` with `wait` is the round's report: a header line naming the
    // session and the helper, `report: done`, then the helper's answer.
    let report = jqr(
        r#"[.[] | select(.messages[0].content // "" | startswith("Your name is")) | select(.messages[-1].role == "tool") | .messages[-1].content] | last // empty"#,
        &requests,
    )?;
    sheet.check(
        in_order(&report, &["(planner, ", "report: done", "Goal: "]),
        "chat, planner: the helper's result went back to the chat's model, as the round's report",
        &format!("chat, planner: the chat's last request holds no tool result with the plan (tool message: '{}')", or_none(&report, "none")),
    );
    Ok(true)
}

/// The child thread of the kept-open session, and how the parent names it.
struct Session {
    parent: String,
    child: String,
    id: String,
}

/// The planner as a kept-open session: the round runs as a job of a child thread, adam reads its
/// report back into the chat's turn, and the chat answers once it has it.
fn a_session(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    sheet.say("== the chat's planner as a kept-open session");
    let text = "Organise a team offsite. [mock:plan-session]";
    let Some(talk) = stack.say(sheet, "chat", text)? else {
        return Ok(false);
    };
    ended_well(sheet, "chat, plan session", &talk, "", "")?;
    sheet.check(
        talk.said.contains("its plan is ready"),
        "chat, plan session: the answer says the plan is ready, the words of the turn the round's report reached",
        &format!("chat, plan session: the answer does not say the plan is ready (said: {})", or_none(&talk.said, "<nothing>")),
    );
    sheet.check(
        talk.said.contains("stays open"),
        "chat, plan session: the answer says the session stays open, so the person may send it more",
        "chat, plan session: the answer does not say the session stays open",
    );
    let parent = talk.thread;
    let log = stack.wait_for_events(&parent, "child_session_reported", 1)?;
    let opened = |member: &str| {
        jqr(
            &format!(
                r#"[.events[] | select(.kind == "child_session_opened") | .data.{member}] | first // """#
            ),
            &log,
        )
    };
    let session = Session {
        child: opened("thread")?,
        id: opened("session")?,
        parent,
    };
    let sessions = jq(
        &[
            "-c",
            r#"[.events[] | select(.kind | test("child_session"))]"#,
        ],
        &log,
    )?
    .1;
    sheet.check(
        !session.child.is_empty(),
        "chat, plan session: the parent names the child thread of the session",
        &format!("chat, plan session: the parent names no child thread ({sessions})"),
    );
    if session.child.is_empty() {
        // Every check below would fail on an empty id, after a minute of waits.
        return Ok(false);
    }
    round_one(stack, sheet, &session, &log)?;
    round_two(stack, sheet, &session)?;
    the_close(stack, sheet, &session)?;
    Ok(true)
}

fn round_one(stack: &Stack, sheet: &mut Sheet, session: &Session, log: &str) -> Result<()> {
    let read = |program: &str| jqr(program, log);
    sheet.expect(
        "chat, plan session: the parent's log opened the session once, the helper planner, kept open, round 1",
        &read(r#"[.events[] | select(.kind == "child_session_opened")] | "\(length) \(.[0].data.agent) \(.[0].data.keepOpen) \(.[0].data.round)""#)?,
        "1 planner true 1",
    );
    // The positive case is not asserted: a session the orchestrator first learns from the parent
    // task's sessions object legitimately has no `by` (only the events carry it). What this can say
    // is that nobody claims the person started it.
    sheet.expect(
        "chat, plan session: no child_session_opened says the person started it (the chat's model did)",
        &read(r#"[.events[] | select(.kind == "child_session_opened" and .data.by == "person")] | length"#)?,
        "0",
    );
    // The round is a job of the child thread, never of the parent, whose conversation carries the
    // report instead (adam appends the read to the chat's turn).
    sheet.expect(
        "chat, plan session: the parent's own log holds no job_started (the round ran in the child and the report came into the chat's turn)",
        &read(r#"[.events[] | select(.kind == "job_started")] | length"#)?,
        "0",
    );
    sheet.expect(
        "chat, plan session: the first report the parent's log holds is round 1, done",
        &read(r#"[.events[] | select(.kind == "child_session_reported")] | first | "\(.data.round) \(.data.report)""#)?,
        "1 done",
    );
    // The prompt of the first round is not a turn of the parent (child-sessions-v1.md, section 4);
    // the step of `subagent_start` carries it as the call's input, as for any tool step.
    sheet.expect(
        "chat, plan session: the session's first prompt is in no message of the parent's conversation",
        &read(r#"[.events[] | select(.kind == "user_message" or .kind == "agent_message") | tostring] | join(" ") | contains("[mock:plan-session-r1]")"#)?,
        "false",
    );
    sheet.expect(
        "chat, plan session: the person's list has exactly one child of the parent after round 1",
        &stack.rail_children(&session.parent)?,
        "1",
    );
    Ok(())
}

/// The person sends the kept-open session a second round.
fn round_two(stack: &Stack, sheet: &mut Sheet, session: &Session) -> Result<()> {
    let child = session.child.as_str();
    let text = "Book the venue. [mock:plan-session-r2]";
    let sent = stack.post("chat", child, text)?;
    sheet.expect(
        "chat, plan session: the person's message to the child thread (round 2) answers 200",
        if sent.ok() { "200" } else { "refused" },
        "200",
    );
    // Round 2 first: the child is `done` as soon as round 1 ends, so the state alone would pass
    // before the person's round exists.
    let log = stack.wait_for_events(child, "job_started", 2)?;
    sheet.expect(
        "chat, plan session: the child thread ends done again (round 2 ended)",
        &wait_state(&stack.rpc, child, SECOND, stack.timeout)?,
        "done",
    );
    let read = |program: &str| jqr(program, &log);
    // ADR 0072 decision 3: the round the agent starts is an observed job of the child thread and
    // carries its round; a round the person starts there is an ordinary job, with none.
    sheet.expect(
        "chat, plan session: the child's log holds two jobs, the first the round the agent started (job 1, round 1, by the agent)",
        &read(r#"[.events[] | select(.kind == "job_started") | "\(.data.job):\(.data.round.number // "-"):\(.data.round.by // "-")"] | join(",")"#)?,
        "1:1:agent,2:-:-",
    );
    sheet.expect(
        "chat, plan session: the child's log holds exactly one user message, the person's round-2 text",
        &read(r#"[.events[] | select(.kind == "user_message")] | "\(length) \(.[0].data.text // "")""#)?,
        &format!("1 {text}"),
    );
    sheet.expect(
        "chat, plan session: the round-two script's words are the child's answer, and the first round's prompt is nowhere in its log",
        &read(r#"[(tostring | contains("[mock:plan-session-r1]")), ([.events[] | select(.kind == "agent_message") | .data.text // "" | select(contains("Round two:"))] | length)] | join(" ")"#)?,
        "false 1",
    );
    let parent = stack.rpc.export_or(&session.parent, NO_LOG)?;
    sheet.expect(
        "chat, plan session: the parent's log holds the report of round 2 too, once it ended",
        &jqr(
            r#"[.events[] | select(.kind == "child_session_reported") | "\(.data.round):\(.data.report)"] | join(",")"#,
            &parent,
        )?,
        "1:done,2:done",
    );
    sheet.expect(
        "chat, plan session: the person's list still has exactly one child of the parent, not one per round",
        &stack.rail_children(&session.parent)?,
        "1",
    );
    Ok(())
}

/// The person closes the session.
fn the_close(stack: &Stack, sheet: &mut Sheet, session: &Session) -> Result<()> {
    let child = session.child.as_str();
    let ids = [("c", child), ("s", session.id.as_str())];
    sheet.expect(
        "chat, plan session: closeChildSession answers 200 (the route answered 202)",
        &stack.rpc.status(
            "closeChildSession",
            &[
                Arg::Text("threadId", child),
                Arg::Json("body", r#"{"cancel":false}"#),
            ],
        )?,
        "200",
    );
    sheet.expect(
        "chat, plan session: the session ends closed",
        &stack.wait_child_state(child, "closed")?,
        "closed",
    );
    let refused = stack.post("chat", child, "Anything else?")?;
    sheet.expect(
        "chat, plan session: a message to the closed session is refused, session_closed",
        &format!(
            "{} {}",
            if refused.ok() { "200" } else { "refused" },
            error_code(&refused.body)?
        ),
        "refused session_closed",
    );
    // The child's state and the parent's event are two commits, the child's first: the event is
    // waited for, not read once.
    let log = stack.wait_for_events(&session.parent, "child_session_closed", 1)?;
    sheet.expect(
        "chat, plan session: the parent's log holds child_session_closed once, naming that child thread and session",
        &with(
            &log,
            &ids,
            r#"[.events[] | select(.kind == "child_session_closed" and .data.thread == $c and .data.session == $s)] | length"#,
        )?,
        "1",
    );
    let view = stack
        .rpc
        .call("getThread", &[Arg::Text("threadId", child)])?;
    let view = if view.ok() { view.body } else { "{}".into() };
    sheet.expect(
        "chat, plan session: childOf says the helper planner, kept open, closed, nested under the parent",
        &format!(
            "{} {}",
            jqr(r#".childOf | "\(.agent) \(.keepOpen) \(.state)""#, &view)?,
            jqr(".nestedUnder", &view)?
        ),
        &format!("planner true closed {}", session.parent),
    );
    sheet.expect(
        "chat, plan session: the person's list still has exactly one child of the parent after the close",
        &stack.rail_children(&session.parent)?,
        "1",
    );
    sheet.expect(
        "chat, plan session: the parent's stream has a vymalo.session card of that session, naming the child thread and the helper planner",
        &with(
            &stack.rpc.log_of(&session.parent)?,
            &ids,
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.session" and .content.threadId == $c and .content.session == $s) | .content.agent] | unique | join(",")"#,
        )?,
        "planner",
    );
    sheet.expect(
        "chat, plan session: the child's own card (session-self) ends closed, close asked, kept open",
        &jqr(
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .messageId == "session-self")] | last | .content | "\(.state) \(.closeAsked) \(.keepOpen) \(.agent)""#,
            &stack.rpc.log_of(child)?,
        )?,
        "closed true true planner",
    );
    Ok(())
}

/// Adam, the coder, for contrast. The name it SAYS is its folder's (dev/coder/agent, vendored); the
/// name the orchestrator LISTS is the agents file's, also Adam.
fn adam(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let Some(talk) = stack.say(sheet, "adam", "hi")? else {
        return Ok(false);
    };
    let blocked = talk.state == "blocked";
    sheet.check(
        blocked,
        "adam: the thread ended blocked (it asks what it can help with, where the chat answered)",
        &format!(
            "adam: the thread ended '{}', want blocked",
            or_none(&talk.state, "unknown")
        ),
    );
    if !blocked {
        why(sheet, &talk.events)?;
    }
    sheet.check(
        talk.said.contains("I'm Adam"),
        "adam: it says its name, the one of its folder: I'm Adam",
        "adam: the answer does not say \"I'm Adam\" (the name in the vendored folder)",
    );
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("MOCK_MODEL_URL", base),
            ("MOCK_MCP_SEARCH_URL", base),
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
                r#"[{"id":"adam"},{"id":"chat","description":"c"},{"id":"researcher"}]"#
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
            "FAIL researcher has no description in listAgents",
            "ok   chat: the run stream ended with RUN_FINISHED (success)",
            "FAIL chat: the thread ended 'failed'",
            "FAIL chat, plan session: the parent names no child thread",
            "agents e2e FAILED",
        ] {
            assert!(
                sheet.lines.iter().any(|l| l.starts_with(line)),
                "{line}: {:?}",
                sheet.lines
            );
        }
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 1);
        assert!(started.elapsed() < Duration::from_secs(10));
        Ok(())
    }

    #[test]
    fn the_parts_are_looked_for_one_after_the_other() {
        assert!(in_order("a b c", &["a", "c"]));
        assert!(!in_order("a b c", &["c", "a"]));
    }
}
