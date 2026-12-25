//! `cargo xtask dev e2e <scenario>`: the scenarios of the local stack, one module each. A scenario
//! speaks to the stack as the web does, prints one ok or FAIL line per check and ends with an exit
//! code. `cargo xtask dev e2e-all` ([`all`]) runs them.
//!
//! The assertions are `jq` programs over what the stack answered, and the calls go through `curl`.

mod account;
mod agent_schedules;
mod agents;
mod all;
mod artifact;
mod block;
mod browser;
mod browser_auth;
mod by_hand;
mod cards;
mod chat_browser;
mod child_sessions;
mod ci;
mod coder;
mod commands;
mod delete;
mod description;
mod docker;
mod folder;
mod fork;
mod gate;
mod greeting;
mod kagent;
mod locale;
mod locale_real;
mod mcp;
mod mentions;
mod notify;
mod person;
mod pick;
mod pick_real;
mod prompt_envelope;
mod prompts;
mod provisioner;
mod questions;
mod rail;
mod rbac;
mod reasoning;
mod registry;
mod rpc;
mod scene;
mod schedules;
mod search;
mod share;
mod signup;
mod split;
mod steer;
mod sub;
mod suggestions;
mod talk;
mod team;
mod team_lead;
#[cfg(test)]
mod testing;
mod tidy;
mod tier;
mod tier_real;
mod title;
mod tools;
mod usage;
mod usage_ledger;
mod user_tools;
mod user_tools_relay;
mod utility;
mod verifier;
mod verify;
mod wait;
mod windows;
mod workspace;

use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::ValueEnum;

use crate::util::{Exit, root, which};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Scenario {
    /// "hi" gets the coder's greeting, and its tokens are counted
    Greeting,
    /// The verification gate: red once, red always, and what a run may not change
    Verify,
    /// The verifier agent of the gate: findings, rework, pass
    Verifier,
    /// The CI gate: a signed report sends the agent back, then ends the job
    Ci,
    /// A model's reasoning on its way to the screen
    Reasoning,
    /// The access tier of a message, against a WireMock agent
    Tier,
    /// The access tier against the real coder
    TierReal,
    /// A linked GitHub account, and the real coder asking GitHub as that person (needs docker compose)
    Person,
    /// The suggestions after a job's final answer
    Suggestions,
    /// The interface locale of a message, against a WireMock agent
    Locale,
    /// The interface locale on a real adam agent (needs node 22)
    LocaleReal,
    /// The model and effort of a message, against a WireMock agent
    Pick,
    /// The model and reasoning level on a real adam agent
    PickReal,
    /// The coder's commands/v1: listed, expanded by the agent, never logged expanded
    Commands,
    /// The thread's title, written by the orchestrator's own model call
    Title,
    /// The thread's description, the second of those calls
    Description,
    /// A message sent while the agent works: steered into the task, or Stop & send
    Steer,
    /// The move of the owners to the identity provider's `sub` (needs docker compose and python3)
    Sub,
    /// A person's schedules, kept by the orchestrator
    Schedules,
    /// A schedule the agent keeps (schedules/v1)
    AgentSchedules,
    /// A person's prompt library, its sharing and its MCP side
    Prompts,
    /// Searching a person's own threads
    Search,
    /// The person's signed prompt on its way to the agent (needs python3)
    PromptEnvelope,
    /// Deleting an account erases the person (needs docker compose)
    Account,
    /// Who may do what: the roles of the sign-in
    Rbac,
    /// The kill switch: a blocked person's job stops, and they start nothing until the lift
    Block,
    /// The proof before a first run: the operator's hook allows, denies or fails (restarts the orchestrator)
    Signup,
    /// The coder asks a set of questions, and takes their answers
    Questions,
    /// The token usage of an agent's model calls
    Usage,
    /// A team chat: hand-offs and a checkpoint
    Team,
    /// A team lead that reads its thread
    TeamLead,
    /// A fork of a thread, and what its agent is told
    Fork,
    /// The person's own list of threads: pin, order, archive, eject
    Rail,
    /// Deleting a thread, its files and its link (needs docker)
    Delete,
    /// A push notification, from the thread to the device (needs node)
    Notify,
    /// A person's own agent, made, resumed and waited for (needs dev/compose.provisioner.yaml)
    Provisioner,
    /// The platform's agent registry: read live, down, and who sees what
    Registry,
    /// A thread shared by a revocable link, through the edge (needs docker compose)
    Share,
    /// The split roles: a worker is killed and the other one finishes (needs docker compose)
    Split,
    /// An attached tool: called once, then taken away
    Tools,
    /// What a person's agents spent in a month
    UsageLedger,
    /// The MCP servers people add themselves
    UserTools,
    /// An agent calls a person's own MCP server
    UserToolsRelay,
    /// A window opened, looked at and closed by an agent
    Windows,
    /// The coder's workspaces: a repository it creates, a second one it adds (needs git)
    Workspace,
    /// Three agents, each in its role; the chat's planner, once and as a session of the chat and of a person
    Agents,
    /// The coder makes three files, and who may read them
    Artifact,
    /// The researcher answers with cards and a graph
    Cards,
    /// The browser agent, asked by the chat and by the person (the bearer check needs docker compose)
    Browser,
    /// The web's own sign-in, DPoP (needs -f dev/compose.browser-auth.yaml and docker compose)
    BrowserAuth,
    /// The coder restarted on a copy of its folder with another name (needs docker compose)
    Folder,
    /// The chat's own sub-agent `browser` (needs -f dev/compose.chat-browser.yaml)
    ChatBrowser,
    /// A helper's session as a thread of its own, the agent's and a person's
    ChildSessions,
    /// A job started and followed over the MCP server
    Mcp,
    /// The default agent: a message becomes a pull request (needs git)
    Coder,
    /// Three agents mentioned in one message
    Mentions,
    /// A kagent agent over plain A2A (needs a kind cluster of `cluster kagent-up` and dev/compose.kagent.yaml)
    Kagent,
}

