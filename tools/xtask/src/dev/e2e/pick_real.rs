//! A message's model pick AND reasoning level against the REAL adam agent (model-pick/v1 and
//! reasoning/v1, ADR 0086, docs/api/model-pick-v1.md): the `chat` agent's live card lists the choices
//! `MODEL_ALIASES_FILE` gives it and the reasoning levels it declares, the agent list carries them, a
//! thread's default and a message's pick both reach the model the alias names and the wire the level
//! names, and a pick the card does not offer is refused before anything is written or sent.
//!
//! `cargo xtask dev e2e pick-real` needs the `app` profile. The agent is `chat` (dev/agents.yaml), an
//! adam-agent over dev/agents/chat/agent on the pinned adam image (compose.yaml `x-adam-image`).
//! compose.yaml mounts dev/model-profiles.json as its `MODEL_ALIASES_FILE`, which declares the chat's
//! own model `mock-persona`, two aliases it offers, `mock-persona-one` and `mock-persona-two`, and the
//! chat's reasoning levels (`low`, `medium`, `high`, default `medium`). The scripted model
//! (dev/wiremock/model, ours) answers each alias with "I answered as <model>."
//! (persona-picked*.json), so the journal of `mock-model` says which model and level each run asked for.
//!
//! The checks:
//! * the chat's live card lists reasoning/v1 once, with those efforts and that default; the
//!   researcher's card (no profiles file) lists none;
//! * listAgents lists chat with the aliases and the levels, and researcher with no pick at all;
//! * a first message that names nothing is answered by the chat's own model;
//! * patchThread makes `mock-persona-one` the thread's default, and the log holds it as the pick;
//! * a message that names `mock-persona-two` wins over the thread's default;
//! * an alias the card does not offer is `model_not_offered`: no thread, and the model got nothing;
//! * `high` reaches the model as `"reasoning_effort": "high"`, and a thread default of `low` as
//!   `"low"`;
//! * `max` is `reasoning_not_offered`: no thread, and the model got nothing.
//!
//! (The old Problem carried the offered list in `offered`; an RPC error keeps only the code and the
//! message.) It EMPTIES the request journal of `mock-model` first. Variables: `BASE_URL`, `EDGE_PORT`
//! (8080), `AUTH_EMAIL`, `CHAT_URL`, `CHAT_PORT` (8097), `CHAT_TOKEN`, `RESEARCHER_URL`,
//! `RESEARCHER_PORT` (8098), `RESEARCHER_TOKEN`, `MOCK_MODEL_URL`, `MOCK_MODEL_PORT` (8094),
//! `TIMEOUT` (120), `RPC_TIMEOUT` (60).

use std::time::Duration;

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, error_code};
use super::{
    Env, Sheet, agent_card, empty_journal, fetch, finished, jq, jqr, require_agents, require_tools,
    run_message, uuid, wait_state,
};

const REASONING_URI: &str = "https://agents.vymalo.com/a2a/extensions/reasoning/v1";
const EVERY: Duration = Duration::from_secs(2);

struct Config {
    rpc: Rpc,
    model: String,
    chat: String,
    chat_token: String,
    researcher: String,
    researcher_token: String,
    timeout: u64,
}

