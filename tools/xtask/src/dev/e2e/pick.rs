//! A message's model and reasoning effort (model-pick/v1 and adam's reasoning/v1, ADR 0086,
//! docs/api/model-pick-v1.md): the agent list carries what the live card offers; a run that names a
//! pick in `forwardedProps` is checked against the card, logged on the `user_message`, and sent to the
//! agent under the extension's URI with the extension activated; a pick the card does not offer, or a
//! value that is not one, is refused before anything is written.
//!
//! `cargo xtask dev e2e pick` needs the `app` profile. The agent is `mock-pick` (dev/agents.yaml), a
//! WireMock A2A agent (dev/wiremock/pick, ours): its card lists model-pick/v1 with the neutral aliases
//! `alias-a` and `alias-b` (default `alias-a`) and reasoning/v1 with `low` and `high` (default `low`);
//! a request that activates the extensions and names both is answered with both echoed. The plain
//! agent is `mock-coder` (`mock-agent`), whose card lists neither extension.
//!
//! The checks:
//! * listAgents lists mock-pick with `pick` = its two models and two efforts with their defaults, and
//!   mock-coder with no `pick` at all;
//! * a run naming `alias-b` and `high` is accepted, its thread ends `done`; the log has the pick on the
//!   `user_message` and the agent's words name it; mock-pick was sent both members under each URI,
//!   with the `A2A-Extensions` header and `message.extensions` activating both;
//! * a second message names only `alias-a` and activates only the model; a third names none, carries
//!   no member and activates nothing;
//! * `alias-c`, the level `max` and a model for mock-coder are refused with `model_not_offered` /
//!   `reasoning_not_offered`: no thread, and the agent got nothing (the old Problem carried the offered
//!   list in `offered`; an RPC error keeps only the code and the message);
//! * `Alias B` is a 400, not an alias of the contract's alphabet.
//!
//! It EMPTIES the request journals of `mock-pick` and `mock-agent` first. Variables: `BASE_URL`,
//! `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com), `MOCK_PICK_URL`, `MOCK_PICK_PORT` (8103),
//! `MOCK_CODER_URL`, `MOCK_AGENT_PORT` (8081), `TIMEOUT` (120), `RPC_TIMEOUT` (60). The orchestrator
//! side is also `picks.rs` of the app and the surface.

use std::time::Duration;

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, error_code, error_detail};
use super::{
    Env, Sheet, empty_journal, fetch, finished, jq, jqr, require_agents, require_tools,
    run_message, uuid, wait_state,
};

const MODEL_URI: &str = "https://agents.vymalo.com/a2a/extensions/model-pick/v1";
const EFFORT_URI: &str = "https://agents.vymalo.com/a2a/extensions/reasoning/v1";
const EVERY: Duration = Duration::from_secs(2);
const PICKS: &str = r#"[.events[] | select(.kind == "user_message") | .data.pick // null]"#;

struct Config {
    rpc: Rpc,
    pick_agent: String,
    coder: String,
    timeout: u64,
}

