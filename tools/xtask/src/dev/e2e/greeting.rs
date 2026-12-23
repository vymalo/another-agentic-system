//! The default agent's name and greeting (adam-rs#55): "hi" in the chat gets a greeting that says who
//! the agent is, not a request for a task.
//!
//! It speaks AG-UI, as the UI does (docs/api/agui.md): one runAgent for the default agent (the first
//! entry of dev/agents.yaml) with the message `hi`, then it reads the agent's words from the thread's
//! frames. The coder asks the person what to do, so the thread ends `blocked` (an A2A
//! `input_required`), and its question is the greeting.
//!
//! The model is the `mock-coder` script (dev/coder/wiremock/mock-openai, see dev/coder/UPSTREAM). Its
//! greeting is built from the first two lines of the coder's instructions, `Your name is
//! {{display_name}}.` and `In one sentence: <summary>.`, so the answer says what the folder mounted at
//! /etc/adam/agent says: the name and the summary are read from that folder (`AGENT_DIR`) and
//! expected back.
//!
//! The checks:
//! * the default agent of listAgents is `adam`;
//! * the run stream ends with RUN_FINISHED whose outcome is an interrupt, and the thread ends
//!   `blocked`, not `failed` and not `done`;
//! * the agent's words say "I'm <name>" and the one-sentence summary, and ask what it can help with
//!   (since adam-rs 4363924, adam-rs ADR 0021: a greeting asks an open question, no longer which
//!   repository): no "give me a task" and no tool name; no artifact (no tool ran);
//! * the greeting's tokens (usage/v1, ADR 0056; adam-rs ADR 0032, since 09291a6), mirroring what
//!   adam-rs's own greeting test checks: the coder's card lists usage/v1; the log holds one
//!   `model_usage` per model call mock-openai saw, each the agent `adam`'s own, provider `openai`,
//!   model `mock-coder`, `contextWindow` 131072, with the tokens of the script's mapping (100 in, 64 of
//!   them cached; 20 out, 5 of them reasoning); then one `model_usage_total` after the last call; the
//!   frames say one `vymalo.usage` per call and the run's RUN_FINISHED.usage is the totals;
//! * mock-openai saw a mock-coder request whose system prompt holds `Your name is <name>.` and the
//!   `In one sentence:` line of the folder, and matched every request.
//!
//! `cargo xtask dev e2e greeting` needs the `app` profile (`docker compose --profile app up -d --build
//! --wait`); `dev/agent-folder-e2e.sh` runs it a second time with `AGENT_DIR` on a copy of the folder
//! that has another name. Variables (defaults match compose.yaml on one machine): `BASE_URL`,
//! `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com), `MOCK_OPENAI_URL`, `MOCK_OPENAI_PORT` (8091),
//! `CODER_URL`, `CODER_PORT` (8090), `AGENT_DIR` (dev/coder/agent), `TIMEOUT` (120 seconds), `RPC_TIMEOUT`
//! (60).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::rpc::{Arg, Rpc, auth_header, events_of, frames_code};
use super::{Env, Sheet, Stop, code, fetch, fetch_ok, head, jq, jq_or, jqr, reset_journal, uuid};

const USAGE_URI: &str = "https://agents.vymalo.com/a2a/extensions/usage/v1";
const GREETING_TOKENS: &str = r#"{"inputTokens": 100, "outputTokens": 20, "totalTokens": 120, "cachedInputTokens": 64, "reasoningTokens": 5}"#;
const SAID_USAGE: &str = r#"reduce .[] as $e ({run: null, said: null, ends: {}};
    if $e.type == "RUN_STARTED" then .run = $e.runId
    elif $e.type == "CUSTOM" and $e.name == "vymalo.usage_total" then .said = .run
    elif $e.type == "RUN_FINISHED" then .ends[$e.runId] = ($e.usage // [])
    else . end) | .ends[.said // ""] // []"#;

struct Config {
    rpc: Rpc,
    openai: String,
    coder: String,
    timeout: u64,
    agent_dir: PathBuf,
}

impl Config {
    fn of(env: &Env, root: &Path) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let openai = format!("http://127.0.0.1:{}", env.or("MOCK_OPENAI_PORT", "8091"));
        let coder = format!("http://127.0.0.1:{}", env.or("CODER_PORT", "8090"));
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            openai: env.url("MOCK_OPENAI_URL", &openai),
            coder: env.url("CODER_URL", &coder),
            timeout: env.seconds("TIMEOUT", 120)?,
            agent_dir: env
                .get("AGENT_DIR")
                .map_or_else(|| root.join("dev/coder/agent"), PathBuf::from),
        })
    }
}

