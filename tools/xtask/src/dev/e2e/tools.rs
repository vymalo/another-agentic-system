//! The tools a person attaches to a conversation (ADR 0024, MVP slice 8): a web search is attached to
//! a chat, the chat's model calls it through the thread's own endpoint, the call is one step with the
//! server's icon, and a detach takes the tool away from the next message. The agent is `chat`
//! (adam-agent, a folder, on the scripted `mock-model`), the server is `websearch` of the
//! `toolServers` of dev/orchestrator.yaml, which is `mock-mcp-search`; nothing here talks to either
//! but through the orchestrator and the edge, except to read what the search was sent.
//!
//! `cargo xtask dev e2e tools` needs the `app` profile (`docker compose --profile app up -d --build
//! --wait`). The model of `chat` is `mock-persona` (dev/wiremock/model): a message with
//! `[mock:websearch]` selects the script, which calls `websearch__web_search` (`<server>__<tool>`)
//! when the agent offers it, answers from its result, and answers "No web search attached" when it is
//! not offered or its call is refused. Since adam-rs ADR 0097 decision 4 the tools array of a run is
//! fixed at its first call and carried by the runs that continue it, so a detached tool stays in the
//! array and adam refuses its call; on Chat Completions nothing in the request says so.
//!
//! The checks:
//! * listToolServers lists `websearch` with its name, its `data:` icon (the one of
//!   dev/orchestrator.yaml) and the agents it is offered for, and nothing that is the orchestrator's
//!   alone: no URL, header, credential, allow-list or timeout;
//! * the capabilities of `chat` list thread-tools/v1 and those of `mock-coder` have no thread-tools
//!   key; a run that attaches `websearch` to `mock-coder` is refused and creates no thread;
//! * RUN 1, a thread created with `forwardedProps["vymalo.tools"] = ["websearch"]`: it ends `done`
//!   with the server attached, the answer cites the first link of the mock search, and the model was
//!   offered the tool and got the result back;
//! * the export has one `tools_attached` and EXACTLY ONE tool step: two `agent_step` events of one id,
//!   running then completed, with the icon `mcp-server:websearch`, the label, the query and the
//!   output; the frames say the same (the `vymalo.tools` card and one `vymalo.step`);
//! * the search was called exactly once, with that query, the configured bearer and the configured
//!   header `X-Search-Tenant`;
//! * no secret value is in the export, the frames, the thread, the list or what the model was sent;
//! * DETACH, `putThreadTools` with an empty list: one `tools_detached`, nothing attached;
//! * RUN 2 on the same thread: `done` again, "No web search attached"; the call is refused before the
//!   server, which got no second call, and the call's step is an error.
//!
//! It EMPTIES the journals of `mock-model` and `mock-mcp-search` first, so run it on a stack you are
//! not in the middle of another scenario on. Variables (defaults match compose.yaml on one machine):
//! `BASE_URL`, `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com), `MOCK_MODEL_URL`,
//! `MOCK_MODEL_PORT` (8094), `MOCK_MCP_SEARCH_URL`, `MOCK_MCP_SEARCH_PORT` (8096), `WEBSEARCH_TOKEN`
//! and `WEBSEARCH_TENANT` (the bearer and the header value the configuration sets; secrets),
//! `ORCH_CONFIG` (dev/orchestrator.yaml, where the icon is read), `TIMEOUT` (120, the seconds to wait
//! for a thread to stop), `RPC_TIMEOUT` (60).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::rpc::{Arg, Rpc};
use super::scene::{
    capabilities, give_up, held, mock, not_answered, outcome, person, show, show_or, stop, verdict,
    wait_for,
};
use super::windows::{persona_requests, unmatched};
use super::{
    Env, Sheet, empty_journal, fetch, head, jq, jq_or, jqr, require_agents, require_tools,
    run_message, uuid,
};

const TOOLS_URI: &str = "https://agents.vymalo.com/a2a/extensions/thread-tools/v1";
pub(super) const LINK: &str = "https://example.org/mock-search/world-cup-2014";
const NO_EVENTS: &str = r#"{"events":[]}"#;
/// Every tool step of an export, in order. The loader `load__group__mine` is a tool of the agent's
/// own (a lean agent loads the attached tools through it first): its step is not the relayed call.
const STEPS: &str = r#"[.events[] | select(.kind == "agent_step" and .data.kind == "tool" and ((.data.label // "") | test("load"; "i") | not))]"#;
/// The same steps, in the frames.
pub(super) const FRAME_STEPS: &str = r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.step" and .content.kind == "tool" and ((.content.label // "") | test("load"; "i") | not))]"#;