/// The variables a scenario reads, from the process or, in a test, from a table.
pub struct Env(Option<HashMap<String, String>>);

impl Env {
    fn process() -> Self {
        Self(None)
    }

    /// The same variables, with `name` set to `value`.
    fn with(&self, name: &str, value: &str) -> Self {
        let mut table = match &self.0 {
            Some(table) => table.clone(),
            None => std::env::vars().collect(),
        };
        table.insert(name.to_string(), value.to_string());
        Self(Some(table))
    }

    /// The same variables, with none of `names` set (`unset`).
    fn without(&self, names: &[&str]) -> Self {
        let mut table = match &self.0 {
            Some(table) => table.clone(),
            None => std::env::vars().collect(),
        };
        table.retain(|name, _| !names.contains(&name.as_str()));
        Self(Some(table))
    }

    #[cfg(test)]
    fn of(vars: &[(&str, &str)]) -> Self {
        Self(Some(
            vars.iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
        ))
    }

    /// The variable, set or not, empty or not (`${NAME+set}`).
    fn set(&self, name: &str) -> Option<String> {
        match &self.0 {
            Some(table) => table.get(name).cloned(),
            None => std::env::var(name).ok(),
        }
    }

    /// `${NAME:-}`: `None` when unset or empty.
    fn get(&self, name: &str) -> Option<String> {
        self.set(name).filter(|v| !v.is_empty())
    }

    /// `${NAME:-default}`.
    fn or(&self, name: &str, default: &str) -> String {
        self.get(name).unwrap_or_else(|| default.to_string())
    }

    /// A URL from the variable, else `default`, without a trailing slash.
    fn url(&self, name: &str, default: &str) -> String {
        let url = self.or(name, default);
        url.strip_suffix('/').map_or(url.clone(), String::from)
    }

    /// A whole number of seconds from the variable, else `default`.
    fn seconds(&self, name: &str, default: u64) -> Result<u64> {
        match self.get(name) {
            Some(v) => v
                .parse()
                .with_context(|| format!("{name}={v} is not a number of seconds")),
            None => Ok(default),
        }
    }
}

/// The ok and FAIL lines of a scenario.
pub struct Sheet {
    /// `ok` and `FAIL` are followed by two or one spaces more than a space: each script had its own.
    wide: bool,
    failed: bool,
    /// Every line printed, FAIL ones included.
    lines: Vec<String>,
}