/// `display_name: <name>` under `vars` in the frontmatter, and the line `In one sentence:
/// <summary>.` that opens the body; the mock ends the summary at its first period.
fn persona(instructions: &str) -> (String, String) {
    let name = instructions
        .lines()
        .find_map(|l| l.trim_start().strip_prefix("display_name:"))
        .map_or("", str::trim_start);
    let summary = instructions
        .lines()
        .filter_map(|l| l.strip_prefix("In one sentence: "))
        .find_map(|l| l.split_once('.').map(|(s, _)| s))
        .unwrap_or_default();
    (name.to_string(), summary.to_string())
}

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    // The verdict line, unless the scenario stopped before it could judge.
    if body.is_ok() {
        sheet.say(if sheet.failed {
            "greeting e2e FAILED"
        } else {
            "greeting e2e passed"
        });
    }
    code(body, sheet)
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env, root)?;
    let instructions = config.agent_dir.join("instructions.md");
    if !instructions.is_file() {
        sheet.bad(&format!(
            "{} does not exist (AGENT_DIR is the folder that holds instructions.md)",
            instructions.display()
        ));
        return Err(Stop(1).into());
    }
    let text = std::fs::read_to_string(&instructions)
        .with_context(|| format!("read {}", instructions.display()))?;
    let (name, summary) = persona(&text);
    if name.is_empty() || summary.is_empty() {
        sheet.bad(&format!(
            "{} has no 'display_name:' var or no 'In one sentence: <summary>.' line",
            instructions.display()
        ));
        return Err(Stop(1).into());
    }
    sheet.say(format!(
        "persona of {}: {name}, \"{summary}\"",
        config.agent_dir.display()
    ));

    // The default agent.
    let listed = config.rpc.call("listAgents", &[])?;
    if !listed.ok() {
        sheet.bad(&format!(
            "listAgents: {} {}",
            head(&listed.error, 300),
            listed.body
        ));
        return Ok(());
    }
    let agent = jqr(".[0].id // empty", &listed.body)?;
    if agent != "adam" {
        sheet.bad(&format!(
            "the default agent is '{}', want adam (agents: {})",
            if agent.is_empty() { "none" } else { &agent },
            jq(&["-c", "[.[].id]"], &listed.body)?.1
        ));
        return Ok(());
    }
    sheet.ok("the default agent (first of listAgents) is adam");

    let Some((thread, deadline)) = say_hi(&config, sheet, &agent)? else {
        return Ok(());
    };
    let events = wait_and_read(&config, sheet, &thread, deadline)?;
    what_was_said(sheet, &events, &name, &summary)?;
    tokens(&config, sheet, &agent, &thread, &events)?;
    journal(&config, sheet, &name, &summary)
}

/// Runs `hi` on a new thread: the thread, and when the wait for it ends (`TIMEOUT` seconds after the
/// run started). `None` when the run was not accepted.
fn say_hi(config: &Config, sheet: &mut Sheet, agent: &str) -> Result<Option<(String, Instant)>> {
    let status = reset_journal(&config.openai)?;
    sheet.check(
        status == "200",
        &format!("journal reset: {}", config.openai),
        &format!("journal reset: {} answered HTTP {status}", config.openai),
    );

    let thread = uuid()?;
    let (run, message) = (uuid()?, uuid()?);
    let input = jq(
        &[
            "-n",
            "--arg",
            "thread",
            &thread,
            "--arg",
            "run",
            &run,
            "--arg",
            "msg",
            &message,
            "--arg",
            "text",
            "hi",
            r#"{
  threadId: $thread, runId: $run, state: {}, tools: [], context: [],
  messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}"#,
        ],
        "",
    )?
    .1;
    sheet.say(format!("thread {thread}"));
    let deadline = Instant::now() + Duration::from_secs(config.timeout);
    let reply = config.rpc.frames(
        "runAgent",
        &[Arg::Text("agentId", agent), Arg::Json("body", &input)],
        Some(config.timeout),
    )?;
    let status = frames_code(&reply);
    if status != "200" {
        sheet.bad(&format!(
            "runAgent {agent} answered HTTP {status}: {} {}",
            head(&reply.error, 300),
            head(&reply.body, 300)
        ));
        return Ok(None);
    }
    // The terminal event of the run: an agent that waits for the person closes it as an interrupt.
    let outcome = jq(
        &[
            "-rs",
            r#"[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last
  | if . == null then "" elif .type == "RUN_ERROR" then "error: \(.code // "")" else (.outcome.type // "success") end"#,
        ],
        &events_of(&reply.body)?,
    )?
    .1;
    sheet.check(
        outcome == "interrupt",
        "the run stream ended with RUN_FINISHED (interrupt): the agent waits for the person",
        &format!(
            "the run stream ended with '{}', want RUN_FINISHED (interrupt)",
            if outcome.is_empty() {
                "no terminal event"
            } else {
                &outcome
            }
        ),
    );
    Ok(Some((thread, deadline)))
}

