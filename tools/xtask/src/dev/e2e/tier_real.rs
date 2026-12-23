//! The access tier (access-tier/v1, ADR 0061, docs/api/access-tier-v1.md) against the REAL coder,
//! adam-coder on the pinned image: its card lists the tiers up to the deployment's cap, a message at
//! `plan` makes it refuse a write it makes at `edits`, and a tier above the cap is refused by the
//! orchestrator before anything is written. `tier` proves the orchestrator's half against a WireMock
//! agent; this is the two halves meeting.
//!
//! `cargo xtask dev e2e tier-real` needs the `app` profile. The agent is `coder-share`
//! (dev/agents.yaml): the coder itself with no verification gate. Its model is `mock-coder` on
//! `mock-openai`, and the keyword `[mock:tier]` selects the script (dev/wiremock/coder-tier, ours; each
//! turn has an SSE twin and `cargo xtask check agent-mocks` plays it): `start_scratch` (tier-call-1),
//! `write_file` note.txt (tier-call-2), then an answer. The script is the same whatever the tier, on
//! purpose: what differs between the two runs is what the coder does with the same two calls. adam-rs
//! holds a tool above the tier back at two places: the model is not offered it, and a call to it is
//! refused when it would run, with a result that says `` `write_file` needs the edits access tier ``.
//! Since adam-rs ADR 0097 decision 4 the tools array of a run is fixed at its first call and never
//! edited: a tool the tier restricts stays in `tools`, and what the model may call is the request's
//! allowed set, `tool_choice` `{type: allowed_tools, tools}` on the Responses wire the coder speaks
//! (adam-rs's default since 0.24.0, ADR 0097 W6). "Offered" below is that set (or `tools` when the
//! request names none). `start_scratch` and `write_file` need `edits`.
//!
//! The cap. The coder lists the tiers up to `MAX_ACCESS_TIER`, which compose.yaml does not set: the
//! default is `auto`, so the card lists `plan`, `edits`, `auto` and `bypass`, opt-in, is not there.
//!
//! It EMPTIES the request journal of `mock-openai` first. Variables: `BASE_URL`, `EDGE_PORT` (8080),
//! `AUTH_EMAIL` (dev@example.com), `MOCK_OPENAI_URL`, `MOCK_OPENAI_PORT` (8091), `TIMEOUT` (120, the
//! seconds to wait for a thread to stop), `RPC_TIMEOUT` (60).

use std::time::Duration;

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, error_detail, frames_code};
use super::tier::TIER_URI;
use super::{
    Env, Sheet, Stop, fetch, finished, jq, jqr, listed_agents, message_input, require_tools,
    reset_journal, uuid, wait_state,
};

const EVERY: Duration = Duration::from_secs(2);

struct Config {
    rpc: Rpc,
    openai: String,
    timeout: u64,
}

