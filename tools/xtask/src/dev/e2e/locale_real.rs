//! The interface language on a REAL adam agent (locale/v1, ADR 0069 / ADR 0085), end to end: the
//! chat's card lists the extension with the deployment's own tag, a message that names a tag reaches
//! adam, and adam tells its model the language in one more turn after the history, never in the
//! stable prefix (`system`), which is what the prompt cache keeps (adam-rs ADR 0044). A tag for an
//! agent whose card does not list the extension is accepted and changes nothing, and a thread that
//! names no tag gets no line at all.
//!
//! `cargo xtask dev e2e locale-real` needs the `app` profile, a chat image at or after adam-rs
//! 945208ef (the `interface_language_turn` of https://github.com/vymalo/another-adam-rs/pull/347) and
//! `DEFAULT_LOCALE: en-GB` on the `chat` service of compose.yaml: without either, the card lists
//! nothing and the first check fails, which is the red proof this scenario was written from. The two
//! agents are the real folder agents of the stack (`chat`, `researcher`), so the model's own requests
//! are read from `mock-model`'s WireMock journal.
//!
//! The checks:
//! * the chat's card lists locale/v1 with `params.locale = en-GB`; the researcher's card lists no such
//!   extension;
//! * a message to the chat naming `de-DE` is answered, and the model's request for that turn has the
//!   line "The person's interface language is de-DE" as one of its messages, and `de-DE` nowhere in
//!   `system`;
//! * a second thread of the chat naming no tag sends the model no such line;
//! * a tag for the researcher is accepted, and its model request has no line either;
//! * `getConfig` carries `ui.languages`, the list the web's picker offers (ANR-957): ADR 0085's four.
//!
//! The run body is the web's own: `forwardedProps` is built by
//! `web/scripts/run-forwarded-props.mjs`, which imports `web/src/features/locale/lib/locale.ts` as it
//! stands (Node type stripping). The scenario also checks that builder directly. It needs node 22 or
//! newer; CI takes Node 26 from `actions/setup-node`.
//!
//! It EMPTIES the request journal of `mock-model` first. Variables: `BASE_URL`, `EDGE_PORT` (8080),
//! `AUTH_EMAIL`, `CHAT_URL`, `CHAT_PORT` (8097), `CHAT_TOKEN` (dev-chat-token), `RESEARCHER_URL`,
//! `RESEARCHER_PORT` (8098), `RESEARCHER_TOKEN` (dev-researcher-token), `MODEL_URL`,
//! `MOCK_MODEL_PORT` (8094), `DEFAULT_TAG` (en-GB), `TIMEOUT` (120), `RPC_TIMEOUT` (60).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, bail};

use super::rpc::{Rpc, auth_header};
use super::{
    Env, Sheet, Stop, agent_card, fetch, finished, jq, jqr, require_tools, reset_journal,
    run_message, uuid, wait_state,
};

const LOCALE_URI: &str = "https://agents.vymalo.com/a2a/extensions/locale/v1";
const EVERY: Duration = Duration::from_secs(2);

struct Config {
    rpc: Rpc,
    chat: String,
    chat_token: String,
    researcher: String,
    researcher_token: String,
    model: String,
    default_tag: String,
    timeout: u64,
    /// The web's own builder of a run's `forwardedProps`.
    web_props: PathBuf,
}