/// Waits for the thread to stop and reads its events. `blocked` ends the wait: nothing here answers
/// the agent.
fn wait_and_read(
    config: &Config,
    sheet: &mut Sheet,
    thread: &str,
    deadline: Instant,
) -> Result<String> {
    let mut state;
    loop {
        let reply = config
            .rpc
            .call("getThread", &[Arg::Text("threadId", thread)])?;
        state = jqr(".state // empty", &reply.body)?;
        if ["done", "blocked", "failed", "cancelled"].contains(&state.as_str()) {
            break;
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    let frames = config.rpc.frames(
        "connectThread",
        &[Arg::Text("threadId", thread), Arg::Text("mode", "run")],
        None,
    )?;
    let lines = if frames.ok() {
        events_of(&frames.body)?
    } else {
        String::new()
    };
    let (ok, events) = jq(&["-s", "."], &lines)?;
    let events = if ok { events } else { "[]".into() };
    if state == "blocked" {
        sheet.ok("the thread ended blocked (the agent asked the person something)");
    } else {
        sheet.bad(&format!(
            "the thread ended '{}' (after at most {}s), want blocked: a greeting is not a task",
            if state.is_empty() { "unknown" } else { &state },
            config.timeout
        ));
        let errors = jqr(
            r#".[] | select(.type == "RUN_ERROR" or (.type == "ACTIVITY_SNAPSHOT" and (.activityType == "vymalo.status" or .activityType == "vymalo.error")))
         | "     \(.type) \(.activityType // "") \(.content.status // "") \(.content.message // .content.detail // .message // "")""#,
            &events,
        )?;
        for line in errors.lines().take(20) {
            sheet.say(line);
        }
    }
    Ok(events)
}

/// The words of every assistant message of the thread: the greeting is the coder's `input_required`.
fn what_was_said(sheet: &mut Sheet, events: &str, name: &str, summary: &str) -> Result<()> {
    let said = jqr(
        r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "assistant") | .messageId] as $ids
  | [.[] | select(.type == "TEXT_MESSAGE_CONTENT" and (.messageId | IN($ids[]))) | .delta] | join(" ")"#,
        events,
    )?;
    sheet.say(format!(
        "the agent said: {}",
        if said.is_empty() { "<nothing>" } else { &said }
    ));
    sheet.check(
        said.contains(&format!("I'm {name}")),
        &format!("it says its name: I'm {name}"),
        &format!("the answer does not say \"I'm {name}\""),
    );
    sheet.check(
        said.contains(summary),
        &format!("it says what it does: {summary}"),
        &format!("the answer does not say what it does (\"{summary}\")"),
    );
    sheet.check(
        said.contains("What can I help with"),
        "it asks what it can help with",
        "the answer does not ask what it can help with",
    );
    let artifacts = jqr(
        r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact") | .content.name] | join(" ")"#,
        events,
    )?;
    sheet.check(
        artifacts.is_empty(),
        "no tool ran: no artifact",
        &format!("a greeting produced artifacts: {artifacts}"),
    );
    Ok(())
}