struct Config {
    rpc: Rpc,
    model: String,
    search: String,
    bearer: String,
    tenant: String,
    orchestrator: PathBuf,
    timeout: u64,
}

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    verdict(sheet, body, "tools e2e")
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let config = Config {
        rpc: person(env, &env.or("AUTH_EMAIL", "dev@example.com"))?,
        model: mock(env, "MOCK_MODEL_URL", "MOCK_MODEL_PORT", "8094"),
        search: mock(env, "MOCK_MCP_SEARCH_URL", "MOCK_MCP_SEARCH_PORT", "8096"),
        bearer: env.or("WEBSEARCH_TOKEN", "dev-search-token"),
        tenant: env.or("WEBSEARCH_TENANT", "dev-tenant-5c1f0a7e"),
        orchestrator: env
            .get("ORCH_CONFIG")
            .map_or_else(|| root.join("dev/orchestrator.yaml"), PathBuf::from),
        timeout: env.seconds("TIMEOUT", 120)?,
    };
    require_tools(&["curl", "jq"])?;
    require_agents(&config.rpc, &["chat", "mock-coder"])?;
    the_offer(&config, sheet)?;
    the_capabilities(&config, sheet)?;
    empty_journal(sheet, &config.model)?;
    let status = reset_calls(&config.search)?;
    sheet.check(
        status == "200",
        &format!("journal reset: {}", config.search),
        &format!("journal reset: {} answered HTTP {status}", config.search),
    );
    let thread = the_call(&config, sheet)?;
    let last_user = the_detach(&config, sheet, &thread)?;
    without_it(&config, sheet, &thread, &last_user)?;
    unmatched(sheet, &config.model)
}

/// The HTTP status of emptying the journal of `mock-mcp-search`.
pub(super) fn reset_calls(search: &str) -> Result<String> {
    let url = format!("{search}/__journal");
    let args = [
        "-s",
        "-o",
        "/dev/null",
        "-w",
        "%{http_code}",
        "--max-time",
        "30",
        "-X",
        "DELETE",
        &url,
    ];
    Ok(super::scene::curl(&args)?.1)
}

fn or_nothing<'a>(text: &'a str, nothing: &'a str) -> &'a str {
    if text.is_empty() { nothing } else { text }
}

impl Config {
    /// Neither secret of the configuration is anywhere in `text`.
    fn no_secret(&self, sheet: &mut Sheet, place: &str, text: &str) {
        let found = held(text, &[&self.bearer, &self.tenant], 8);
        sheet.check(
            found.is_empty(),
            &format!("no secret value in {place}"),
            &format!("a secret value is in {place} (starts: {})", found.join(" ")),
        );
    }

    /// How many calls the mock search journalled.
    fn calls(&self) -> Result<String> {
        let journal = fetch(&format!("{}/__journal", self.search))?;
        jqr(".calls | length", &journal)
    }
}

/// What the deployment offers.
fn the_offer(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== listToolServers");
    let servers = config.rpc.call("listToolServers", &[])?;
    if !servers.ok() {
        let what = format!(
            "listToolServers: {} {}",
            head(&servers.error, 300),
            head(&servers.body, 300)
        );
        return give_up(sheet, &what);
    }
    sheet.ok("listToolServers answered 200");
    let servers = servers.body;
    let yaml = std::fs::read_to_string(&config.orchestrator)
        .with_context(|| format!("read {}", config.orchestrator.display()))?;
    let icon = yaml
        .lines()
        .find_map(|l| l.strip_prefix("    icon:"))
        .unwrap_or_default()
        .trim_start_matches(' ');
    if !icon.starts_with("data:image/svg+xml;base64,") {
        let line = format!(
            "no `icon: data:image/svg+xml;base64,...` in {} (the toolServers entry of websearch)",
            config.orchestrator.display()
        );
        return stop(2, &line);
    }
    let websearch = r#"[.[] | select(.id == "websearch")]"#;
    let mut expect = |name: &str, program: &str, want: &str| -> Result<()> {
        let got = jqr(&format!("{websearch}{program}"), &servers)?;
        sheet.expect(name, &got, want);
        Ok(())
    };
    expect(
        "the list has one server, websearch, named Web search",
        r#" | map(.name) | join(",")"#,
        "Web search",
    )?;
    expect(
        "its icon is the data: URI of dev/orchestrator.yaml (drawn as it is, never fetched)",
        "[0].icon // empty",
        icon,
    )?;
    expect(
        "it is offered for chat, adam and its alias coder",
        r#"[0].agents // [] | join(",")"#,
        "chat,adam,coder",
    )?;
    expect(
        "it shows nothing that is the orchestrator's alone: no URL, header, bearer, allow-list or timeout",
        r#"[0] | keys - ["agents", "description", "icon", "id", "name"] | join(",")"#,
        "",
    )?;
    config.no_secret(sheet, "the list of servers", &servers);
    sheet.check(
        !servers.contains("mock-mcp-search"),
        "the list of servers does not name the server's address",
        "the list of servers names the server's address (mock-mcp-search)",
    );
    Ok(())
}