impl Config {
    fn of(env: &Env) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let openai = format!("http://127.0.0.1:{}", env.or("MOCK_OPENAI_PORT", "8091"));
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            openai: env.url("MOCK_OPENAI_URL", &openai),
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }

    /// One run (one message) on `thread`, naming `tier`.
    fn run_agui(&self, thread: &str, text: &str, tier: &str) -> Result<(String, Reply)> {
        let props = jq(&["-n", "--arg", "t", tier, r#"{"vymalo.tier": $t}"#], "")?.1;
        let input = message_input(thread, text, &props)?;
        let reply = self.rpc.frames(
            "runAgent",
            &[
                Arg::Text("agentId", "coder-share"),
                Arg::Json("body", &input),
            ],
            Some(self.timeout),
        )?;
        Ok((frames_code(&reply), reply))
    }

    /// The model requests of the run that carries `nonce`, oldest first, one JSON object each
    /// (WireMock's journal is newest first). The history is `input` on the Responses wire and
    /// `messages` on Chat Completions.
    fn requests_of(&self, nonce: &str) -> Result<Vec<String>> {
        let journal = fetch(&format!("{}/__admin/requests", self.openai))?;
        let (_, lines) = jq(
            &[
                "-c",
                "--arg",
                "n",
                nonce,
                r#"[.requests[] | (.request.body | fromjson? // {})
     | select(((.messages // .input // []) | tostring) | contains($n))] | reverse | .[]"#,
            ],
            &journal,
        )?;
        Ok(lines.lines().map(String::from).collect())
    }
}

/// Whether the request offers `tool` to the model: it is in the allowed set (`tool_choice`
/// `allowed_tools`, adam-rs ADR 0097 decision 4), or, when the request names no such set, in its
/// `tools` (`.name` on Responses, `.function.name` on Chat Completions).
fn offered(request: &str, tool: &str) -> Result<String> {
    let (ok, out) = jq(
        &[
            "-r",
            "--arg",
            "t",
            tool,
            r#"(if (.tool_choice | type) == "object" and .tool_choice.type == "allowed_tools" then .tool_choice.tools else (.tools // []) end)
    | [.[] | (.name // .function.name)] | index($t) != null"#,
        ],
        request,
    )?;
    Ok(if ok { out } else { format!("{out}unknown") })
}

/// What the tool results of the request say, joined: the `function_call_output` items of a
/// Responses request, the `tool` messages of a Chat Completions one.
fn tool_results(request: &str) -> Result<String> {
    jqr(
        r#"[((.messages // [])[] | select(.role == "tool") | .content), ((.input // [])[] | select(.type == "function_call_output") | .output)
    | if type == "string" then . else tostring end] | join(" || ")"#,
        request,
    )
}

/// One run at `tier`, and what every tier checks of it: the answer, the end, the log. The first and
/// the last request of the model, each empty when there is none.
fn a_run(config: &Config, sheet: &mut Sheet, tier: &str) -> Result<(String, String)> {
    let nonce = uuid()?;
    let thread = uuid()?;
    let (status, _) = config.run_agui(
        &thread,
        &format!("[mock:tier] write note.txt ({nonce})"),
        tier,
    )?;
    sheet.expect(
        &format!("runAgent coder-share naming {tier} answers 200"),
        &status,
        "200",
    );
    sheet.expect(
        "the thread ends done",
        &wait_state(&config.rpc, &thread, EVERY, config.timeout)?,
        "done",
    );
    let export = config.rpc.export_or(&thread, r#"{"events":[]}"#)?;
    sheet.expect(
        "the log: the user_message holds the tier",
        &jqr(
            r#"[.events[] | select(.kind == "user_message") | .data.tier // "-"] | first // "-""#,
            &export,
        )?,
        tier,
    );
    sheet.expect(
        "the log: the coder's echo of the tier is on its agent_status",
        &jqr(r#"[.events[] | select(.kind == "agent_status" and (.data | has("tier"))) | .data.tier] | join(",")"#, &export)?,
        tier,
    );
    let requests = config.requests_of(&nonce)?;
    let first = requests.first().cloned().unwrap_or_default();
    let last = requests.last().cloned().unwrap_or_default();
    sheet.expect(
        "the model was called for that run",
        if first.is_empty() { "no" } else { "yes" },
        "yes",
    );
    Ok((first, last))
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "tier real e2e")
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env)?;
    require_tools(&["curl", "jq"])?;

    let agents = listed_agents(&config.rpc)?;
    if format!(" {agents} ").contains(" coder-share ") {
        sheet.ok("listAgents lists coder-share");
    } else {
        eprintln!(
            "the agent 'coder-share' is not listed by listAgents (it lists: {}): is this the app profile of compose.yaml, with dev/agents.yaml?",
            if agents.is_empty() { "none" } else { &agents }
        );
        return Err(Stop(2).into());
    }
    sheet.expect(
        "the coder's model journal was emptied",
        &reset_journal(&config.openai)?,
        "200",
    );

    what_the_card_says(&config, sheet)?;
    at_plan(&config, sheet)?;
    at_edits(&config, sheet)?;
    above_the_cap(&config, sheet)
}

fn what_the_card_says(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the capabilities: the tiers up to the coder's cap");
    let caps = config.rpc.call(
        "getAgentCapabilities",
        &[Arg::Text("agentId", "coder-share")],
    )?;
    let (_, tiers) = jq(&["-cS", "--arg", "u", TIER_URI, ".custom[$u]"], &caps.body)?;
    sheet.expect(
        "coder-share: custom[access-tier/v1] lists plan, edits and auto (no MAX_ACCESS_TIER: the cap is auto, bypass is opt-in), default auto",
        &tiers,
        r#"{"default":"auto","tiers":["plan","edits","auto"]}"#,
    );
    Ok(())
}

/// A message at plan: the coder refuses the write.
fn at_plan(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== plan: the same two calls, refused");
    let (first, last) = a_run(config, sheet, "plan")?;
    sheet.expect(
        "the model's first request was not offered write_file (held back at plan)",
        &offered(&first, "write_file")?,
        "false",
    );
    sheet.expect(
        "the model's first request was offered a read tool (the tier narrows, it does not empty the list)",
        &offered(&first, "read_file")?,
        "true",
    );
    let results = tool_results(&last)?;
    let said = if results.is_empty() {
        "no tool result"
    } else {
        &results
    };
    sheet.check(
        results.contains("`write_file` needs the edits access tier"),
        "the coder refused the write_file call: its result says it needs the edits tier",
        &format!("the last model request does not carry the refusal of write_file as a tool result: {said}"),
    );
    sheet.check(
        results.contains("`start_scratch` needs the edits access tier"),
        "the coder refused start_scratch too",
        &format!("the last model request does not carry the refusal of start_scratch as a tool result: {said}"),
    );
    Ok(())
}

/// The same words at edits: the coder writes.
fn at_edits(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== edits: the same two calls, allowed");
    let (first, last) = a_run(config, sheet, "edits")?;
    sheet.expect(
        "the model's first request was offered write_file",
        &offered(&first, "write_file")?,
        "true",
    );
    let results = tool_results(&last)?;
    sheet.expect(
        "the model's last request carries two tool results",
        &jqr(r#"[((.messages // [])[] | select(.role == "tool")), ((.input // [])[] | select(.type == "function_call_output"))] | length"#, &last)?,
        "2",
    );
    sheet.check(
        results.contains("Created note.txt"),
        "the write happened: the write_file result says Created note.txt",
        &format!(
            "the edits run's tool results do not say Created note.txt: {}",
            if results.is_empty() {
                "no tool result"
            } else {
                &results
            }
        ),
    );
    sheet.check(
        !results.contains("access tier"),
        "no tool result of the edits run says an access tier refused anything",
        &format!("a tool result of the edits run mentions an access tier: {results}"),
    );
    Ok(())
}

/// A tier above the coder's cap.
fn above_the_cap(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== bypass: above the cap, refused before anything is written");
    let nonce = uuid()?;
    let thread = uuid()?;
    let (status, reply) = config.run_agui(
        &thread,
        &format!("[mock:tier] write note.txt ({nonce})"),
        "bypass",
    )?;
    sheet.expect(
        "a tier above the coder's cap is refused",
        &status,
        "refused",
    );
    sheet.expect(
        "its detail says the agent does not take it",
        &error_detail(&reply.body)?,
        "this agent does not take the tier 'bypass'",
    );
    sheet.expect(
        "no thread was created",
        &config
            .rpc
            .status("getThread", &[Arg::Text("threadId", &thread)])?,
        "404",
    );
    // A side observation: the 422 and the 404 above are the proof; this only says the model was not
    // reached either.
    sheet.expect(
        "(side observation) the coder's model saw no request for it",
        &config.requests_of(&nonce)?.len().to_string(),
        "0",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;

    fn env(base: &str) -> Env {
        Env::of(&[
            ("BASE_URL", base),
            ("MOCK_OPENAI_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"coder-share"}]"#
            } else {
                "{}"
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL coder-share: custom"))
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("tier real e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(run(&env(&silent()?), &mut Sheet::new())?, 2);
        assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
        Ok(())
    }

    #[test]
    fn a_tool_is_offered_by_the_allowed_set_when_there_is_one() -> Result<()> {
        let request = r#"{"tools":[{"name":"write_file"}],"tool_choice":{"type":"allowed_tools","tools":[{"name":"read_file"}]}}"#;
        assert_eq!(offered(request, "write_file")?, "false");
        assert_eq!(offered(request, "read_file")?, "true");
        Ok(())
    }
}