impl Sheet {
    /// `ok   name` and `FAIL name`, both on stdout.
    fn new() -> Self {
        Self {
            wide: false,
            failed: false,
            lines: Vec::new(),
        }
    }

    /// `ok    name` on stdout and `FAIL  name` on stderr.
    fn wide() -> Self {
        Self {
            wide: true,
            ..Self::new()
        }
    }

    /// A line that is no check.
    fn say(&mut self, line: impl Into<String>) {
        let line = line.into();
        println!("{line}");
        self.lines.push(line);
    }

    fn ok(&mut self, name: &str) {
        let gap = if self.wide { "    " } else { "   " };
        self.say(format!("ok{gap}{name}"));
    }

    fn bad(&mut self, what: &str) {
        self.failed = true;
        if self.wide {
            let line = format!("FAIL  {what}");
            eprintln!("{line}");
            self.lines.push(line);
        } else {
            self.say(format!("FAIL {what}"));
        }
    }

    fn expect(&mut self, name: &str, got: &str, want: &str) {
        if got == want {
            self.ok(name);
        } else {
            self.bad(&format!("{name}: expected '{want}', got '{got}'"));
        }
    }

    /// `ok` when `passed`, else `FAIL` with `otherwise`.
    fn check(&mut self, passed: bool, name: &str, otherwise: &str) {
        if passed {
            self.ok(name);
        } else {
            self.bad(otherwise);
        }
    }
}

/// How a scenario ends early: the exit code. Its lines are already printed.
#[derive(Debug)]
struct Stop(i32);

impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the scenario stopped with exit {}", self.0)
    }
}

impl std::error::Error for Stop {}

/// The exit code of a scenario's body: what it stopped with, else 1 when a check failed.
fn code(body: Result<()>, sheet: &Sheet) -> Result<i32> {
    match body {
        Ok(()) => Ok(i32::from(sheet.failed)),
        Err(e) => match e.downcast_ref::<Stop>() {
            Some(stop) => Ok(stop.0),
            None => Err(e),
        },
    }
}

/// `jq <args>` over `input`: whether it left with 0, and what it printed, without the trailing
/// newlines that `$( )` drops.
fn jq(args: &[&str], input: &str) -> Result<(bool, String)> {
    let mut child = Command::new("jq")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("run jq")?;
    let mut stdin = child.stdin.take().context("no stdin of jq")?;
    let out = std::thread::scope(|scope| {
        // jq may stop reading before the end: that is its business, not an error here.
        scope.spawn(move || stdin.write_all(input.as_bytes()));
        child.wait_with_output()
    })
    .context("wait for jq")?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok((
        out.status.success(),
        text.trim_end_matches('\n').to_string(),
    ))
}

/// What `jq <args>` printed, whether or not it failed.
fn of(input: &str, args: &[&str]) -> Result<String> {
    Ok(jq(args, input)?.1)
}

/// [`of`], where a script assigned it: jq failing ends the scenario with its own exit 5.
fn taken(input: &str, args: &[&str]) -> Result<String> {
    let (ok, out) = jq(args, input)?;
    if ok { Ok(out) } else { Err(Stop(5).into()) }
}

/// What `jq -r <program>` printed, whether or not it failed (`... 2>/dev/null || true`).
fn jqr(program: &str, input: &str) -> Result<String> {
    Ok(jq(&["-r", program], input)?.1)
}

/// `jq -r <program>`, and `otherwise` when jq fails (`... || echo otherwise`).
fn jq_or(program: &str, input: &str, otherwise: &str) -> Result<String> {
    let (ok, out) = jq(&["-r", program], input)?;
    Ok(if ok { out } else { otherwise.to_string() })
}

