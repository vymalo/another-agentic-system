//! The access tier (access-tier/v1, ADR 0061, docs/api/access-tier-v1.md): an agent whose card lists
//! the extension has its tiers in the capabilities document; a message that names a tier is checked,
//! logged on the message, sent to the agent under the extension's URI with the extension activated,
//! and the tier the agent echoes is logged on its status; a message that names none activates
//! nothing; a tier the agent does not take, or that is not one of the four words, is refused before
//! anything is written.
//!
//! `cargo xtask dev e2e tier` needs the `app` profile. The agent is `mock-tiered` (dev/agents.yaml),
//! a WireMock A2A agent (dev/wiremock/tiered, ours): its card lists access-tier/v1 with the four
//! tiers and the default `auto`; a request that activates the extension and names a tier is answered
//! with that tier on its task, its `working` update and its last words ("Worked under the tier:
//! plan."). The plain agent is `mock-coder` (`mock-agent`), whose card does not list the extension.
//!
//! The checks:
//! * getAgentCapabilities mock-tiered has `custom[<uri>] = {tiers, default}`; mock-coder's has no such
//!   key; getMe names no `maxTier` for the user (the roles of dev/orchestrator.yaml set no cap);
//! * a run on mock-tiered naming `plan` is accepted, its thread ends `done`; the log has the tier on
//!   the `user_message`, one `agent_status` with the tier echoed and the agent's words saying it; the
//!   AG-UI stream says it in the user message's START metadata (`vymalo.tier`); mock-tiered was sent
//!   the tier in the message's metadata under the URI, with the header and `message.extensions`;
//! * a second message of the thread naming `bypass` has its own tier; a third naming none has none,
//!   and activates nothing;
//! * `yolo` is a 400, and `plan` to mock-coder is a 422: no thread, and mock-coder got nothing.
//!
//! It EMPTIES the request journals of `mock-tiered` and `mock-agent` first. Variables (defaults match
//! compose.yaml): `BASE_URL`, `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com), `MOCK_TIERED_URL`,
//! `MOCK_TIERED_PORT` (8089), `MOCK_CODER_URL`, `MOCK_AGENT_PORT` (8081), `TIMEOUT` (120, the seconds
//! to wait for a thread to stop), `RPC_TIMEOUT` (60). The orchestrator side against the same WireMock
//! agent is also `the_tiered_mock_*` of orchestrator/crates/e2e/tests/wiremock_agent.rs.

use std::time::Duration;

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, error_detail, frames_code};
use super::{
    Env, Sheet, Stop, empty_journal, fetch, finished, jq, jqr, listed_agents, message_input,
    require_tools, uuid, wait_state,
};

pub(super) const TIER_URI: &str = "https://agents.vymalo.com/a2a/extensions/access-tier/v1";
const EVERY: Duration = Duration::from_secs(2);

struct Config {
    rpc: Rpc,
    tiered: String,
    coder: String,
    timeout: u64,
}