impl Config {
    fn of(env: &Env, root: &Path) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let chat = format!("http://127.0.0.1:{}", env.or("CHAT_PORT", "8097"));
        let researcher = format!("http://127.0.0.1:{}", env.or("RESEARCHER_PORT", "8098"));
        let model = format!("http://127.0.0.1:{}", env.or("MOCK_MODEL_PORT", "8094"));
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            chat: env.url("CHAT_URL", &chat),
            chat_token: env.or("CHAT_TOKEN", "dev-chat-token"),
            researcher: env.url("RESEARCHER_URL", &researcher),
            researcher_token: env.or("RESEARCHER_TOKEN", "dev-researcher-token"),
            model: env.url("MODEL_URL", &model),
            default_tag: env.or("DEFAULT_TAG", "en-GB"),
            timeout: env.seconds("TIMEOUT", 120)?,
            web_props: root.join("web/scripts/run-forwarded-props.mjs"),
        })
    }

    /// What the web's builder prints for `tag`; whether it left with 0.
    fn web_props(&self, tag: &str) -> Result<(bool, String)> {
        let out = Command::new("node")
            .arg(&self.web_props)
            .args(["locale", tag])
            .stderr(Stdio::inherit())
            .output()
            .context("run node")?;
        let text = String::from_utf8_lossy(&out.stdout);
        Ok((
            out.status.success(),
            text.trim_end_matches('\n').to_string(),
        ))
    }

    /// One run (one message) on `thread`, naming `tag` when there is one, with the web's props; what
    /// `rpc_frames_code` printed.
    fn run_agui(&self, agent: &str, thread: &str, text: &str, tag: &str) -> Result<String> {
        let props = if tag.is_empty() {
            "{}".to_string()
        } else {
            let (ok, props) = self.web_props(tag)?;
            if !ok {
                bail!("{} locale {tag} failed", self.web_props.display());
            }
            props
        };
        Ok(run_message(&self.rpc, agent, thread, text, &props, self.timeout)?.0)
    }

    fn wait(&self, thread: &str) -> Result<String> {
        wait_state(&self.rpc, thread, EVERY, self.timeout)
    }

    /// The first model request of the run that carries `nonce`, empty when there is none.
    fn first_request(&self, nonce: &str) -> Result<String> {
        let journal = fetch(&format!("{}/__admin/requests", self.model))?;
        let (_, lines) = jq(
            &[
                "-c",
                "--arg",
                "n",
                nonce,
                r#"[.requests[] | (.request.body | fromjson? // {})
     | select(((.messages // []) | tostring) | contains($n))] | reverse | .[]"#,
            ],
            &journal,
        )?;
        Ok(lines.lines().next().unwrap_or_default().to_string())
    }
}

/// `true` when one of the request's messages is the interface-language turn naming `tag`.
fn has_line(request: &str, tag: &str) -> Result<String> {
    let (ok, out) = jq(
        &[
            "-r",
            "--arg",
            "t",
            tag,
            r#"(((.messages // []) | tostring) | contains("interface language is " + $t))"#,
        ],
        request,
    )?;
    Ok(if ok { out } else { format!("{out}false") })
}

/// `true` when the tag leaked into the stable prefix: the system prompt. The chat speaks Chat
/// Completions (`MODEL_WIRE: chat` in compose.yaml), which puts it in a `system` (or `developer`)
/// message and has no top-level `system`; the language turn is a `user` message after the history.
/// A request with no system prompt at all proves nothing, so it says so and the check fails.
fn tag_in_system(request: &str, tag: &str) -> Result<String> {
    let (ok, out) = jq(
        &[
            "-r",
            "--arg",
            "t",
            tag,
            r#"[(.system // empty), ((.messages // [])[] | select(.role == "system" or .role == "developer") | .content)]
     | if length == 0 then "no system prompt" else (tostring | contains($t)) end"#,
        ],
        request,
    )?;
    Ok(if ok { out } else { format!("{out}unknown") })
}

fn any_line(request: &str) -> Result<String> {
    jqr(
        r#"(((.messages // []) | tostring) | contains("interface language is "))"#,
        request,
    )
}

fn called(request: &str) -> &'static str {
    if request.is_empty() { "no" } else { "yes" }
}

/// The web's builder is TypeScript, which Node loads by stripping the types (22 or newer). An older
/// node fails on its `export` with a SyntaxError, which would read as a broken scenario rather than
/// a missing tool.
fn require_node() -> Result<()> {
    let version = |args: &[&str]| {
        Command::new("node")
            .args(args)
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let major = version(&["-p", r#"process.versions.node.split(".")[0]"#])
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    if major < 22 {
        eprintln!(
            "node 22 or newer is required (the web's builder is loaded by type stripping); found {}",
            version(&["--version"]).unwrap_or_else(|| "none".into())
        );
        return Err(Stop(2).into());
    }
    Ok(())
}

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    finished(sheet, body, "locale real e2e")
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env, root)?;
    require_tools(&["node", "curl", "jq"])?;
    require_node()?;

    the_web_builder(&config, sheet)?;
    the_deployments_list(&config, sheet)?;
    the_cards(&config, sheet)?;
    sheet.say("== the model's journal");
    sheet.expect(
        "the model's journal was emptied",
        &reset_journal(&config.model)?,
        "200",
    );
    the_chat_naming_a_tag(&config, sheet)?;
    a_thread_without_one(&config, sheet)?;
    the_researcher(&config, sheet)
}

/// The web's own body.
fn the_web_builder(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the web's builder of a run's forwardedProps (web/src/features/locale)");
    for tag in ["en-GB", "fr-FR", "gsw-CH", "fur-IT", "de-DE"] {
        let props = config.web_props(tag)?.1;
        sheet.expect(
            &format!("the web puts {tag} under vymalo.locale"),
            &jqr(r#"."vymalo.locale" // "-""#, &props)?,
            tag,
        );
    }
    sheet.expect(
        "the web sends no member for a tag it refuses (never a 400 that holds the words back)",
        &config.web_props("en_CM")?.1,
        "{}",
    );
    sheet.expect(
        "the web sends no member for a page that names no tag",
        &config.web_props("")?.1,
        "{}",
    );
    Ok(())
}

fn the_deployments_list(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the interface languages this deployment offers");
    let answer = config.rpc.call("getConfig", &[])?;
    if !answer.ok() {
        eprintln!("{}", answer.error);
    }
    sheet.expect(
        "getConfig carries ui.languages, ADR 0085's four by default (the picker's source, ANR-957)",
        &jqr(r#".ui.languages | join(",")"#, &answer.body)?,
        "en-GB,fr-FR,gsw-CH,fur-IT",
    );
    Ok(())
}

fn the_cards(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the chat's card lists the extension with the deployment's tag");
    let (card, said) = agent_card(&config.chat, &config.chat_token)?;
    sheet.check(
        !card.is_empty(),
        "the chat's card was read",
        &format!(
            "the chat's card was not read from {}/.well-known/agent-card.json: {said}",
            config.chat
        ),
    );
    let ask = |program: &str, card: &str| -> Result<String> {
        Ok(jq(&["-r", "--arg", "u", LOCALE_URI, program], card)?.1)
    };
    let listed = r#"[.. | objects | select((.uri? // "") == $u)] | length"#;
    sheet.expect(
        &format!("the chat's card carries params.locale = {}", config.default_tag),
        &ask(r#"[.. | objects | select((.uri? // "") == $u) | (.params.locale? // "-")] | first // "-""#, &card)?,
        &config.default_tag,
    );
    sheet.expect(
        "the chat's card lists the extension once",
        &ask(listed, &card)?,
        "1",
    );
    sheet.say("== an agent whose card does not list it");
    let (card, _) = agent_card(&config.researcher, &config.researcher_token)?;
    sheet.expect(
        "the researcher's card does not list locale/v1",
        &ask(listed, &card)?,
        "0",
    );
    Ok(())
}

/// A message that names a tag, on the real chat.
fn the_chat_naming_a_tag(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the chat, naming de-DE");
    let nonce = uuid()?;
    let thread = uuid()?;
    let status = config.run_agui(
        "chat",
        &thread,
        &format!("corrige la page de connexion ({nonce})"),
        "de-DE",
    )?;
    sheet.expect(
        "a message to the chat naming de-DE answers 200",
        &status,
        "200",
    );
    sheet.expect("the thread ends done", &config.wait(&thread)?, "done");
    let first = config.first_request(&nonce)?;
    sheet.expect("the model was called for that turn", called(&first), "yes");
    sheet.expect(
        "the model's request carries the interface-language turn naming de-DE",
        &has_line(&first, "de-DE")?,
        "true",
    );
    sheet.expect(
        "the tag is NOT in the stable prefix (the prompt cache keeps it)",
        &tag_in_system(&first, "de-DE")?,
        "false",
    );
    Ok(())
}

fn a_thread_without_one(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== a thread that names no tag");
    let nonce = uuid()?;
    let thread = uuid()?;
    let status = config.run_agui(
        "chat",
        &thread,
        &format!("et la redirection ? ({nonce})"),
        "",
    )?;
    sheet.expect("a message naming no tag answers 200", &status, "200");
    sheet.expect("the thread ends done", &config.wait(&thread)?, "done");
    let first = config.first_request(&nonce)?;
    sheet.expect("the model was called for that turn", called(&first), "yes");
    sheet.expect(
        "its request carries no interface-language turn at all",
        &any_line(&first)?,
        "false",
    );
    Ok(())
}

fn the_researcher(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== the researcher, whose card lists no locale");
    let nonce = uuid()?;
    let thread = uuid()?;
    let status = config.run_agui(
        "researcher",
        &thread,
        &format!("résume cette page ({nonce})"),
        "de-DE",
    )?;
    sheet.expect(
        "a tag for an agent without the extension is accepted (a hint never holds a message back)",
        &status,
        "200",
    );
    sheet.expect("its thread ends done", &config.wait(&thread)?, "done");
    let first = config.first_request(&nonce)?;
    sheet.expect("the researcher's model was called", called(&first), "yes");
    sheet.expect(
        "its request carries no interface-language turn",
        &any_line(&first)?,
        "false",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::code;
    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    // The whole scenario needs node 22, which a test runner need not have: its parts are tested.
    fn config(base: &str) -> Result<Config> {
        Config::of(
            &Env::of(&[
                ("BASE_URL", base),
                ("CHAT_URL", base),
                ("RESEARCHER_URL", base),
                ("MODEL_URL", base),
                ("AUTH_BEARER", "t"),
                ("TIMEOUT", "1"),
                ("RPC_TIMEOUT", "1"),
            ]),
            &root(),
        )
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| (200, "{}".into()))?;
        let mut sheet = Sheet::new();
        the_cards(&config(&base)?, &mut sheet)?;
        assert!(sheet.failed);
        assert_eq!(code(Ok(()), &sheet)?, 1);
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        // A run and its wait: the cards and the journal have the fixed 30 s of their curl.
        let config = config(&silent()?)?;
        let started = Instant::now();
        assert_eq!(config.run_agui("chat", "t", "hi", "")?, "000");
        assert_eq!(config.wait("t")?, "unknown");
        assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
        Ok(())
    }

    #[test]
    fn the_line_and_the_prefix_are_told_apart() -> Result<()> {
        let turn = r#"{"role":"user","content":"interface language is de-DE"}"#;
        let request = format!(r#"{{"messages":[{{"role":"system","content":"x"}},{turn}]}}"#);
        assert_eq!(has_line(&request, "de-DE")?, "true");
        assert_eq!(tag_in_system(&request, "de-DE")?, "false");
        Ok(())
    }

    #[test]
    fn a_tag_in_the_system_prompt_is_caught_wherever_the_wire_puts_it() -> Result<()> {
        for request in [
            r#"{"messages":[{"role":"system","content":"speak de-DE"}]}"#,
            r#"{"messages":[{"role":"developer","content":[{"type":"text","text":"de-DE"}]}]}"#,
            r#"{"system":"speak de-DE","messages":[]}"#,
        ] {
            assert_eq!(tag_in_system(request, "de-DE")?, "true", "{request}");
        }
        let none = r#"{"messages":[{"role":"user","content":"hi"}]}"#;
        assert_eq!(tag_in_system(none, "de-DE")?, "no system prompt");
        Ok(())
    }
}