/// The body of `curl -fsS --max-time 30 <url>`; empty when it failed.
fn fetch_ok(url: &str) -> Result<String> {
    let out = Command::new("curl")
        .args(["-fsS", "--max-time", "30", url])
        .stderr(Stdio::null())
        .output()
        .context("run curl")?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Asks for the thread's state every 2 s until it has stopped or `deadline` passed; the last state,
/// empty when it was never read.
fn wait_stopped(
    rpc: &rpc::Rpc,
    thread: &str,
    every: Duration,
    deadline: Instant,
) -> Result<String> {
    let stopped = |state: &str| ["done", "blocked", "failed", "cancelled"].contains(&state);
    let (_, reply) = wait::for_thread(rpc, thread, every, wait::Limit::Until(deadline), |reply| {
        Ok(stopped(&jqr(".state // empty", &reply.body)?))
    })?;
    jqr(".state // empty", &reply.body)
}

/// `wait_stopped` for `seconds` from now; `unknown` when the state was never read.
fn wait_state(rpc: &rpc::Rpc, thread: &str, every: Duration, seconds: u64) -> Result<String> {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let state = wait_stopped(rpc, thread, every, deadline)?;
    Ok(if state.is_empty() {
        "unknown".into()
    } else {
        state
    })
}

/// The end of a scenario with a verdict line, `<name> passed` or `<name> FAILED`: said unless the
/// scenario stopped before it could judge.
fn finished(sheet: &mut Sheet, body: Result<()>, name: &str) -> Result<i32> {
    if body.is_ok() {
        let verdict = if sheet.failed { "FAILED" } else { "passed" };
        sheet.say(format!("{name} {verdict}"));
    }
    code(body, sheet)
}

/// Exit 2 when a program a scenario needs is not on the path.
fn require_tools(tools: &[&str]) -> Result<()> {
    for tool in tools {
        if which(tool).is_none() {
            eprintln!("{tool} is required and was not found");
            return Err(Stop(2).into());
        }
    }
    Ok(())
}

/// The ids of listAgents, space separated; empty when there is no answer.
fn listed_agents(rpc: &rpc::Rpc) -> Result<String> {
    jqr(
        r#"[.[].id] | join(" ")"#,
        &rpc.call("listAgents", &[])?.body,
    )
}

/// Empties a WireMock's request journal, as a check; whether it did.
fn empty_journal(sheet: &mut Sheet, base: &str) -> Result<bool> {
    let status = reset_journal(base)?;
    sheet.check(
        status == "200",
        &format!("journal reset: {base}"),
        &format!("journal reset: {base} answered HTTP {status}"),
    );
    Ok(status == "200")
}

/// Empties the call journal of the mock web search, as a check.
fn empty_search_journal(sheet: &mut Sheet, search: &str) -> Result<()> {
    let status = delete_status(&format!("{search}/__journal"))?;
    sheet.check(
        status == "200",
        &format!("journal reset: {search}"),
        &format!("journal reset: {search} answered HTTP {status}"),
    );
    Ok(())
}

/// Exit 2 when one of the agents a scenario needs is not listed.
fn require_agents(rpc: &rpc::Rpc, needed: &[&str]) -> Result<()> {
    let agents = listed_agents(rpc)?;
    for agent in needed {
        if !format!(" {agents} ").contains(&format!(" {agent} ")) {
            eprintln!(
                "the agent '{agent}' is not listed by listAgents (it lists: {}): is this the app profile of compose.yaml, with dev/agents.yaml?",
                if agents.is_empty() { "none" } else { &agents }
            );
            return Err(Stop(2).into());
        }
    }
    Ok(())
}

/// One run (one message) on `thread`, to its end within `seconds`, with `props` as its
/// forwardedProps: what `rpc_frames_code` printed, and the answer.
fn run_message(
    rpc: &rpc::Rpc,
    agent: &str,
    thread: &str,
    text: &str,
    props: &str,
    seconds: u64,
) -> Result<(String, rpc::Reply)> {
    let input = message_input(thread, text, props)?;
    let reply = rpc.frames(
        "runAgent",
        &[
            rpc::Arg::Text("agentId", agent),
            rpc::Arg::Json("body", &input),
        ],
        Some(seconds),
    )?;
    Ok((rpc::frames_code(&reply), reply))
}

/// An agent's card as its own service serves it (`curl --fail-with-body`): the body, also of an
/// error, and what curl said.
fn agent_card(url: &str, token: &str) -> Result<(String, String)> {
    let out = Command::new("curl")
        .args(["--fail-with-body", "-sS", "--max-time", "30"])
        .arg(format!("{url}/.well-known/agent-card.json"))
        .args(["-H", &format!("authorization: Bearer {token}")])
        .output()
        .context("run curl")?;
    let text = |bytes: &[u8]| {
        String::from_utf8_lossy(bytes)
            .trim_end_matches('\n')
            .to_string()
    };
    Ok((text(&out.stdout), text(&out.stderr)))
}

/// The RunAgentInput of one message, with `props` (JSON) as its forwardedProps.
fn message_input(thread: &str, text: &str, props: &str) -> Result<String> {
    let (run, message) = (uuid()?, uuid()?);
    Ok(jq(
        &[
            "-n",
            "--arg",
            "thread",
            thread,
            "--arg",
            "run",
            &run,
            "--arg",
            "msg",
            &message,
            "--arg",
            "text",
            text,
            "--argjson",
            "props",
            props,
            r#"{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: $props}"#,
        ],
        "",
    )?
    .1)
}

/// The output of `curl -s --max-time 30 <url>`; empty when there is none.
fn fetch(url: &str) -> Result<String> {
    let out = Command::new("curl")
        .args(["-s", "--max-time", "30", url])
        .output()
        .context("run curl")?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The HTTP status of emptying a WireMock's request journal; `000` when nothing answered.
fn reset_journal(base: &str) -> Result<String> {
    delete_status(&format!("{base}/__admin/requests"))
}

/// The HTTP status of a DELETE; `000` when nothing answered.
fn delete_status(url: &str) -> Result<String> {
    let out = Command::new("curl")
        .args(["-s", "-o", "/dev/null", "-w", "%{http_code}"])
        .args(["--max-time", "30", "-X", "DELETE", url])
        .output()
        .context("run curl")?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The first `n` bytes, as `head -c` took them.
fn head(text: &str, n: usize) -> String {
    let end = text.len().min(n);
    String::from_utf8_lossy(&text.as_bytes()[..end]).into_owned()
}

fn uuid() -> Result<String> {
    super::ci_webhook::uuid7()
}

fn exit_code(scenario: Scenario, env: &Env) -> Result<i32> {
    match scenario {
        Scenario::Greeting => greeting::run(env, &root(), &mut Sheet::new()),
        Scenario::Verify => verify::run(env, &mut Sheet::wide()),
        Scenario::Verifier => verifier::run(env, &mut Sheet::wide()),
        Scenario::Ci => ci::run(env, &mut Sheet::wide()),
        Scenario::Reasoning => reasoning::run(env, &mut Sheet::new()),
        Scenario::Tier => tier::run(env, &mut Sheet::new()),
        Scenario::TierReal => tier_real::run(env, &mut Sheet::new()),
        Scenario::Person => person::run(env, &mut Sheet::new()),
        Scenario::Suggestions => suggestions::run(env, &root(), &mut Sheet::new()),
        Scenario::Locale => locale::run(env, &mut Sheet::new()),
        Scenario::LocaleReal => locale_real::run(env, &root(), &mut Sheet::new()),
        Scenario::Pick => pick::run(env, &mut Sheet::new()),
        Scenario::PickReal => pick_real::run(env, &mut Sheet::new()),
        Scenario::Commands => commands::run(env, &root(), &mut Sheet::new()),
        Scenario::Title => title::run(env, &root(), &mut Sheet::new()),
        Scenario::Description => description::run(env, &root(), &mut Sheet::new()),
        Scenario::Steer => steer::run(env, &mut Sheet::new()),
        Scenario::Sub => sub::run(env, &mut Sheet::new()),
        Scenario::Schedules => schedules::run(env, &mut Sheet::new()),
        Scenario::AgentSchedules => agent_schedules::run(env, &mut Sheet::new()),
        Scenario::Prompts => prompts::run(env, &mut Sheet::new()),
        Scenario::Search => search::run(env, &mut Sheet::new()),
        Scenario::PromptEnvelope => prompt_envelope::run(env, &root(), &mut Sheet::new()),
        Scenario::Account => account::run(env, &mut Sheet::new()),
        Scenario::Rbac => rbac::run(env, &mut Sheet::new()),
        Scenario::Block => block::run(env, &mut Sheet::new()),
        Scenario::Signup => signup::run(env, &mut Sheet::new()),
        Scenario::Questions => questions::run(env, &mut Sheet::new()),
        Scenario::Usage => usage::run(env, &mut Sheet::new()),
        Scenario::Team => team::run(env, &mut Sheet::new()),
        Scenario::TeamLead => team_lead::run(env, &root(), &mut Sheet::new()),
        Scenario::Fork => fork::run(env, &mut Sheet::new()),
        Scenario::Rail => rail::run(env, &mut Sheet::new()),
        Scenario::Delete => delete::run(env, &root(), &mut Sheet::new()),
        Scenario::Notify => notify::run(env, &mut Sheet::new()),
        Scenario::Provisioner => provisioner::run(env, &mut Sheet::new()),
        Scenario::Registry => registry::run(env, &root(), &mut Sheet::new()),
        Scenario::Share => share::run(env, &mut Sheet::new()),
        Scenario::Split => split::run(env, &root(), &mut Sheet::new()),
        Scenario::Tools => tools::run(env, &root(), &mut Sheet::new()),
        Scenario::UsageLedger => usage_ledger::run(env, &mut Sheet::new()),
        Scenario::UserTools => user_tools::run(env, &mut Sheet::new()),
        Scenario::UserToolsRelay => user_tools_relay::run(env, &mut Sheet::new()),
        Scenario::Windows => windows::run(env, &mut Sheet::new()),
        Scenario::Workspace => workspace::run(env, &mut Sheet::new()),
        Scenario::Agents => agents::run(env, &root(), &mut Sheet::new()),
        Scenario::Artifact => artifact::run(env, &root(), &mut Sheet::new()),
        Scenario::Cards => cards::run(env, &root(), &mut Sheet::new()),
        Scenario::Browser => browser::run(env, &mut Sheet::new()),
        Scenario::BrowserAuth => browser_auth::run(env, &mut Sheet::new()),
        Scenario::Folder => folder::run(env, &mut Sheet::new()),
        Scenario::ChatBrowser => chat_browser::run(env, &mut Sheet::new()),
        Scenario::ChildSessions => child_sessions::run(env, &mut Sheet::new()),
        Scenario::Mcp => mcp::run(env, &mut Sheet::new()),
        Scenario::Coder => coder::run(env, &mut Sheet::new()),
        Scenario::Mentions => mentions::run(env, &mut Sheet::new()),
        Scenario::Kagent => kagent::run(env, &mut Sheet::new()),
    }
}

pub(crate) use by_hand::auth_line;
pub(super) use by_hand::print_auth_header;
/// `dev e2e-folder-restore`: the same for the coder that `folder` moved.
pub(super) use folder::restore as restore_folder;
/// `dev e2e-sub-restore`: puts the stack back once the `sub` scenario that started it has ended.
pub(super) use sub::restore as restore_sub;
/// `dev e2e-tidy`: puts away what a scenario left, once it has ended.
pub(super) use tidy::tidy;

pub fn run(scenario: Scenario) -> Result<()> {
    left_with(exit_code(scenario, &Env::process()))
}

/// `dev e2e-all`.
pub(super) fn run_all(scenarios: &[Scenario]) -> Result<()> {
    left_with(all::run(&Env::process(), scenarios))
}

/// `dev rpc`.
pub(super) fn call(procedure: &str, words: &[String], events: bool) -> Result<()> {
    left_with(by_hand::call(procedure, words, events))
}

fn left_with(code: Result<i32>) -> Result<()> {
    let code = match code {
        Ok(code) => code,
        Err(e) => e.downcast::<Stop>()?.0,
    };
    if code == 0 {
        Ok(())
    } else {
        Err(Exit(code).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_with_a_failed_check_ends_in_1() -> Result<()> {
        let mut sheet = Sheet::new();
        sheet.expect("same", "a", "a");
        assert_eq!(code(Ok(()), &sheet)?, 0);
        sheet.expect("other", "a", "b");
        assert_eq!(code(Ok(()), &sheet)?, 1);
        assert_eq!(
            sheet.lines,
            ["ok   same", "FAIL other: expected 'b', got 'a'"]
        );
        Ok(())
    }

    #[test]
    fn a_stop_keeps_its_code() -> Result<()> {
        assert_eq!(code(Err(Stop(77).into()), &Sheet::new())?, 77);
        Ok(())
    }
}