impl Config {
    fn of(env: &Env) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let tiered = format!("http://127.0.0.1:{}", env.or("MOCK_TIERED_PORT", "8089"));
        let coder = format!("http://127.0.0.1:{}", env.or("MOCK_AGENT_PORT", "8081"));
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            tiered: env.url("MOCK_TIERED_URL", &tiered),
            coder: env.url("MOCK_CODER_URL", &coder),
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }

    /// One run (one message) on `thread`, to its end, naming `tier` when there is one.
    fn run_agui(
        &self,
        agent: &str,
        thread: &str,
        text: &str,
        tier: &str,
    ) -> Result<(String, Reply)> {
        let props = if tier.is_empty() {
            "{}".to_string()
        } else {
            jq(
                &[
                    "-n",
                    "--arg",
                    "t",
                    tier,
                    r#"if $t == "null" then {"vymalo.tier": null} else {"vymalo.tier": $t} end"#,
                ],
                "",
            )?
            .1
        };
        let input = message_input(thread, text, &props)?;
        let reply = self.rpc.frames(
            "runAgent",
            &[Arg::Text("agentId", agent), Arg::Json("body", &input)],
            Some(self.timeout),
        )?;
        Ok((frames_code(&reply), reply))
    }

    fn wait(&self, thread: &str) -> Result<String> {
        wait_state(&self.rpc, thread, EVERY, self.timeout)
    }

    fn log(&self, thread: &str) -> Result<String> {
        self.rpc.export_or(thread, r#"{"events":[]}"#)
    }

    /// For each SendStreamingMessage whose text holds `text`, `<tier or ->|<activated by the header:
    /// yes or no>|<by the message: yes or no>`, one line each, oldest first (WireMock's journal is
    /// newest first: reversed; a header name in any case).
    fn sent(&self, url: &str, text: &str) -> Result<Vec<String>> {
        let journal = fetch(&format!("{url}/__admin/requests"))?;
        let (_, lines) = jq(
            &[
                "-r",
                "--arg",
                "t",
                text,
                "--arg",
                "u",
                TIER_URI,
                r#"[.requests[] | .request as $r | ($r.body | fromjson? // {}) as $b
     | select($b.method == "SendStreamingMessage" and ([$b.params.message.parts[]?.text // ""] | join(" ") | contains($t)))
     | (($b.params.message.metadata[$u].tier) // "-") + "|"
       + (if ([$r.headers | to_entries[] | select(.key | ascii_downcase == "a2a-extensions") | .value
              | if type == "array" then join(",") else tostring end] | join(",") | contains($u)) then "yes" else "no" end) + "|"
       + (if (($b.params.message.extensions // []) | index($u)) != null then "yes" else "no" end)] | reverse | .[]"#,
            ],
            &journal,
        )?;
        Ok(lines.lines().map(String::from).collect())
    }
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "tier e2e")
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env)?;
    require_tools(&["curl", "jq"])?;

    let agents = listed_agents(&config.rpc)?;
    for a in ["mock-tiered", "mock-coder"] {
        if !format!(" {agents} ").contains(&format!(" {a} ")) {
            eprintln!(
                "the agent '{a}' is not listed by listAgents (it lists: {}): is this the app profile of compose.yaml, with dev/agents.yaml?",
                if agents.is_empty() { "none" } else { &agents }
            );
            return Err(Stop(2).into());
        }
    }
    sheet.ok("listAgents lists mock-tiered and mock-coder");
    empty_journal(sheet, &config.tiered)?;
    empty_journal(sheet, &config.coder)?;
    let nonce = uuid()?;

    what_the_web_reads(&config, sheet)?;
    let thread = uuid()?;
    a_message_at_plan(&config, sheet, &thread, &nonce)?;
    the_next_messages(&config, sheet, &thread, &nonce)?;
    refused_tiers(&config, sheet, &nonce)
}

fn what_the_web_reads(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the capabilities and the cap");
    let caps = |agent: &str| {
        config
            .rpc
            .call("getAgentCapabilities", &[Arg::Text("agentId", agent)])
    };
    let (_, tiered) = jq(
        &["-cS", "--arg", "u", TIER_URI, ".custom[$u]"],
        &caps("mock-tiered")?.body,
    )?;
    sheet.expect(
        "mock-tiered: custom[access-tier/v1] has the four tiers, lowest first, and the default",
        &tiered,
        r#"{"default":"auto","tiers":["plan","edits","auto","bypass"]}"#,
    );
    let (_, plain) = jq(
        &["-r", "--arg", "u", TIER_URI, "(.custom // {}) | has($u)"],
        &caps("mock-coder")?.body,
    )?;
    sheet.expect(
        "mock-coder: its card does not list the extension, so the key is not there",
        &plain,
        "false",
    );
    sheet.expect(
        "getMe: the user's roles set no cap, so no maxTier",
        &jqr("(.maxTier != null)", &config.rpc.call("getMe", &[])?.body)?,
        "false",
    );
    Ok(())
}

fn a_message_at_plan(config: &Config, sheet: &mut Sheet, thread: &str, nonce: &str) -> Result<()> {
    sheet.say("== mock-tiered: plan, then bypass on the next message, then none");
    let (status, _) = config.run_agui(
        "mock-tiered",
        thread,
        &format!("fix the test, plan ({nonce})"),
        "plan",
    )?;
    sheet.expect(
        "runAgent mock-tiered naming plan answers 200",
        &status,
        "200",
    );
    sheet.expect("the thread ends done", &config.wait(thread)?, "done");
    let export = config.log(thread)?;
    sheet.expect(
        "the log: the user_message holds the tier",
        &jqr(
            r#"[.events[] | select(.kind == "user_message") | .data.tier // "-"] | first // "-""#,
            &export,
        )?,
        "plan",
    );
    sheet.expect(
        "the log: one agent_status holds the tier the agent echoed",
        &jqr(r#"[.events[] | select(.kind == "agent_status" and (.data | has("tier"))) | .data.tier] | join(",")"#, &export)?,
        "plan",
    );
    sheet.expect(
        "the log: the agent's last words say the tier it worked under",
        &jqr(r#"[.events[] | select(.kind == "agent_status" and .data.status == "completed") | .data.detail] | first // """#, &export)?,
        "Worked under the tier: plan.",
    );
    let frames = config.rpc.log_of(thread)?;
    sheet.expect(
        "AG-UI: the user message's START says the tier in vymalo.tier",
        &jqr(r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "user") | .metadata["vymalo.tier"] // "-"] | first // "-""#, &frames)?,
        "plan",
    );
    sheet.expect(
        "mock-tiered was sent the tier in the message's metadata, with the header and message.extensions",
        &config.sent(&config.tiered, nonce)?.join(","),
        "plan|yes|yes",
    );
    Ok(())
}

fn the_next_messages(config: &Config, sheet: &mut Sheet, thread: &str, nonce: &str) -> Result<()> {
    let tiers = r#"[.events[] | select(.kind == "user_message") | .data.tier // "-"] | join(",")"#;
    // A second message of the same thread names its own tier.
    let (status, _) = config.run_agui(
        "mock-tiered",
        thread,
        &format!("now merge it, bypass ({nonce})"),
        "bypass",
    )?;
    sheet.expect("a second message naming bypass answers 200", &status, "200");
    sheet.expect("the thread ends done again", &config.wait(thread)?, "done");
    sheet.expect(
        "the log: each message has its own tier, plan then bypass",
        &jqr(tiers, &config.log(thread)?)?,
        "plan,bypass",
    );
    sheet.expect(
        "mock-tiered was sent plan, then bypass",
        &config.sent(&config.tiered, nonce)?.join(","),
        "plan|yes|yes,bypass|yes|yes",
    );

    // A message that names none activates nothing.
    let (status, _) = config.run_agui(
        "mock-tiered",
        thread,
        &format!("and a last thing, no tier ({nonce})"),
        "",
    )?;
    sheet.expect("a third message naming no tier answers 200", &status, "200");
    sheet.expect(
        "the thread ends done a third time",
        &config.wait(thread)?,
        "done",
    );
    sheet.expect(
        "the log: the third message names no tier (a tier is not carried over)",
        &jqr(tiers, &config.log(thread)?)?,
        "plan,bypass,-",
    );
    sheet.expect(
        "mock-tiered was sent no tier and no activation for it",
        &config.sent(&config.tiered, nonce)?.join(","),
        "plan|yes|yes,bypass|yes|yes,-|no|no",
    );
    Ok(())
}

fn refused_tiers(config: &Config, sheet: &mut Sheet, nonce: &str) -> Result<()> {
    sheet.say("== a tier that is refused writes nothing");
    let bad_thread = uuid()?;
    let (status, reply) = config.run_agui(
        "mock-tiered",
        &bad_thread,
        &format!("fix the test ({nonce})"),
        "yolo",
    )?;
    sheet.expect("a word that is not a tier is refused", &status, "refused");
    sheet.expect(
        "its detail names the key and the words",
        &error_detail(&reply.body)?,
        "vymalo.tier must be one of plan, edits, auto, bypass",
    );
    let plain_thread = uuid()?;
    let (status, reply) = config.run_agui(
        "mock-coder",
        &plain_thread,
        &format!("add a health endpoint ({nonce})"),
        "plan",
    )?;
    sheet.expect(
        "a tier for an agent whose card does not list the extension is refused",
        &status,
        "refused",
    );
    sheet.expect(
        "its detail says the agent does not take it",
        &error_detail(&reply.body)?,
        "this agent does not take the tier 'plan'",
    );
    for t in [&bad_thread, &plain_thread] {
        sheet.expect(
            &format!("no thread was created for {t}"),
            &config
                .rpc
                .status("getThread", &[Arg::Text("threadId", t)])?,
            "404",
        );
    }
    sheet.expect(
        "mock-agent was sent nothing",
        &config.sent(&config.coder, nonce)?.len().to_string(),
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
            ("MOCK_TIERED_URL", base),
            ("MOCK_CODER_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"mock-tiered"},{"id":"mock-coder"}]"#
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
                .any(|l| l.starts_with("FAIL mock-tiered: custom"))
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("tier e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        // Without an answer to listAgents there is no scenario: exit 2, as the script.
        assert_eq!(run(&env(&silent()?), &mut Sheet::new())?, 2);
        assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
        Ok(())
    }
}