impl Config {
    fn of(env: &Env) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let model = format!("http://127.0.0.1:{}", env.or("MOCK_MODEL_PORT", "8094"));
        let chat = format!("http://127.0.0.1:{}", env.or("CHAT_PORT", "8097"));
        let researcher = format!("http://127.0.0.1:{}", env.or("RESEARCHER_PORT", "8098"));
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            model: env.url("MOCK_MODEL_URL", &model),
            chat: env.url("CHAT_URL", &chat),
            chat_token: env.or("CHAT_TOKEN", "dev-chat-token"),
            researcher: env.url("RESEARCHER_URL", &researcher),
            researcher_token: env.or("RESEARCHER_TOKEN", "dev-researcher-token"),
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }

    fn run_agui(&self, thread: &str, text: &str, props: &str) -> Result<(String, Reply)> {
        run_message(&self.rpc, "chat", thread, text, props, self.timeout)
    }

    fn wait(&self, thread: &str) -> Result<String> {
        wait_state(&self.rpc, thread, EVERY, self.timeout)
    }

    fn journal(&self) -> Result<String> {
        fetch(&format!("{}/__admin/requests", self.model))
    }

    /// The `model` of every model request whose body holds `text` and whose model is one of the
    /// persona models (the title and description tasks use the same mock with their own models, and
    /// their prompt holds the conversation too), oldest first.
    fn models_sent(&self, text: &str) -> Result<Vec<String>> {
        let (_, lines) = jq(
            &[
                "-r",
                "--arg",
                "t",
                text,
                r#"[.requests[] | .request.body as $b | ($b | fromjson? // {}) as $j
     | select(($b // "") | contains($t))
     | ($j.model // "-") | select(startswith("mock-persona"))] | reverse | .[]"#,
            ],
            &self.journal()?,
        )?;
        Ok(lines.lines().map(String::from).collect())
    }

    /// The first body of a model request whose messages hold `text` and whose model is `model`,
    /// empty when there is none.
    fn first_body(&self, text: &str, model: &str) -> Result<String> {
        let (_, lines) = jq(
            &[
                "-c",
                "--arg",
                "t",
                text,
                "--arg",
                "m",
                model,
                r#"[.requests[] | (.request.body | fromjson? // {})
     | select(((.messages // []) | tostring) | contains($t))
     | select((.model // "-") == $m)] | reverse | .[]"#,
            ],
            &self.journal()?,
        )?;
        Ok(lines.lines().next().unwrap_or_default().to_string())
    }

    /// The detail of the thread's last completed agent status, empty when there is none.
    fn last_words(&self, thread: &str) -> Result<String> {
        jqr(
            r#"[.events[] | select(.kind == "agent_status" and .data.status == "completed") | .data.detail] | last // """#,
            &self.rpc.export(thread)?.body,
        )
    }

    /// The pick of each user_message of the thread, as JSON (null when a message names none).
    fn picks(&self, thread: &str) -> Result<String> {
        let (ok, out) = jq(
            &[
                "-cS",
                r#"[.events[] | select(.kind == "user_message") | .data.pick // null]"#,
            ],
            &self.rpc.export(thread)?.body,
        )?;
        Ok(if ok { out } else { format!("{out}[]") })
    }

    fn patch(&self, thread: &str, change: &str) -> Result<String> {
        self.rpc.status(
            "patchThread",
            &[Arg::Text("threadId", thread), Arg::Json("body", change)],
        )
    }
}

/// The `reasoning_effort` adam sent with a request (`-` when it sent none).
fn effort_of(request: &str) -> Result<String> {
    let (ok, out) = jq(&["-r", r#".reasoning_effort // "-""#], request)?;
    Ok(if ok { out } else { format!("{out}-") })
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "pick (real adam) e2e")
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env)?;
    require_tools(&["curl", "jq"])?;
    require_agents(&config.rpc, &["chat"])?;
    sheet.ok("listAgents lists chat");
    empty_journal(sheet, &config.model)?;
    let nonce = uuid()?;

    the_cards(&config, sheet)?;
    what_the_web_reads(&config, sheet)?;
    let thread = uuid()?;
    the_chats_own_model(&config, sheet, &thread, &nonce)?;
    the_threads_default(&config, sheet, &thread, &nonce)?;
    the_messages_pick(&config, sheet, &thread, &nonce)?;
    a_refused_pick(&config, sheet, &nonce)?;
    the_levels(&config, sheet)?;
    a_refused_level(&config, sheet)
}

fn the_cards(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the chat's live card lists reasoning/v1 with the levels and the default of dev/model-profiles.json");
    let (chat_card, said) = agent_card(&config.chat, &config.chat_token)?;
    sheet.check(
        !chat_card.is_empty(),
        "the chat's card was read",
        &format!(
            "the chat's card was not read from {}/.well-known/agent-card.json: {said}",
            config.chat
        ),
    );
    let ask = |flag: &str, program: &str, card: &str| -> Result<String> {
        Ok(jq(&[flag, "--arg", "u", REASONING_URI, program], card)?.1)
    };
    let listed = r#"[.. | objects | select((.uri? // "") == $u)] | length"#;
    sheet.expect(
        "the chat's card lists reasoning/v1 exactly once",
        &ask("-r", listed, &chat_card)?,
        "1",
    );
    sheet.expect(
        "its params.efforts are the three levels of the mock-persona profile, lowest first",
        &ask("-c", r#"[.. | objects | select((.uri? // "") == $u) | (.params.efforts? // [])] | first // []"#, &chat_card)?,
        r#"["low","medium","high"]"#,
    );
    sheet.expect(
        "its params.default is the profile's own level, medium",
        &ask("-r", r#"[.. | objects | select((.uri? // "") == $u) | (.params.default? // "-")] | first // "-""#, &chat_card)?,
        "medium",
    );
    sheet.say("== an agent whose card declares no levels");
    let (card, said) = agent_card(&config.researcher, &config.researcher_token)?;
    sheet.check(
        !card.is_empty(),
        "the researcher's card was read",
        &format!(
            "the researcher's card was not read from {}/.well-known/agent-card.json: {said}",
            config.researcher
        ),
    );
    sheet.expect(
        "the researcher's card does not list reasoning/v1",
        &ask("-r", listed, &card)?,
        "0",
    );
    Ok(())
}

fn what_the_web_reads(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the agent list carries the chat's choices and levels from its live card");
    let listed = config.rpc.call("listAgents", &[])?;
    let agents = if listed.ok() {
        listed.body
    } else {
        "[]".into()
    };
    sheet.expect(
        "chat: its whole pick — the two aliases of MODEL_ALIASES_FILE, the agent's own model and its levels (adam names them now: defaultModel, defaultEfforts), and the default of the mock-persona profile",
        &jq(&["-cS", r#"[.[] | select(.id == "chat") | .pick] | first"#], &agents)?.1,
        r#"{"defaultEfforts":["low","medium","high"],"defaultModel":"mock-persona","effortDefault":"medium","efforts":["low","medium","high"],"models":[{"id":"mock-persona-one","label":"mock-persona-one"},{"id":"mock-persona-two","label":"mock-persona-two"}]}"#,
    );
    sheet.expect(
        "researcher: it sets no MODEL_ALIASES_FILE, so its card lists neither extension and the web draws no chip",
        &jqr(r#"[.[] | select(.id == "researcher")][0] | (.pick != null)"#, &agents)?,
        "false",
    );
    Ok(())
}

/// A first message names nothing: the chat's own model answers.
fn the_chats_own_model(
    config: &Config,
    sheet: &mut Sheet,
    thread: &str,
    nonce: &str,
) -> Result<()> {
    sheet.say("== a message that names no pick is answered by the chat's own model");
    let (status, _) = config.run_agui(thread, &format!("hello there ({nonce})"), "{}")?;
    sheet.expect("runAgent chat answers 200", &status, "200");
    sheet.expect("the thread ends done", &config.wait(thread)?, "done");
    sheet.expect(
        "mock-model was asked with the chat's own model, mock-persona",
        &config.models_sent(nonce)?.join(","),
        "mock-persona",
    );
    Ok(())
}

fn the_threads_default(
    config: &Config,
    sheet: &mut Sheet,
    thread: &str,
    nonce: &str,
) -> Result<()> {
    sheet.say("== the thread's default reaches the model, and the log");
    // patchThread answers a Thread, which has no `model` member: the steps below read the default
    // from what reaches the model.
    sheet.expect(
        "patchThread naming mock-persona-one answers 200",
        &config.patch(thread, r#"{"model":"mock-persona-one"}"#)?,
        "200",
    );
    let (status, _) = config.run_agui(
        thread,
        &format!("and now with the thread's default ({nonce})"),
        "{}",
    )?;
    sheet.expect(
        "a second message that names no pick answers 200",
        &status,
        "200",
    );
    sheet.expect("the thread ends done again", &config.wait(thread)?, "done");
    sheet.expect(
        "mock-model was asked with the thread's default, mock-persona-one",
        &config.models_sent(nonce)?.join(","),
        "mock-persona,mock-persona-one",
    );
    sheet.expect(
        "the agent's words name the model it was told",
        &config.last_words(thread)?,
        "I answered as mock-persona-one.",
    );
    sheet.expect(
        "the log: the second message's pick is the thread's default",
        &config.picks(thread)?,
        r#"[null,{"model":"mock-persona-one"}]"#,
    );
    Ok(())
}

fn the_messages_pick(config: &Config, sheet: &mut Sheet, thread: &str, nonce: &str) -> Result<()> {
    sheet.say("== a message's pick wins over the thread's default");
    let (status, _) = config.run_agui(
        thread,
        &format!("take the other one ({nonce})"),
        r#"{"vymalo.model":"mock-persona-two"}"#,
    )?;
    sheet.expect(
        "a third message naming mock-persona-two answers 200",
        &status,
        "200",
    );
    sheet.expect(
        "the thread ends done a third time",
        &config.wait(thread)?,
        "done",
    );
    sheet.expect(
        "mock-model was asked with mock-persona-two, not the thread's default",
        &config.models_sent(nonce)?.join(","),
        "mock-persona,mock-persona-one,mock-persona-two",
    );
    sheet.expect(
        "the agent's words name the model the message picked",
        &config.last_words(thread)?,
        "I answered as mock-persona-two.",
    );
    sheet.expect(
        "the log: each message has its own pick, the third naming the message's",
        &config.picks(thread)?,
        r#"[null,{"model":"mock-persona-one"},{"model":"mock-persona-two"}]"#,
    );
    Ok(())
}

fn a_refused_pick(config: &Config, sheet: &mut Sheet, nonce: &str) -> Result<()> {
    sheet.say("== a pick the card does not offer is refused, with the offered list");
    let thread = uuid()?;
    let (status, reply) = config.run_agui(
        &thread,
        &format!("something else please ({nonce})"),
        r#"{"vymalo.model":"mock-persona-three"}"#,
    )?;
    sheet.expect(
        "an alias the card does not offer is refused",
        &status,
        "refused",
    );
    sheet.expect(
        "its code is model_not_offered",
        &error_code(&reply.body)?,
        "model_not_offered",
    );
    sheet.expect(
        "no thread was created",
        &config
            .rpc
            .status("getThread", &[Arg::Text("threadId", &thread)])?,
        "404",
    );
    let three = config
        .models_sent(nonce)?
        .iter()
        .filter(|m| m.contains("mock-persona-three"))
        .count();
    sheet.expect(
        "the model was sent nothing for the refused pick",
        &three.to_string(),
        "0",
    );
    Ok(())
}

/// A reasoning level the message names, then the thread's default level.
fn the_levels(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== a message's reasoning level reaches the model");
    let high = uuid()?;
    let thread = uuid()?;
    let (status, _) = config.run_agui(
        &thread,
        &format!("think this through ({high})"),
        r#"{"vymalo.reasoningEffort":"high"}"#,
    )?;
    sheet.expect("a first message naming high answers 200", &status, "200");
    sheet.expect("its thread ends done", &config.wait(&thread)?, "done");
    let called = |body: &str| if body.is_empty() { "no" } else { "yes" };
    sheet.expect(
        "the model was called for that turn",
        called(&config.first_body(&high, "mock-persona")?),
        "yes",
    );
    sheet.expect(
        "its request carries the level on the wire: reasoning_effort high",
        &effort_of(&config.first_body(&high, "mock-persona")?)?,
        "high",
    );
    sheet.expect(
        "the log: the message's pick is the level it named",
        &config.picks(&thread)?,
        r#"[{"reasoningEffort":"high"}]"#,
    );

    sheet.say("== the thread's default reasoning level reaches the model, and the log");
    // Likewise `reasoningEffort`: the steps below read the level from what reaches the model.
    sheet.expect(
        "patchThread naming low answers 200",
        &config.patch(&thread, r#"{"reasoningEffort":"low"}"#)?,
        "200",
    );
    let low = uuid()?;
    let (status, _) = config.run_agui(
        &thread,
        &format!("and now the thread's level ({low})"),
        "{}",
    )?;
    sheet.expect(
        "a second message that names no level answers 200",
        &status,
        "200",
    );
    sheet.expect("the thread ends done again", &config.wait(&thread)?, "done");
    sheet.expect(
        "the model was called for that turn",
        called(&config.first_body(&low, "mock-persona")?),
        "yes",
    );
    sheet.expect(
        "its request carries the thread's default: reasoning_effort low",
        &effort_of(&config.first_body(&low, "mock-persona")?)?,
        "low",
    );
    sheet.expect(
        "the log: the second message's pick is the thread's default level",
        &config.picks(&thread)?,
        r#"[{"reasoningEffort":"high"},{"reasoningEffort":"low"}]"#,
    );
    Ok(())
}

fn a_refused_level(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== a reasoning level the card does not offer is refused, with the offered levels");
    let nonce = uuid()?;
    let thread = uuid()?;
    let (status, reply) = config.run_agui(
        &thread,
        &format!("think as hard as you can ({nonce})"),
        r#"{"vymalo.reasoningEffort":"max"}"#,
    )?;
    sheet.expect(
        "a level the card does not offer is refused",
        &status,
        "refused",
    );
    sheet.expect(
        "its code is reasoning_not_offered",
        &error_code(&reply.body)?,
        "reasoning_not_offered",
    );
    sheet.expect(
        "no thread was created",
        &config
            .rpc
            .status("getThread", &[Arg::Text("threadId", &thread)])?,
        "404",
    );
    sheet.expect(
        "the model was sent nothing for the refused level",
        &config.models_sent(&nonce)?.len().to_string(),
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
            ("MOCK_MODEL_URL", base),
            ("CHAT_URL", base),
            ("RESEARCHER_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"chat"}]"#
            } else {
                "{}"
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &mut sheet)?, 1);
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("pick (real adam) e2e FAILED")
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