impl Config {
    fn of(env: &Env) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let pick_agent = format!("http://127.0.0.1:{}", env.or("MOCK_PICK_PORT", "8103"));
        let coder = format!("http://127.0.0.1:{}", env.or("MOCK_AGENT_PORT", "8081"));
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            pick_agent: env.url("MOCK_PICK_URL", &pick_agent),
            coder: env.url("MOCK_CODER_URL", &coder),
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }

    fn run_agui(
        &self,
        agent: &str,
        thread: &str,
        text: &str,
        props: &str,
    ) -> Result<(String, Reply)> {
        run_message(&self.rpc, agent, thread, text, props, self.timeout)
    }

    fn wait(&self, thread: &str) -> Result<String> {
        wait_state(&self.rpc, thread, EVERY, self.timeout)
    }

    fn log(&self, thread: &str) -> Result<String> {
        self.rpc.export_or(thread, r#"{"events":[]}"#)
    }

    /// For each SendStreamingMessage whose text holds `text`, `<model or ->|<effort or ->|<model
    /// activated by the header>|<effort activated by the header>|<model in message.extensions>|
    /// <effort in message.extensions>`, one line each, oldest first.
    fn sent(&self, url: &str, text: &str) -> Result<Vec<String>> {
        let journal = fetch(&format!("{url}/__admin/requests"))?;
        let (_, lines) = jq(
            &[
                "-r",
                "--arg",
                "t",
                text,
                "--arg",
                "m",
                MODEL_URI,
                "--arg",
                "e",
                EFFORT_URI,
                r#"def on($uri):
      [.headers | to_entries[] | select(.key | ascii_downcase == "a2a-extensions") | .value
       | if type == "array" then join(",") else tostring end] | join(",") | contains($uri);
    [.requests[] | .request as $r | ($r.body | fromjson? // {}) as $b
     | select($b.method == "SendStreamingMessage" and ([$b.params.message.parts[]?.text // ""] | join(" ") | contains($t)))
     | (($b.params.message.metadata[$m].model) // "-") + "|"
       + (($b.params.message.metadata[$e].effort) // "-") + "|"
       + (if ($r | on($m)) then "yes" else "no" end) + "|"
       + (if ($r | on($e)) then "yes" else "no" end) + "|"
       + (if (($b.params.message.extensions // []) | index($m)) != null then "yes" else "no" end) + "|"
       + (if (($b.params.message.extensions // []) | index($e)) != null then "yes" else "no" end)] | reverse | .[]"#,
            ],
            &journal,
        )?;
        Ok(lines.lines().map(String::from).collect())
    }
}

/// `jq -cS <program>`, what a script compared a whole value with.
fn compact(program: &str, input: &str) -> Result<String> {
    Ok(jq(&["-cS", program], input)?.1)
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "pick e2e")
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env)?;
    require_tools(&["curl", "jq"])?;
    require_agents(&config.rpc, &["mock-pick", "mock-coder"])?;
    sheet.ok("listAgents lists mock-pick and mock-coder");
    empty_journal(sheet, &config.pick_agent)?;
    empty_journal(sheet, &config.coder)?;
    let nonce = uuid()?;

    what_the_web_reads(&config, sheet)?;
    let thread = uuid()?;
    a_named_pick(&config, sheet, &thread, &nonce)?;
    the_next_messages(&config, sheet, &thread, &nonce)?;
    refused_picks(&config, sheet, &nonce)
}

fn what_the_web_reads(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the agent list carries what the live card offers");
    let listed = config.rpc.call("listAgents", &[])?;
    let agents = if listed.ok() {
        listed.body
    } else {
        "[]".into()
    };
    sheet.expect(
        "mock-pick: pick is the two neutral aliases and the two levels, with the agent's own defaults",
        &compact(r#"[.[] | select(.id == "mock-pick") | .pick][0]"#, &agents)?,
        r#"{"effortDefault":"low","efforts":["low","high"],"modelDefault":"alias-a","models":[{"id":"alias-a","label":"Alias A"},{"id":"alias-b","label":"Alias B"}]}"#,
    );
    sheet.expect(
        "mock-coder: its card lists neither extension, so there is no pick member and the web draws no chip",
        &jqr(r#"[.[] | select(.id == "mock-coder")][0] | (.pick != null)"#, &agents)?,
        "false",
    );
    Ok(())
}

fn a_named_pick(config: &Config, sheet: &mut Sheet, thread: &str, nonce: &str) -> Result<()> {
    sheet.say("== mock-pick: alias-b and high, then alias-a alone, then none");
    let (status, _) = config.run_agui(
        "mock-pick",
        thread,
        &format!("fix the test, take your time ({nonce})"),
        r#"{"vymalo.model":"alias-b","vymalo.reasoningEffort":"high"}"#,
    )?;
    sheet.expect(
        "runAgent mock-pick naming alias-b and high answers 200",
        &status,
        "200",
    );
    sheet.expect("the thread ends done", &config.wait(thread)?, "done");
    let export = config.log(thread)?;
    sheet.expect(
        "the log: the user_message holds the resolved pick",
        &compact(
            r#"[.events[] | select(.kind == "user_message") | .data.pick // null] | first"#,
            &export,
        )?,
        r#"{"model":"alias-b","reasoningEffort":"high"}"#,
    );
    sheet.expect(
        "the log: the agent's last words name the alias and the level it was told",
        &jqr(r#"[.events[] | select(.kind == "agent_status" and .data.status == "completed") | .data.detail] | first // """#, &export)?,
        "Worked with the pick: alias-b, high.",
    );
    sheet.expect(
        "mock-pick was sent both members in the message's metadata, under each URI, with the header and message.extensions",
        &config.sent(&config.pick_agent, nonce)?.join(","),
        "alias-b|high|yes|yes|yes|yes",
    );
    Ok(())
}

fn the_next_messages(config: &Config, sheet: &mut Sheet, thread: &str, nonce: &str) -> Result<()> {
    // A second message of the same thread names only a model.
    let (status, _) = config.run_agui(
        "mock-pick",
        thread,
        &format!("now the other one ({nonce})"),
        r#"{"vymalo.model":"alias-a"}"#,
    )?;
    sheet.expect(
        "a second message naming only alias-a answers 200",
        &status,
        "200",
    );
    sheet.expect("the thread ends done again", &config.wait(thread)?, "done");
    sheet.expect(
        "the log: each message has its own pick, and the second names only the model",
        &compact(PICKS, &config.log(thread)?)?,
        r#"[{"model":"alias-b","reasoningEffort":"high"},{"model":"alias-a"}]"#,
    );
    sheet.expect(
        "mock-pick was sent alias-b with high, then alias-a with no effort activated",
        &config.sent(&config.pick_agent, nonce)?.join(","),
        "alias-b|high|yes|yes|yes|yes,alias-a|-|yes|no|yes|no",
    );

    // A third message names no pick: nothing is carried over.
    let (status, _) = config.run_agui(
        "mock-pick",
        thread,
        &format!("and a last thing, no preference ({nonce})"),
        "{}",
    )?;
    sheet.expect("a third message naming no pick answers 200", &status, "200");
    sheet.expect(
        "the thread ends done a third time",
        &config.wait(thread)?,
        "done",
    );
    sheet.expect(
        "the log: the third message names no pick (a pick is not carried over)",
        &compact(PICKS, &config.log(thread)?)?,
        r#"[{"model":"alias-b","reasoningEffort":"high"},{"model":"alias-a"},null]"#,
    );
    sheet.expect(
        "mock-pick was sent no member and no activation for the third",
        &config.sent(&config.pick_agent, nonce)?.join(","),
        "alias-b|high|yes|yes|yes|yes,alias-a|-|yes|no|yes|no,-|-|no|no|no|no",
    );
    Ok(())
}

fn refused_picks(config: &Config, sheet: &mut Sheet, nonce: &str) -> Result<()> {
    sheet.say("== a pick the card does not offer is refused, with the offered list");
    let mut threads = Vec::new();
    for (agent, text, props, refused, code_name, code) in [
        (
            "mock-pick",
            "deep please",
            r#"{"vymalo.model":"alias-c"}"#,
            "an alias the card does not offer is refused",
            "its code is model_not_offered",
            "model_not_offered",
        ),
        (
            "mock-pick",
            "think hard please",
            r#"{"vymalo.reasoningEffort":"max"}"#,
            "a level the card does not offer is refused",
            "its code is reasoning_not_offered",
            "reasoning_not_offered",
        ),
        (
            "mock-coder",
            "add a health endpoint",
            r#"{"vymalo.model":"alias-a"}"#,
            "a model for an agent whose card lists neither extension is refused",
            "its code is model_not_offered",
            "model_not_offered",
        ),
    ] {
        let thread = uuid()?;
        let (status, reply) =
            config.run_agui(agent, &thread, &format!("{text} ({nonce})"), props)?;
        sheet.expect(refused, &status, "refused");
        sheet.expect(code_name, &error_code(&reply.body)?, code);
        threads.push(thread);
    }

    let thread = uuid()?;
    let (status, reply) = config.run_agui(
        "mock-pick",
        &thread,
        &format!("the label, not the alias ({nonce})"),
        r#"{"vymalo.model":"Alias B"}"#,
    )?;
    sheet.expect(
        "a model that is not one of the contract's aliases is refused",
        &status,
        "refused",
    );
    sheet.expect(
        "its detail names the key and the alphabet",
        &error_detail(&reply.body)?,
        "vymalo.model must be 1 to 64 characters of a-z, 0-9, '.', '_' and '-'",
    );
    threads.push(thread);

    for t in &threads {
        sheet.expect(
            &format!("no thread was created for {t}"),
            &config
                .rpc
                .status("getThread", &[Arg::Text("threadId", t)])?,
            "404",
        );
    }
    sheet.expect(
        "mock-pick got no request for a refused pick",
        &config.sent(&config.pick_agent, nonce)?.len().to_string(),
        "3",
    );
    sheet.expect(
        "mock-coder was sent nothing",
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
            ("MOCK_PICK_URL", base),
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
                r#"[{"id":"mock-pick"},{"id":"mock-coder"}]"#
            } else {
                "{}"
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &mut sheet)?, 1);
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("pick e2e FAILED")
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
}
