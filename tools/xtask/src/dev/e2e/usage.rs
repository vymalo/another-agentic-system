//! Token usage (usage/v1, ADR 0056, docs/api/usage-v1.md): an agent that lists the extension is
//! asked for it, each model call it reports is logged once and attributed to the agent or to the
//! sub-agent step it ran under, the task's totals are read from the task and logged, and the AG-UI
//! stream says them as `vymalo.usage`, `vymalo.usage_total` and `RUN_FINISHED.usage`; an agent that
//! does not list it is asked for nothing and its thread has no usage.
//!
//! The agent is `mock-usage` (dev/agents.yaml), a WireMock A2A agent (dev/wiremock/usage): its
//! card lists usage/v1 and steps/v1; every request streams three call reports (`c1`, the agent's
//! own; `c2` under the sub-agent step `tool:c2`, its numbers written as doubles; `c1` again, a
//! replay; `c3`), then `completed`; `GetTask` answers the task with its totals and, beside them, a
//! `sandbox` (adam-rs ADR 0043). The plain agent is `mock-coder`, whose card does not list the
//! extension. The orchestrator side against the same mock is also `the_usage_mock_*` of
//! orchestrator/crates/e2e/tests/wiremock_agent.rs.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (dev@example.com),
//! `MOCK_USAGE_URL` (http://127.0.0.1:${MOCK_USAGE_PORT:-8088}), `MOCK_CODER_URL`
//! (http://127.0.0.1:${MOCK_AGENT_PORT:-8081}), `TIMEOUT` (120, the seconds to wait for a thread
//! to stop), `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journals of `mock-usage` and `mock-agent` first. Needs curl and jq.

use std::time::{Duration, Instant};

use anyhow::Result;

use super::rpc::{Rpc, auth_header};
use super::{
    Env, Sheet, empty_journal, fetch, finished, jq, of, require_agents, require_tools, run_message,
    taken, uuid, wait_state,
};

const USAGE_URI: &str = "https://agents.vymalo.com/a2a/extensions/usage/v1";

const SANDBOX: &str = r#"{"environment":"kubernetes","usage":[{"commands":12,"cpuMillis":250,"memoryBytes":536870912,"milliseconds":81234}]}"#;

/// How long the orchestrator's own title and description are waited for.
const AFTER: u64 = 15;

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "usage e2e")
}

struct Stack {
    rpc: Rpc,
    usage: String,
    coder: String,
    timeout: u64,
}

impl Stack {
    /// One message on a new thread, to its end; the checks that it was answered and is done.
    fn say(&self, sheet: &mut Sheet, agent: &str, thread: &str, text: &str) -> Result<()> {
        let (code, _) = run_message(&self.rpc, agent, thread, text, "{}", self.timeout)?;
        sheet.expect(&format!("runAgent {agent} answers 200"), &code, "200");
        let state = wait_state(&self.rpc, thread, Duration::from_secs(2), self.timeout)?;
        sheet.expect(&format!("the thread of {agent} ends done"), &state, "done");
        Ok(())
    }

