//! The interface locale (locale/v1, ADR 0085, docs/api/locale-v1.md): a message that names a BCP 47
//! tag is sent to an agent whose card lists the extension, with the extension activated and the tag
//! in the message's metadata; a message that names none activates nothing and carries no member at
//! all; a tag that is not a tag is refused before anything is written; an agent whose card does not
//! list the extension gets the plain message it always got.
//!
//! `cargo xtask dev e2e locale` needs the `app` profile. The agent is `mock-locale`
//! (dev/agents.yaml), a WireMock A2A agent (dev/wiremock/locale, ours): its card lists locale/v1 with
//! `en-GB` as its own language; a request that activates the extension and names a tag is answered
//! with that tag in its words ("The interface reads in fr-FR, so I answer in it."). The plain agent is
//! `mock-coder` (`mock-agent`), whose card does not list the extension.
//!
//! The checks:
//! * getAgentCapabilities mock-locale has no custom[<uri>]: nothing in the interface draws a locale
//!   control;
//! * a run on mock-locale naming `fr-FR` is accepted, its thread ends `done`, the agent's last words
//!   name fr-FR, mock-locale was sent the tag in the message's metadata under the URI with the header
//!   and message.extensions; the tag is on the user_message and nowhere else in the log, and the
//!   AG-UI stream holds no `vymalo.locale` and no activity for it;
//! * a tag is carried as the client wrote it: `FR-FR` reaches the agent as `FR-FR`;
//! * a message of the thread naming none activates nothing and carries no member at all;
//! * `en_CM` and `klingon please` are 400 and write nothing;
//! * `fr-FR` to mock-coder is accepted (a hint never holds a message back) and mock-coder is sent the
//!   plain message.
//!
//! It EMPTIES the request journals of `mock-locale` and `mock-agent` first. Variables: `BASE_URL`,
//! `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com), `MOCK_LOCALE_URL`, `MOCK_LOCALE_PORT` (8101),
//! `MOCK_CODER_URL`, `MOCK_AGENT_PORT` (8081), `TIMEOUT` (120, the seconds to wait for a thread to
//! stop), `RPC_TIMEOUT` (60).

use std::time::Duration;

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, error_detail};
use super::{
    Env, Sheet, empty_journal, fetch, finished, jq, jqr, require_agents, require_tools,
    run_message, uuid, wait_state,
};

const LOCALE_URI: &str = "https://agents.vymalo.com/a2a/extensions/locale/v1";
const EVERY: Duration = Duration::from_secs(2);

struct Config {
    rpc: Rpc,
    localed: String,
    coder: String,
    timeout: u64,
}