/// The greeting's tokens (usage/v1). The coder lists usage/v1 (adam-rs ADR 0032), so the
/// orchestrator activates it: each model call is reported once and logged as `model_usage`, and the
/// task's totals as one `model_usage_total` (ADR 0056, docs/api/usage-v1.md). The journal of
/// mock-openai was emptied before the run, so it holds this run's model calls only.
fn tokens(
    config: &Config,
    sheet: &mut Sheet,
    agent: &str,
    thread: &str,
    events: &str,
) -> Result<()> {
    // An answer of HTTP 400 or more is no card.
    let card = fetch_ok(&format!("{}/.well-known/agent-card.json", config.coder))?;
    let listed = jq(
        &[
            "-e",
            "--arg",
            "u",
            USAGE_URI,
            "[.capabilities.extensions[]?.uri] | index($u) != null",
        ],
        &card,
    )?;
    // `jq -e` of no input succeeds with no output: an answer is needed.
    sheet.check(
        listed.0 && listed.1 == "true",
        "the coder's card lists usage/v1",
        &format!(
            "the coder's card at {} does not list {USAGE_URI} (is the image pinned in compose.yaml adam-rs 09291a6 or later?)",
            config.coder
        ),
    );
    let reply = config.rpc.export(thread)?;
    let export = if reply.ok() {
        reply.body
    } else {
        r#"{"events":[]}"#.into()
    };
    let requests = fetch(&format!("{}/__admin/requests", config.openai))?;
    let calls = jq_or(
        r#"[.requests[].request.body | fromjson? | select(.model == "mock-coder")] | length"#,
        &requests,
        "0",
    )?;
    let n_usage = jq_or(
        r#"[.events[] | select(.kind == "model_usage")] | length"#,
        &export,
        "0",
    )?;
    let number = |s: &str| s.parse::<i64>().ok();
    let enough =
        matches!((number(&calls), number(&n_usage)), (Some(c), Some(n)) if c >= 1 && n >= c);
    sheet.check(
        enough,
        &format!("the log holds a model_usage for each of the {calls} model call(s) mock-openai saw ({n_usage})"),
        &format!("the log holds {n_usage} model_usage for {calls} model call(s) of mock-coder, want at least one per call"),
    );
    let (ok, odd) = jq(
        &[
            "-c",
            "--arg",
            "a",
            agent,
            r#"[.events[] | select(.kind == "model_usage") | .data
  | select(.agent != $a or (.path // []) != [] or .provider != "openai" or .model != "mock-coder" or .contextWindow != 131072)]"#,
        ],
        &export,
    )?;
    let odd = if ok { odd } else { format!("{odd}?") };
    sheet.check(
        odd == "[]" && number(&n_usage).is_some_and(|n| n >= 1),
        &format!("every call is {agent}'s own, openai mock-coder, with the window 131072"),
        &format!(
            "calls that are not {agent}'s own openai mock-coder with the window 131072: {odd}"
        ),
    );
    let holds = |program: &str, input: &str| -> Result<bool> {
        let (ok, out) = jq(
            &[
                "-e",
                "--arg",
                "a",
                agent,
                "--argjson",
                "want",
                GREETING_TOKENS,
                program,
            ],
            input,
        )?;
        Ok(ok && !out.is_empty())
    };
    let first = holds(
        r#"[.events[] | select(.kind == "model_usage")] | first | .data as $d
  | $want | to_entries | all(.value == $d[.key])"#,
        &export,
    )?;
    sheet.check(
        first,
        "the greeting's call says the mapping's tokens: 100 in (64 cached), 20 out (5 reasoning)",
        &format!(
            "the greeting's call is not the mapping's tokens: {}",
            jq(
                &[
                    "-c",
                    r#"[.events[] | select(.kind == "model_usage")] | first | .data"#
                ],
                &export
            )?
            .1
        ),
    );
    let (ok, totals) = jq(
        &[
            "-c",
            r#"[.events[] | select(.kind == "model_usage_total")]"#,
        ],
        &export,
    )?;
    let totals = if ok { totals } else { "[]".into() };
    sheet.check(
        holds("length == 1", &totals)?,
        "one model_usage_total",
        &format!(
            "{} model_usage_total, want one",
            jq(&["length"], &totals)?.1
        ),
    );
    sheet.check(
        holds(
            r#"[.events | to_entries[] | select(.value.kind == "model_usage" or .value.kind == "model_usage_total")] | last | .value.kind == "model_usage_total""#,
            &export,
        )?,
        "the totals come after the last call",
        "the last usage event of the log is not the totals",
    );
    sheet.check(
        holds(
            r#".[0].data | .agent == $a and (.totals | length == 1)
  and (.totals[0] as $t | $t.provider == "openai" and $t.model == "mock-coder" and ($want | to_entries | all(.value == $t[.key])))"#,
            &totals,
        )?,
        "the totals are the task's one entry: openai mock-coder, the greeting's tokens",
        &format!("the totals are not the greeting's tokens: {totals}"),
    );
    let n_frames = jq_or(
        r#"[.[] | select(.type == "CUSTOM" and .name == "vymalo.usage")] | length"#,
        events,
        "0",
    )?;
    sheet.check(
        n_frames == n_usage && number(&n_frames).is_some_and(|n| n >= 1),
        &format!("the frames say one vymalo.usage per call ({n_frames})"),
        &format!("the frames say {n_frames} vymalo.usage for {n_usage} model_usage"),
    );
    // The run that said the usage is the job's, not always the last one: the orchestrator's own
    // title and description runs may come after it and spend nothing (see dev/usage-e2e.sh).
    let program = format!(
        r#"{SAID_USAGE} | length == 1
  and (.[0] as $u | $u.model == "mock-coder" and ($want | to_entries | all(.value == $u[.key])))"#
    );
    sheet.check(
        holds(&program, events)?,
        "the RUN_FINISHED.usage of the run that said the usage is the task's totals",
        &format!(
            "the RUN_FINISHED.usage of the run that said the usage is not the task's totals: {}",
            jq(&["-c", SAID_USAGE], events)?.1
        ),
    );
    Ok(())
}

/// The first request of the coder's model: its system prompt is the folder rendered with its vars.
/// The coder speaks the Responses wire, adam-rs's default since 0.24.0 (ADR 0097 W6), where the system
/// prompt is `instructions`; on Chat Completions (MODEL_WIRE=chat) it is messages[0].
fn journal(config: &Config, sheet: &mut Sheet, name: &str, summary: &str) -> Result<()> {
    let requests = fetch(&format!("{}/__admin/requests", config.openai))?;
    let prompt = jqr(
        r#"[.requests[].request.body | fromjson? | select(.model == "mock-coder") | (.instructions // .messages[0].content)] | first // empty"#,
        &requests,
    )?;
    sheet.check(
        prompt.contains(&format!("Your name is {name}.")),
        &format!("the coder's system prompt says: Your name is {name}."),
        &format!("the coder's system prompt does not hold \"Your name is {name}.\" (is the folder mounted at /etc/adam/agent the one in AGENT_DIR?)"),
    );
    sheet.check(
        prompt.contains(&format!("In one sentence: {summary}")),
        "the coder's system prompt holds the one-sentence line of the folder",
        &format!("the coder's system prompt does not hold \"In one sentence: {summary}\""),
    );
    let unmatched = fetch(&format!("{}/__admin/requests/unmatched", config.openai))?;
    let count = jq_or(".requests | length", &unmatched, "?")?;
    sheet.check(
        count == "0",
        "mock-openai matched every request",
        &format!(
            "mock-openai saw {count} unmatched requests (see {}/__admin/requests/unmatched)",
            config.openai
        ),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::{TempDir, root};

    fn env(base: &str) -> Env {
        Env::of(&[
            ("BASE_URL", base),
            ("MOCK_OPENAI_URL", base),
            ("CODER_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "2"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| (200, r#"[{"id":"chat"}]"#.to_string()))?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &root(), &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL the default agent is 'chat'"))
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("greeting e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&silent()?), &root(), &mut sheet)?, 1);
        // One call of RPC_TIMEOUT seconds, and nothing after it.
        assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL listAgents:"))
        );
        Ok(())
    }

    #[test]
    fn a_folder_without_instructions_is_refused() -> Result<()> {
        let dir = TempDir::new("greeting-test")?;
        let folder = dir.path().display().to_string();
        let mut sheet = Sheet::new();
        let env = Env::of(&[("AGENT_DIR", &folder), ("AUTH_BEARER", "t")]);
        assert_eq!(run(&env, &root(), &mut sheet)?, 1);
        Ok(())
    }

    #[test]
    fn the_persona_is_the_folders() {
        let text = "---\nvars:\n  display_name: Adam\n---\nIn one sentence: I write code. More.\n";
        assert_eq!(persona(text), ("Adam".into(), "I write code".into()));
    }
}