    fn export(&self, thread: &str) -> Result<String> {
        self.rpc.export_or(thread, r#"{"events":[]}"#)
    }
}

/// For each SendStreamingMessage whose text holds `text`, the A2A-Extensions header and the
/// message's own extensions, as `<header>|<extensions>`, one line each.
fn activations(url: &str, text: &str) -> Result<String> {
    let journal = fetch(&format!("{url}/__admin/requests"))?;
    of(
        &journal,
        &[
            "-r",
            "--arg",
            "t",
            text,
            r#".requests[] | .request as $r | ($r.body | fromjson? // {}) as $b
    | select($b.method == "SendStreamingMessage" and ([$b.params.message.parts[]?.text // ""] | join(" ") | contains($t)))
    | ([$r.headers | to_entries[] | select(.key | ascii_downcase == "a2a-extensions") | .value
        | if type == "array" then join(",") else tostring end] | join(",")) + "|"
      + (($b.params.message.extensions // []) | join(","))"#,
        ],
    )
}

/// How many JSON-RPC calls of `method` the WireMock got; `?` when jq cannot read its journal.
fn rpc_count(url: &str, method: &str) -> Result<String> {
    let journal = fetch(&format!("{url}/__admin/requests"))?;
    let (ok, count) = jq(
        &[
            "-r",
            "--arg",
            "m",
            method,
            "[.requests[] | (.request.body | fromjson? // {}) | select(.method == $m)] | length",
        ],
        &journal,
    )?;
    Ok(if ok { count } else { "?".into() })
}

/// How many non-empty lines hold what `matches` says.
fn lines(text: &str, matches: impl Fn(&str) -> bool) -> String {
    text.lines()
        .filter(|l| !l.trim().is_empty() && matches(l))
        .count()
        .to_string()
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let base = env.url("BASE_URL", &edge);
    let email = env.or("AUTH_EMAIL", "dev@example.com");
    let header = auth_header(env, &email)?;
    let usage = format!("http://127.0.0.1:{}", env.or("MOCK_USAGE_PORT", "8088"));
    let coder = format!("http://127.0.0.1:{}", env.or("MOCK_AGENT_PORT", "8081"));
    let stack = Stack {
        rpc: Rpc::new(env, &base, header)?,
        usage: env.url("MOCK_USAGE_URL", &usage),
        coder: env.url("MOCK_CODER_URL", &coder),
        timeout: env.seconds("TIMEOUT", 120)?,
    };
    require_tools(&["curl", "jq"])?;
    require_agents(&stack.rpc, &["mock-usage", "mock-coder"])?;
    sheet.ok("listAgents lists mock-usage and mock-coder");
    empty_journal(sheet, &stack.usage)?;
    empty_journal(sheet, &stack.coder)?;
    let nonce = uuid()?;
    mock_usage(&stack, sheet, &nonce)?;
    mock_coder(&stack, sheet, &nonce)
}

/// An agent that reports its usage.
fn mock_usage(stack: &Stack, sheet: &mut Sheet, nonce: &str) -> Result<()> {
    sheet.say("== mock-usage: three calls, one under a sub-agent step, and the task's totals");
    let thread = uuid()?;
    stack.say(
        sheet,
        "mock-usage",
        &thread,
        &format!("summarize the notes ({nonce})"),
    )?;
    // The stack's title and description models write after the job (each a run of its own in
    // AG-UI): the log is read once they have. A stack without them goes on after 15 s.
    let deadline = Instant::now() + Duration::from_secs(AFTER);
    let after = loop {
        // A refusal's body goes to jq too, as the script piped it: it counts as 0.
        let export = stack.rpc.export(&thread)?.body;
        let (ok, after) = jq(
            &[
                "-r",
                r#"[.events[] | select(.kind == "thread_titled" or .kind == "thread_described") | .kind] | unique | length"#,
            ],
            &export,
        )?;
        let after = if ok { after } else { "0".into() };
        if after == "2" || Instant::now() >= deadline {
            break after;
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    sheet.say(format!(
        "     the orchestrator's own title and description after the job: {after} of 2"
    ));
    let export = stack.export(&thread)?;
    log_checks(sheet, &export)?;
    let frames = stack.rpc.log_of(&thread)?;
    stream_checks(sheet, &frames)?;
    let asked = activations(&stack.usage, nonce)?;
    let both = lines(&asked, |l| {
        let mut fields = l.split('|');
        let header = fields.next().unwrap_or_default();
        let message = fields.next().unwrap_or_default();
        header.contains(USAGE_URI) && message.contains(USAGE_URI)
    });
    sheet.expect(
        "mock-usage was asked for usage/v1, by the header and by the message",
        &both,
        "1",
    );
    let count = rpc_count(&stack.usage, "GetTask")?;
    sheet.check(
        count != "?" && count.parse::<i64>().is_ok_and(|n| n >= 1),
        &format!("the task was read for its totals (GetTask: {count})"),
        &format!("the task was not read for its totals (GetTask: {count})"),
    );
    Ok(())
}

fn log_checks(sheet: &mut Sheet, export: &str) -> Result<()> {
    let read = |program: &str| of(export, &["-r", program]);
    sheet.expect(
        "the log: three calls (the replayed c1 once), then the totals, then completed",
        &read(
            r#"[.events[] | select(.kind == "model_usage" or .kind == "model_usage_total" or (.kind == "agent_status" and .data.status == "completed"))
     | if .kind == "model_usage" then .data.call elif .kind == "model_usage_total" then "total" else "completed" end] | join(",")"#,
        )?,
        "c1,c2,c3,total,completed",
    );
    let task = taken(
        export,
        &[
            "-r",
            r#"[.events[] | select(.kind == "model_usage") | .data.task] | first // """#,
        ],
    )?;
    sheet.expect(
        "each call is the agent's, mock-usage, on one task",
        &read(
            r#"[.events[] | select(.kind == "model_usage") | "\(.data.agent)/\(.data.task)"] | unique | join(",")"#,
        )?,
        &format!("mock-usage/{task}"),
    );
    sheet.expect(
        "the call under the sub-agent step has its path, the agent's own have none",
        &read(
            r#"[.events[] | select(.kind == "model_usage") | "\(.data.call)=\(.data.path | join("/"))"] | join(",")"#,
        )?,
        &format!("c1=,c2={task}/tool:c2,c3="),
    );
    sheet.expect(
        "numbers sent as whole doubles are integers: c2 600 in, 40 out, 640, window 65536",
        &read(
            r#"[.events[] | select(.kind == "model_usage" and .data.call == "c2") | .data | "\(.inputTokens) \(.outputTokens) \(.totalTokens) \(.contextWindow)"] | first // """#,
        )?,
        "600 40 640 65536",
    );
    sheet.expect(
        "the totals: the task's two models, read from the task",
        &read(
            r#"[.events[] | select(.kind == "model_usage_total") | .data | "\(.agent)/\(.task)/" + (.totals | map("\(.model):\(.inputTokens):\(.outputTokens)") | join(" "))] | join(",")"#,
        )?,
        &format!("mock-usage/{task}/glm-5.3:3600:200 glm-5.3-mini:600:40"),
    );
    sheet.expect(
        "the totals carry the sandbox the task kept beside them: a pod, one shape, 12 commands, 81234 ms (usage/v1, adam-rs ADR 0043)",
        &of(
            export,
            &[
                "-cS",
                r#"[.events[] | select(.kind == "model_usage_total") | .data.sandbox] | first // null"#,
            ],
        )?,
        SANDBOX,
    );
    sheet.expect(
        "a usage event holds labels and numbers only (no text of the conversation)",
        &read(
            r#"[.events[] | select(.kind == "model_usage" or .kind == "model_usage_total") | .data | paths(scalars) | map(tostring) | join(".")
     | select(test("^(job|agent|task|call|path\\.[0-9]+|provider|model|inputTokens|outputTokens|totalTokens|reasoningTokens|cachedInputTokens|cacheWriteInputTokens|contextWindow|totals\\.[0-9]+\\.(provider|model|inputTokens|outputTokens|totalTokens|reasoningTokens|cachedInputTokens|cacheWriteInputTokens)|sandbox\\.environment|sandbox\\.usage\\.[0-9]+\\.(cpuMillis|memoryBytes|commands|milliseconds))$") | not)] | join(",")"#,
        )?,
        "",
    );
    Ok(())
}

fn stream_checks(sheet: &mut Sheet, frames: &str) -> Result<()> {
    let read = |program: &str| of(frames, &["-r", program]);
    sheet.expect(
        "AG-UI: one vymalo.usage per call, by the agent, the sub-agent Researcher and the agent",
        &read(
            r#"[.[] | select(.type == "CUSTOM" and .name == "vymalo.usage") | "\(.value.call):\(.value.by.kind):\(.value.by.name)"] | join(",")"#,
        )?,
        "c1:agent:mock-usage,c2:subagent:Researcher,c3:agent:mock-usage",
    );
    sheet.expect(
        "AG-UI: the sub-agent's call is said under its subagent",
        &read(
            r#"[.[] | select(.type == "CUSTOM" and .name == "vymalo.usage" and .value.call == "c2") | .subagentRunId | startswith("sub-step-")] | first // false"#,
        )?,
        "true",
    );
    sheet.expect(
        "AG-UI: one vymalo.usage_total",
        &read(r#"[.[] | select(.type == "CUSTOM" and .name == "vymalo.usage_total")] | length"#)?,
        "1",
    );
    sheet.expect(
        "AG-UI: the vymalo.usage_total carries the same sandbox",
        &of(
            frames,
            &[
                "-cS",
                r#"[.[] | select(.type == "CUSTOM" and .name == "vymalo.usage_total") | .value.sandbox] | first // null"#,
            ],
        )?,
        SANDBOX,
    );
    // The run that said the usage is the job's. It is not always the last: the orchestrator's own
    // title and description land as runs of their own, which spent nothing.
    sheet.expect(
        "AG-UI: the RUN_FINISHED of the run that said the usage has the task's totals",
        &read(
            r#"reduce .[] as $e ({run: null, said: null, ends: {}};
       if $e.type == "RUN_STARTED" then .run = $e.runId
       elif $e.type == "CUSTOM" and $e.name == "vymalo.usage_total" then .said = .run
       elif $e.type == "RUN_FINISHED" then .ends[$e.runId] = ($e.usage // [])
       else . end)
     | .ends[.said // ""] // [] | map("\(.model):\(.inputTokens):\(.outputTokens):\(.totalTokens)") | join(" ")"#,
        )?,
        "glm-5.3:3600:200:3800 glm-5.3-mini:600:40:640",
    );
    sheet.expect(
        "AG-UI: RUN_FINISHED.usage is AG-UI's TokenUsage alone: no entry has a sandbox",
        &read(
            r#"[.[] | select(.type == "RUN_FINISHED") | (.usage // [])[] | has("sandbox")] | any"#,
        )?,
        "false",
    );
    sheet.expect(
        "AG-UI: no other run says usage (a title's or a description's run of its own spent nothing)",
        &read(r#"[.[] | select(.type == "RUN_FINISHED" and has("usage"))] | length"#)?,
        "1",
    );
    Ok(())
}

/// An agent that does not list it.
fn mock_coder(stack: &Stack, sheet: &mut Sheet, nonce: &str) -> Result<()> {
    sheet.say("== mock-coder: a card without usage/v1");
    let plain = uuid()?;
    stack.say(
        sheet,
        "mock-coder",
        &plain,
        &format!("add a health endpoint ({nonce})"),
    )?;
    sheet.expect(
        "its log has no usage",
        &of(
            &stack.export(&plain)?,
            &[
                "-r",
                r#"[.events[] | select(.kind == "model_usage" or .kind == "model_usage_total")] | length"#,
            ],
        )?,
        "0",
    );
    let frames = stack.rpc.log_of(&plain)?;
    sheet.expect(
        "its AG-UI stream has no usage: no vymalo.usage, no RUN_FINISHED.usage (the web draws no ring)",
        &of(
            &frames,
            &[
                "-r",
                r#"[.[] | select((.type == "CUSTOM" and (.name | startswith("vymalo.usage"))) or (.type == "RUN_FINISHED" and has("usage")))] | length"#,
            ],
        )?,
        "0",
    );
    let asked = activations(&stack.coder, nonce)?;
    sheet.expect("mock-agent got the message", &lines(&asked, |_| true), "1");
    sheet.expect(
        "and was asked for no usage: neither the header nor the message names it",
        &lines(&asked, |l| l.contains(USAGE_URI)),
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
            ("MOCK_USAGE_URL", base),
            ("MOCK_CODER_URL", base),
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
                r#"[{"id":"mock-usage"},{"id":"mock-coder"}]"#
            } else {
                r#"{"state":"done"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l == "FAIL mock-agent got the message: expected '1', got '0'"),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("usage e2e FAILED")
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
    fn a_line_counts_when_it_is_not_blank() {
        assert_eq!(lines("a|b\n\n  \n|\n", |_| true), "2");
    }
}