impl Config {
    fn of(env: &Env) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let localed = format!("http://127.0.0.1:{}", env.or("MOCK_LOCALE_PORT", "8101"));
        let coder = format!("http://127.0.0.1:{}", env.or("MOCK_AGENT_PORT", "8081"));
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            localed: env.url("MOCK_LOCALE_URL", &localed),
            coder: env.url("MOCK_CODER_URL", &coder),
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }

    /// One run (one message) on `thread`, naming `tag` (a tag, or `null`) when there is one.
    fn run_agui(
        &self,
        agent: &str,
        thread: &str,
        text: &str,
        tag: &str,
    ) -> Result<(String, Reply)> {
        let props = if tag.is_empty() {
            "{}".to_string()
        } else {
            jq(
                &[
                    "-n",
                    "--arg",
                    "l",
                    tag,
                    r#"if $l == "null" then {"vymalo.locale": null} else {"vymalo.locale": $l} end"#,
                ],
                "",
            )?
            .1
        };
        run_message(&self.rpc, agent, thread, text, &props, self.timeout)
    }

    fn wait(&self, thread: &str) -> Result<String> {
        wait_state(&self.rpc, thread, EVERY, self.timeout)
    }

    fn log(&self, thread: &str) -> Result<String> {
        self.rpc.export_or(thread, r#"{"events":[]}"#)
    }

    /// For each SendStreamingMessage whose text holds `text`, `<tag or ->|<activated by the header:
    /// yes or no>|<by the message: yes or no>|<the URI is a key of the metadata: yes or no>`, one
    /// line each, oldest first.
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
                LOCALE_URI,
                r#"[.requests[] | .request as $r | ($r.body | fromjson? // {}) as $b
     | select($b.method == "SendStreamingMessage" and ([$b.params.message.parts[]?.text // ""] | join(" ") | contains($t)))
     | ((($b.params.message.metadata // {})[$u].locale) // "-") + "|"
       + (if ([$r.headers | to_entries[] | select(.key | ascii_downcase == "a2a-extensions") | .value
              | if type == "array" then join(",") else tostring end] | join(",") | contains($u)) then "yes" else "no" end) + "|"
       + (if (($b.params.message.extensions // []) | index($u)) != null then "yes" else "no" end) + "|"
       + (if (($b.params.message.metadata // {}) | has($u)) then "yes" else "no" end)] | reverse | .[]"#,
            ],
            &journal,
        )?;
        Ok(lines.lines().map(String::from).collect())
    }
}

/// How many objects of `export` hold a `locale` member (1 is what a hint leaves: the
/// user_message's data).
fn with_a_locale(export: &str) -> Result<String> {
    let (ok, out) = jq(
        &[r#"[.. | objects | select(has("locale"))] | length"#],
        export,
    )?;
    Ok(if ok { out } else { format!("{out}unknown") })
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "locale e2e")
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env)?;
    require_tools(&["curl", "jq"])?;
    require_agents(&config.rpc, &["mock-locale", "mock-coder"])?;
    sheet.ok("listAgents lists mock-locale and mock-coder");
    empty_journal(sheet, &config.localed)?;
    empty_journal(sheet, &config.coder)?;
    let nonce = uuid()?;

    the_capabilities(&config, sheet)?;
    let thread = uuid()?;
    a_named_locale(&config, sheet, &thread, &nonce)?;
    the_next_messages(&config, sheet, &thread, &nonce)?;
    refused_tags(&config, sheet, &nonce)?;
    a_card_without_it(&config, sheet, &nonce)
}

/// What the interface reads.
fn the_capabilities(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the capabilities document says nothing new");
    let caps = config.rpc.call(
        "getAgentCapabilities",
        &[Arg::Text("agentId", "mock-locale")],
    )?;
    let (_, has) = jq(
        &["-r", "--arg", "u", LOCALE_URI, "(.custom // {}) | has($u)"],
        &caps.body,
    )?;
    sheet.expect(
        "mock-locale: no custom[locale/v1] (the picker reads the deployment list, not the card)",
        &has,
        "false",
    );
    Ok(())
}

fn a_named_locale(config: &Config, sheet: &mut Sheet, thread: &str, nonce: &str) -> Result<()> {
    sheet.say("== mock-locale: fr-FR");
    let (status, _) = config.run_agui(
        "mock-locale",
        thread,
        &format!("corrige la page de connexion ({nonce})"),
        "fr-FR",
    )?;
    sheet.expect(
        "runAgent mock-locale naming fr-FR answers 200",
        &status,
        "200",
    );
    sheet.expect("the thread ends done", &config.wait(thread)?, "done");
    let export = config.log(thread)?;
    sheet.expect(
        "the log: the agent's last words name the tag it read",
        &jqr(r#"[.events[] | select(.kind == "agent_status" and .data.status == "completed") | .data.detail] | first // """#, &export)?,
        "The interface reads in fr-FR, so I answer in it.",
    );
    sheet.expect(
        "the log: the user_message records the tag (the log is the state)",
        &jqr(
            r#"[.events[] | select(.kind == "user_message") | .data.locale // "-"] | first // "-""#,
            &export,
        )?,
        "fr-FR",
    );
    sheet.expect(
        "the log: the tag is on the user_message and nowhere else",
        &with_a_locale(&export)?,
        "1",
    );
    let frames = config.rpc.log_of(thread)?;
    sheet.expect(
        "AG-UI: the user message's START carries no vymalo.locale",
        &jqr(r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "user") | .metadata["vymalo.locale"] // "-"] | first // "-""#, &frames)?,
        "-",
    );
    sheet.expect(
        "AG-UI: the user message's START is there, with its actor (the stream is not empty)",
        &jqr(r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "user") | (.metadata["vymalo.actor"] != null)] | first // "absent""#, &frames)?,
        "true",
    );
    sheet.expect(
        "AG-UI: no activity is emitted for a locale",
        &jqr(r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT") | (.activityType // "")] | map(select(contains("locale"))) | length"#, &frames)?,
        "0",
    );
    sheet.expect(
        "mock-locale was sent the tag in the message's metadata, with the header and message.extensions",
        &config.sent(&config.localed, nonce)?.join(","),
        "fr-FR|yes|yes|yes",
    );
    Ok(())
}

fn the_next_messages(config: &Config, sheet: &mut Sheet, thread: &str, nonce: &str) -> Result<()> {
    // A tag is carried as the client wrote it, and its subtags are matched case-insensitively.
    let (status, _) = config.run_agui(
        "mock-locale",
        thread,
        &format!("et la redirection ? ({nonce})"),
        "FR-FR",
    )?;
    sheet.expect("a second message naming FR-FR answers 200", &status, "200");
    sheet.expect("the thread ends done again", &config.wait(thread)?, "done");
    sheet.expect(
        "mock-locale was sent the tag as it was written",
        &config.sent(&config.localed, nonce)?.join(","),
        "fr-FR|yes|yes|yes,FR-FR|yes|yes|yes",
    );

    // A message that names none activates nothing and carries no member at all.
    let (status, _) = config.run_agui(
        "mock-locale",
        thread,
        &format!("and one more thing ({nonce})"),
        "",
    )?;
    sheet.expect(
        "a third message naming no locale answers 200",
        &status,
        "200",
    );
    sheet.expect(
        "the thread ends done a third time",
        &config.wait(thread)?,
        "done",
    );
    sheet.expect(
        "mock-locale was sent no tag and no activation, and the metadata has no member for the URI",
        &config.sent(&config.localed, nonce)?.join(","),
        "fr-FR|yes|yes|yes,FR-FR|yes|yes|yes,-|no|no|no",
    );
    let export = config.log(thread)?;
    sheet.expect(
        "the log: the three messages record two tags and no member for the one that names none",
        &with_a_locale(&export)?,
        "2",
    );
    sheet.expect(
        "the log: the message that named none has no locale member",
        &jqr(r#"[.events[] | select(.kind == "user_message") | (.data | has("locale"))] | join(",")"#, &export)?,
        "true,true,false",
    );
    Ok(())
}

fn refused_tags(config: &Config, sheet: &mut Sheet, nonce: &str) -> Result<()> {
    sheet.say("== a string that is not a tag is refused and writes nothing");
    let bad_thread = uuid()?;
    let (status, reply) = config.run_agui(
        "mock-locale",
        &bad_thread,
        &format!("fix the test ({nonce})"),
        "en_CM",
    )?;
    // A run refused before its stream opens has no HTTP status now: the 400 is `refused`.
    sheet.expect("en_CM is refused", &status, "refused");
    sheet.expect(
        "its detail names the key and an example",
        &error_detail(&reply.body)?,
        "vymalo.locale must be a BCP 47 language tag, for example en-GB",
    );
    let word_thread = uuid()?;
    let (status, _) = config.run_agui(
        "mock-locale",
        &word_thread,
        &format!("fix the test ({nonce})"),
        "klingon please",
    )?;
    sheet.expect("a word that is not a tag is refused", &status, "refused");
    for t in [&bad_thread, &word_thread] {
        sheet.expect(
            &format!("no thread was created for {t}"),
            &config
                .rpc
                .status("getThread", &[Arg::Text("threadId", t)])?,
            "404",
        );
    }
    sheet.expect(
        "mock-locale was sent nothing for a refused tag",
        &config.sent(&config.localed, nonce)?.len().to_string(),
        "3",
    );
    Ok(())
}

/// An agent that does not list the extension.
fn a_card_without_it(config: &Config, sheet: &mut Sheet, nonce: &str) -> Result<()> {
    sheet.say("== a card without the extension gets the plain message");
    let thread = uuid()?;
    let (status, _) = config.run_agui(
        "mock-coder",
        &thread,
        &format!("add a health endpoint ({nonce})"),
        "fr-FR",
    )?;
    sheet.expect(
        "a tag for an agent whose card does not list the extension is accepted (a hint never holds a message back)",
        &status,
        "200",
    );
    sheet.expect("its thread ends done", &config.wait(&thread)?, "done");
    sheet.expect(
        "mock-coder was sent the plain message: no tag, no activation, no member",
        &config.sent(&config.coder, nonce)?.join(","),
        "-|no|no|no",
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
            ("MOCK_LOCALE_URL", base),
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
                r#"[{"id":"mock-locale"},{"id":"mock-coder"}]"#
            } else {
                "{}"
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &mut sheet)?, 1);
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("locale e2e FAILED")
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