/// What an agent can do with an attached tool, before anyone sends.
fn the_capabilities(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== what an agent can do with an attached tool, before anyone sends");
    let rpc = &config.rpc;
    sheet.expect(
        "the capabilities of chat list thread-tools/v1",
        &show(
            &capabilities(rpc, "chat", "{}")?,
            &[Arg::Text("u", TOOLS_URI)],
            "(.custom // {}) | has($u)",
        )?,
        "true",
    );
    let plain = capabilities(rpc, "mock-coder", "none")?;
    sheet.expect(
        "the capabilities of the plain agent mock-coder were read (a document with its identity)",
        &jqr(r#".identity.name // "none""#, &plain)?,
        "Mock coder",
    );
    sheet.expect(
        "and have no thread-tools key (a card that does not list the extension is never told what is attached)",
        &jqr(
            r#"[(.custom // {}) | keys[] | select(contains("thread-tools"))] | length"#,
            &plain,
        )?,
        "0",
    );
    // The deployment does not offer websearch for mock-coder. A run refused before its stream opens
    // has no HTTP status of its own (the 422 of the route): it is `refused`.
    let refused = uuid()?;
    let (code, _) = run_message(
        rpc,
        "mock-coder",
        &refused,
        "hello",
        ATTACHED,
        config.timeout,
    )?;
    sheet.expect(
        "a run that attaches websearch to an agent it is not offered for is refused",
        &code,
        "refused",
    );
    sheet.expect(
        "and creates no thread",
        &rpc.status("getThread", &[Arg::Text("threadId", &refused)])?,
        "404",
    );
    Ok(())
}

const ATTACHED: &str = r#"{"vymalo.tools":["websearch"]}"#;

/// Run 1: a thread created with the search attached.
fn the_call(config: &Config, sheet: &mut Sheet) -> Result<String> {
    let thread = uuid()?;
    sheet.say(format!(
        "== run 1: thread {thread} (chat), websearch attached by the run that creates it"
    ));
    let rpc = &config.rpc;
    let (code, reply) = run_message(
        rpc,
        "chat",
        &thread,
        "[mock:websearch] Who won the football world cup in 2014?",
        ATTACHED,
        config.timeout,
    )?;
    if code != "200" {
        return not_answered(sheet, "chat", &code, &reply);
    }
    let ended = outcome(&reply.body)?;
    sheet.expect(
        "the run stream ended with RUN_FINISHED (success)",
        or_nothing(&ended, "no terminal event"),
        "success",
    );
    sheet.expect(
        "the thread ended done (a chat answers, it does not wait)",
        &wait_for(rpc, &thread, &["done", "blocked"], config.timeout)?,
        "done",
    );
    let view = rpc
        .call("getThread", &[Arg::Text("threadId", &thread)])?
        .body;
    let export = rpc.export_or(&thread, NO_EVENTS)?;
    let frames = rpc.log_of(&thread)?;
    sheet.expect(
        "the thread says it has websearch attached",
        &jqr(r#"(.tools // []) | join(",")"#, &view)?,
        "websearch",
    );
    let answer = jqr(
        r#"[.events[] | select(.kind == "agent_message" and .data.final == true) | .data.text] | last // empty"#,
        &export,
    )?;
    sheet.say(format!(
        "the chat said: {}",
        or_nothing(&answer, "<nothing>")
    ));
    sheet.check(
        answer.contains(LINK),
        "the answer cites the first link of the mock search",
        &format!("the answer does not cite {LINK} (the tool was not called, or its result did not go back to the model)"),
    );
    sheet.check(
        !answer.contains("No web search attached"),
        "the chat did not say that no web search is attached",
        "the chat says no web search is attached: the grant did not tell the agent, or the tool was not listed on the thread's endpoint",
    );
    let query = the_log(sheet, &export)?;
    the_frames(sheet, &frames)?;
    the_search(config, sheet, &query)?;
    let sent = the_model(config, sheet)?;
    sheet.say("== no secret anywhere the system keeps or says");
    config.no_secret(sheet, "the export", &export);
    config.no_secret(sheet, "the frames", &frames);
    config.no_secret(sheet, "the thread", &view);
    config.no_secret(sheet, "what the model was sent", &sent);
    Ok(thread)
}

/// The log of run 1; the query of its step.
fn the_log(sheet: &mut Sheet, export: &str) -> Result<String> {
    sheet.say("== the log of the thread (the export)");
    let steps = |program: &str| jqr(&format!("{STEPS}{program}"), export);
    sheet.expect(
        "the export is a thread export",
        &jqr(".format", export)?,
        "another-agentic-system/thread-export",
    );
    sheet.expect(
        "one tools_attached event, for websearch",
        &servers_of(export, "tools_attached")?,
        "websearch",
    );
    sheet.expect(
        "it comes from the person (the run that created the thread)",
        &jqr(
            r#"[.events[] | select(.kind == "tools_attached") | .actor.type] | join(" ")"#,
            export,
        )?,
        "user",
    );
    sheet.expect(
        "exactly one tool step (one id, two events: nothing from the agent's own report of the call)",
        &steps(r#" | [(map(.data.id) | unique | length), length] | join(" ")"#)?,
        "1 2",
    );
    sheet.expect(
        "the step runs, then completes",
        &steps(r#" | [.[] | "\(.data.phase):\(.data.state)"] | join(" ")"#)?,
        "start:running end:completed",
    );
    sheet.expect(
        "both events carry the icon mcp-server:websearch, which the screen resolves with listToolServers",
        &steps(r#" | map(.data.icon) | unique | join(" ")"#)?,
        "mcp-server:websearch",
    );
    sheet.expect(
        "the label is the server's name and the tool's: Web search · web_search",
        &steps(r#" | map(.data.label) | unique | join(" ")"#)?,
        "Web search · web_search",
    );
    let query = steps(" | first | .data.input.query // empty")?;
    sheet.check(
        query.contains("world cup"),
        &format!("the step's start carries the call's input, the query \"{query}\""),
        &format!(
            "the step's start carries no input with the query (input.query: '{}')",
            or_nothing(&query, "none")
        ),
    );
    let output = steps(" | last | .data.output.text // empty")?;
    sheet.check(
        output.contains(LINK),
        "the step's end carries the output, the links of the mock search",
        &format!(
            "the step's end carries no output with a link of the mock search (output.text: '{}')",
            or_nothing(&output, "none")
        ),
    );
    sheet.expect(
        "the step is not an error",
        &steps(" | last | .data.output.error // false")?,
        "false",
    );
    sheet.expect(
        "the tools were attached before the call (tools_attached has the lower seq)",
        &steps(r#" as $steps | ([.events[] | select(.kind == "tools_attached") | .seq] | first) as $attached | ($steps[0].seq > $attached) | tostring"#)?,
        "true",
    );
    Ok(query)
}

/// The servers of the events of one kind, a comma list for each.
fn servers_of(export: &str, kind: &str) -> Result<String> {
    show(
        export,
        &[Arg::Text("kind", kind)],
        r#"[.events[] | select(.kind == $kind) | .data.servers | join(",")] | join(" ")"#,
    )
}

fn the_frames(sheet: &mut Sheet, frames: &str) -> Result<()> {
    sheet.say("== what a live viewer reads (the frames)");
    sheet.expect(
        "a vymalo.tools card says websearch was attached",
        &jqr(CARD, frames)?,
        "websearch",
    );
    sheet.expect(
        "one tool step in the frames, with the icon, running and then completed",
        &jqr(&format!("{FRAME_STEPS}{FRAME_STEP}"), frames)?,
        "1 mcp-server:websearch running>completed",
    );
    Ok(())
}

/// The servers of the `vymalo.tools` cards of the frames.
pub(super) const CARD: &str = r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.tools") | .content.attached // [] | join(",")] | join(" ")"#;
/// How many steps, with which icons, in which states.
pub(super) const FRAME_STEP: &str = r#" | [(map(.content.id) | unique | length), (map(.content.icon) | unique | join(",")), (map(.content.state) | join(">"))] | join(" ")"#;

fn the_search(config: &Config, sheet: &mut Sheet, query: &str) -> Result<()> {
    sheet.say("== what the search was sent");
    let journal = fetch(&format!("{}/__journal", config.search))?;
    let journal = if journal.is_empty() {
        r#"{"calls":[]}"#.to_string()
    } else {
        journal
    };
    sheet.expect(
        "mock-mcp-search got exactly one call",
        &jqr(".calls | length", &journal)?,
        "1",
    );
    sheet.expect(
        "it was web_search with the query of the step",
        &jqr(r#".calls[0] | "\(.tool) \(.arguments.query)""#, &journal)?,
        &format!("web_search {query}"),
    );
    sheet.expect(
        "it carried a bearer token the mock accepts (the one the configuration sets, or a person's own, which starts with the mock's prefix; any other is a 401)",
        &jqr(".calls[0].bearer", &journal)?,
        "true",
    );
    let tenant = jqr(r#".calls[0].headers["x-search-tenant"] // empty"#, &journal)?;
    sheet.check(
        tenant == config.tenant,
        "and the header the configuration sets, X-Search-Tenant, with its value",
        &format!(
            "the header X-Search-Tenant the search was sent is '{}...', not the value the configuration sets",
            head(&tenant, 8)
        ),
    );
    Ok(())
}

/// What the model was sent in run 1.
fn the_model(config: &Config, sheet: &mut Sheet) -> Result<String> {
    sheet.say("== what the model was sent");
    let sent = persona_requests(&config.model)?;
    sheet.expect(
        "three model requests: the load of the attached tools, the call and then the answer",
        &jqr("length", &sent)?,
        "3",
    );
    let offered = jqr(
        r#"[.[1].tools // [] | .[].function.name] | join(" ")"#,
        &sent,
    )?;
    sheet.check(
        offered.split(' ').any(|t| t == "websearch__web_search"),
        &format!("the model was offered websearch__web_search, the relayed tool (tools: {offered})"),
        &format!(
            "the model was offered '{}', want websearch__web_search among them (did the grant of the thread's tools reach chat? is the server attached for it?)",
            or_nothing(&offered, "no tool")
        ),
    );
    let result = jqr(
        r#"[.[2].messages // [] | .[] | select(.role == "tool") | .content] | last // empty"#,
        &sent,
    )?;
    sheet.check(
        result.contains(LINK),
        "the results of the search went back to the model",
        &format!(
            "the second model request holds no search result (tool message: '{}')",
            or_nothing(&result, "none")
        ),
    );
    Ok(sent)
}

/// The detach; the seq of the last message before it.
fn the_detach(config: &Config, sheet: &mut Sheet, thread: &str) -> Result<String> {
    sheet.say("== detach: putThreadTools with an empty list");
    let rpc = &config.rpc;
    let put = rpc.call(
        "putThreadTools",
        &[
            Arg::Text("threadId", thread),
            Arg::Json("body", r#"{"servers":[]}"#),
        ],
    )?;
    sheet.check(
        put.ok(),
        "putThreadTools answered 200",
        &format!(
            "putThreadTools: {} {}",
            head(&put.error, 300),
            head(&put.body, 300)
        ),
    );
    let (read, servers) = jq(&["-c", ".servers"], &put.body)?;
    sheet.expect(
        "the set after the change is empty",
        if read { &servers } else { "none" },
        "[]",
    );
    let view = rpc.call("getThread", &[Arg::Text("threadId", thread)])?;
    sheet.expect(
        "the thread has none attached",
        &jqr("(.tools // []) | length", &view.body)?,
        "0",
    );
    let export = rpc.export(thread)?;
    if !export.ok() {
        return give_up(sheet, &head(&export.error, 400));
    }
    sheet.expect(
        "the log has one tools_detached event, for websearch",
        &servers_of(&export.body, "tools_detached")?,
        "websearch",
    );
    last_message(&export.body)
}

fn last_message(export: &str) -> Result<String> {
    jq_or(
        r#"[.events[] | select(.kind == "user_message") | .seq] | last"#,
        export,
        "null",
    )
}

/// Run 2: the same thread, nothing attached.
fn without_it(config: &Config, sheet: &mut Sheet, thread: &str, last_user: &str) -> Result<()> {
    sheet.say("== run 2: the same thread, with no search attached");
    let rpc = &config.rpc;
    let (code, _) = run_message(
        rpc,
        "chat",
        thread,
        "[mock:websearch] And now?",
        "{}",
        config.timeout,
    )?;
    sheet.expect("the second message is accepted", &code, "200");
    sheet.expect(
        "the thread ended done again",
        &wait_for(rpc, thread, &["done", "blocked"], config.timeout)?,
        "done",
    );
    let export = rpc.export_or(thread, NO_EVENTS)?;
    let frames = rpc.log_of(thread)?;
    let answer = show(
        &export,
        &[Arg::Json("s", last_user)],
        r#"[.events[] | select(.seq > $s and .kind == "agent_message" and .data.final == true) | .data.text] | last // empty"#,
    )?;
    sheet.say(format!(
        "the chat said: {}",
        or_nothing(&answer, "<nothing>")
    ));
    sheet.check(
        answer.starts_with("No web search attached"),
        "the answer is: No web search attached",
        r#"the answer to the second message is not "No web search attached..." (the model was still offered the tool, or the run did not answer)"#,
    );
    // adam-rs ADR 0097 decision 4: the array the run started with is carried, so the detached tool is
    // still in it, the script calls it, and adam refuses the call: two more requests.
    let sent = persona_requests(&config.model)?;
    sheet.expect(
        "the model got two more requests: the person's message, then the result of the refused call",
        &jqr(
            r#"[length, (.[3].messages[-1].role // "none"), (.[4].messages[-1].role // "none")] | join(" ")"#,
            &sent,
        )?,
        "5 user tool",
    );
    let refused = jqr(
        r#".[4].messages[-1].content // "" | if type == "string" then . else tostring end"#,
        &sent,
    )?;
    if refused.contains("mock-search") {
        sheet.bad(&format!(
            "the call after the detach got the search's results: '{}'",
            head(&refused, 300)
        ));
    } else {
        sheet.check(
            !refused.is_empty(),
            &format!(
                "the call after the detach was refused, with no result of the search: '{}'",
                head(&refused, 200)
            ),
            "the model's last request holds no result of the call after the detach",
        );
    }
    sheet.expect("the mock search got no second call", &config.calls()?, "1");
    // The seq of run 2's own message: the steps after it are run 2's.
    let since = last_message(&export)?;
    let since = [Arg::Json("s", &since)];
    let steps = show_or(
        &export,
        &since,
        &format!(
            r#"{STEPS} | [.[] | select(.seq > $s)] | group_by(.data.id) | map(last | {{id: .data.id, state: .data.state, error: (.data.output.error // false), label: .data.label}}) | tojson"#
        ),
        "",
    )?;
    sheet.expect(
        &format!("the steps of run 2: the refused call, one step, which ended as an error (steps: {steps})"),
        &jqr(
            r#"[length, (map(.error or .state == "failed") | all)] | map(tostring) | join(" ")"#,
            &steps,
        )?,
        "1 true",
    );
    sheet.expect(
        "the steps before run 2: the one call of run 1, which reached the server",
        &show(
            &export,
            &since,
            &format!("{STEPS} | [.[] | select(.seq < $s)] | map(.data.id) | unique | length"),
        )?,
        "1",
    );
    config.no_secret(sheet, "the export, at the end", &export);
    config.no_secret(sheet, "the frames, at the end", &frames);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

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
                r#"[{"id":"chat"},{"id":"mock-coder"}]"#
            } else if path.contains("runAgent") {
                "[]"
            } else {
                r#"{"state":"done"}"#
            };
            (200, body.into())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        let last = sheet.lines.last().map(String::as_str);
        assert_eq!(last, Some("tools e2e FAILED"), "{:?}", sheet.lines);
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_ends_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
        Ok(())
    }
}
