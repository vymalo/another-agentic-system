//! commands/v1 against the REAL coder (ADR 0079, docs/api/commands-v1.md): the card of adam-coder
//! lists the prompt templates of its `commands/` folder, the orchestrator carries them in the
//! capabilities document, and a message that starts with `/<name>` reaches the model expanded by the
//! agent, which is where adam does it.
//!
//! `cargo xtask dev e2e commands` needs the `app` profile (the coder image is about 2.9 GB,
//! linux/amd64 only).
//!
//! The checks:
//! * `getAgentCapabilities adam` lists, under the commands/v1 URI, exactly the commands of the folder
//!   the coder runs on (dev/coder/agent/commands: `explain`, `fix-checks` and `review`), sorted by
//!   name, each with a description; the coder's own card lists the extension;
//! * an agent whose card lists no commands lists none: `chat` and, when the stack has it,
//!   `mock-coder`;
//! * `/explain acme/app [mock:commands] <nonce>` is logged exactly as typed (the orchestrator expands
//!   nothing), and the coder's FIRST model request, read from the journal of mock-openai, holds the
//!   expanded template of `commands/explain.md` with `acme/app` where `$ARGUMENTS` stands, and no
//!   user message that begins with `/explain`;
//! * `//explain acme/app` is the literal text `/explain acme/app` (adam-rs
//!   `crates/adam-a2a-runtime/src/commands.rs`: `//<name>` drops one slash and expands nothing).
//!
//! The model is the `mock-coder` script `[mock:commands]` (dev/wiremock/coder-commands, ours): a
//! message that holds the keyword gets one plain answer and the run ends. The coder speaks the
//! Responses wire (adam-rs ADR 0097 W6), whose history is `input`; `messages` is the Chat
//! Completions one. Known gap: what the orchestrator sends to the coder over A2A is not asserted; the
//! log's user_message, which the orchestrator sends as it stands, is.
//!
//! Variables: `BASE_URL`, `EDGE_PORT` (8080), `AUTH_EMAIL`, `MOCK_OPENAI_URL`, `MOCK_OPENAI_PORT`
//! (8091), `CODER_URL`, `CODER_PORT` (8090), `AGENT_DIR` (else `CODER_AGENT_DIR`, else
//! dev/coder/agent; a relative path is the repository's), `TIMEOUT` (120), `RPC_TIMEOUT` (60).

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::rpc::{Arg, Rpc, auth_header};
use super::{
    Env, Sheet, Stop, fetch, fetch_ok, finished, head, jq, jq_or, reset_journal, run_message, uuid,
};

const COMMANDS_URI: &str = "https://agents.vymalo.com/a2a/extensions/commands/v1";

struct Config {
    rpc: Rpc,
    openai: String,
    coder: String,
    agent_dir: PathBuf,
    timeout: u64,
}

impl Config {
    fn of(env: &Env, root: &Path) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let openai = format!("http://127.0.0.1:{}", env.or("MOCK_OPENAI_PORT", "8091"));
        let coder = format!("http://127.0.0.1:{}", env.or("CODER_PORT", "8090"));
        let agent_dir = env
            .get("AGENT_DIR")
            .or_else(|| env.get("CODER_AGENT_DIR"))
            .map_or_else(|| root.join("dev/coder/agent"), |dir| root.join(dir));
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            openai: env.url("MOCK_OPENAI_URL", &openai),
            coder: env.url("CODER_URL", &coder),
            agent_dir,
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }
}

/// What the folder says the coder's commands are, and what `/explain acme/app` expands to.
struct Folder {
    /// The names, sorted, space-joined.
    want: String,
    /// The first line of the template of `explain`.
    first_line: String,
    /// The template's line that holds `$ARGUMENTS`, with the arguments put in.
    want_line: String,
}

fn folder(config: &Config, sheet: &mut Sheet) -> Result<Folder> {
    let dir = config.agent_dir.join("commands");
    if !dir.is_dir() {
        sheet.bad(&format!(
            "{} does not exist (AGENT_DIR is the folder the coder runs on)",
            dir.display()
        ));
        return Err(Stop(1).into());
    }
    let mut names: Vec<String> = std::fs::read_dir(&dir)?
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            (!name.starts_with('.'))
                .then(|| name.strip_suffix(".md").map(String::from))
                .flatten()
        })
        .collect();
    names.sort();
    let want = names.join(" ");
    sheet.say(format!(
        "the commands of {}: {want}",
        config.agent_dir.display()
    ));
    let file = match std::fs::read_to_string(dir.join("explain.md")) {
        Ok(file) => file,
        Err(e) => {
            eprintln!("{}: {e}", dir.join("explain.md").display());
            return Err(Stop(2).into());
        }
    };
    let (first_line, args_line) = template_lines(&file);
    if first_line.is_empty() || args_line.is_empty() {
        sheet.bad(&format!(
            "could not read the template, or its $ARGUMENTS line, of {}",
            dir.join("explain.md").display()
        ));
        return Err(Stop(1).into());
    }
    Ok(Folder {
        want,
        first_line,
        want_line: args_line.replacen("$ARGUMENTS", "acme/app", 1),
    })
}

/// The first line of the template (what follows the second `---` line) and its first line that
/// holds `$ARGUMENTS`.
fn template_lines(file: &str) -> (String, String) {
    let mut marks = 0;
    let mut first = None;
    let mut args = None;
    for line in file.lines() {
        if marks >= 2 {
            first.get_or_insert(line);
            if line.contains("$ARGUMENTS") {
                args.get_or_insert(line);
            }
        }
        if line == "---" {
            marks += 1;
        }
    }
    (
        first.unwrap_or_default().to_string(),
        args.unwrap_or_default().to_string(),
    )
}

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    finished(sheet, body, "commands e2e")
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env, root)?;
    let folder = folder(&config, sheet)?;
    if !the_capabilities(&config, sheet, &folder)? {
        return Ok(());
    }

    let status = reset_journal(&config.openai)?;
    // The unmatched check at the end reads the whole journal, so a reset that failed would let an
    // earlier scenario's requests decide it: stop here.
    if status != "200" {
        sheet.bad(&format!(
            "journal reset: {} answered HTTP {status}; the journal is not this run's",
            config.openai
        ));
        return Err(Stop(1).into());
    }
    sheet.ok(&format!("journal reset: {}", config.openai));

    a_command(&config, sheet, &folder)?;
    an_escaped_command(&config, sheet, &folder)?;

    // The journal was emptied above and the stub answers both messages, so nothing may be
    // off-script.
    let journal = fetch(&format!("{}/__admin/requests/unmatched", config.openai))?;
    let unmatched = jq_or(".requests | length", &journal, "?")?;
    sheet.check(
        unmatched == "0",
        "mock-openai matched every request",
        &format!(
            "mock-openai saw {unmatched} unmatched requests (see {}/__admin/requests/unmatched)",
            config.openai
        ),
    );
    Ok(())
}

/// The capabilities document; false when the agents could not be listed.
fn the_capabilities(config: &Config, sheet: &mut Sheet, folder: &Folder) -> Result<bool> {
    let listed = config.rpc.call("listAgents", &[])?;
    if !listed.ok() {
        sheet.bad(&format!(
            "listAgents: {} {}",
            head(&listed.error, 300).trim_end_matches('\n'),
            listed.body
        ));
        return Ok(false);
    }
    let ids = jq(&["-r", r#"[.[].id] | join(" ")"#], &listed.body)?.1;
    let capabilities = |agent: &str| {
        config
            .rpc
            .call("getAgentCapabilities", &[Arg::Text("agentId", agent)])
    };
    // Asked anew for each check, as the card may change between them.
    let adam = || -> Result<String> {
        let reply = capabilities("adam")?;
        Ok(if reply.ok() {
            reply.body
        } else {
            format!("{}\n{{}}", reply.body)
        })
    };
    let ask = |flag: &str, program: &str, input: &str| {
        jq(&[flag, "--arg", "u", COMMANDS_URI, program], input)
    };

    let got = ask(
        "-r",
        r#"[.custom[$u].commands[]?.name] | join(" ")"#,
        &adam()?,
    )?
    .1;
    sheet.check(
        got == folder.want,
        &format!("the capabilities of adam list the folder's commands, sorted: {got}"),
        &format!(
            "the capabilities of adam list '{got}', want '{}'",
            folder.want
        ),
    );
    let described = r#"(.custom[$u].commands // []) | length > 0 and all(.[]; (.description | type == "string" and length > 0))"#;
    sheet.check(
        ask("-e", described, &adam()?)?.0,
        "each command has a description",
        "a command of adam has no description",
    );
    let hinted = r#".custom[$u].commands[] | select(.name == "explain") | .argumentHint | type == "string" and length > 0"#;
    sheet.check(
        ask("-e", hinted, &adam()?)?.0,
        "explain carries its argument hint",
        "explain has no argumentHint in the capabilities of adam",
    );
    let card = fetch_ok(&format!("{}/.well-known/agent-card.json", config.coder))?;
    sheet.check(
        ask(
            "-e",
            "[.capabilities.extensions[]?.uri] | index($u) != null",
            &card,
        )?
        .0,
        "the coder's own card lists commands/v1",
        &format!(
            "the coder's card at {} does not list {COMMANDS_URI}",
            config.coder
        ),
    );

    for other in ["chat", "mock-coder"] {
        if format!(" {ids} ").contains(&format!(" {other} ")) {
            // A real document first (an HTTP error or an empty answer would pass "has no entry"),
            // then the absence.
            let doc = capabilities(other)?;
            if doc.ok() {
                let none = r#"(.identity.name | type == "string" and length > 0) and ((.custom // {}) | has($u) | not)"#;
                sheet.check(
                    ask("-e", none, &doc.body)?.0,
                    &format!("{other} has a capabilities document (named) and it lists no commands"),
                    &format!(
                        "{other}'s capabilities are not a named document with no commands/v1 entry: {}",
                        head(&doc.body, 300)
                    ),
                );
            } else {
                sheet.bad(&format!(
                    "getAgentCapabilities {other}: {} {}",
                    head(&doc.error, 300).trim_end_matches('\n'),
                    head(&doc.body, 300)
                ));
            }
        } else if other == "chat" {
            sheet.bad(&format!("listAgents does not list chat (it lists: {ids})"));
        } else {
            sheet.say(format!("skip {other} is not in this stack"));
        }
    }
    Ok(true)
}

/// One message of adam on a new thread, read to the run's end: the thread and the OLDEST model
/// request of mock-coder whose messages hold `nonce`. None (with its FAIL line) when there is none.
fn send(
    config: &Config,
    sheet: &mut Sheet,
    text: &str,
    nonce: &str,
) -> Result<Option<(String, String)>> {
    let thread = uuid()?;
    let (code, reply) = run_message(&config.rpc, "adam", &thread, text, "{}", config.timeout)?;
    if code != "200" {
        sheet.bad(&format!(
            "runAgent adam answered HTTP {}: {} {}",
            if code.is_empty() { "none" } else { &code },
            head(&reply.error, 300).trim_end_matches('\n'),
            head(&reply.body, 300)
        ));
        return Ok(None);
    }
    config
        .rpc
        .run_to_end(&thread, &reply.body, config.timeout)?;
    let journal = fetch(&format!("{}/__admin/requests", config.openai))?;
    // WireMock lists the newest request first, so the oldest is `last`.
    let first = jq(
        &[
            "-c",
            "--arg",
            "n",
            nonce,
            r#"[.requests[].request.body | fromjson? | select(.model == "mock-coder" and ((.messages // .input) | tojson | contains($n)))] | last // empty"#,
        ],
        &journal,
    )?
    .1;
    if first.is_empty() {
        sheet.bad(&format!(
            "mock-openai saw no mock-coder request that holds {nonce}"
        ));
        return Ok(None);
    }
    Ok(Some((thread, first)))
}

/// The text of the user messages of a request, joined.
fn user_text(request: &str) -> Result<String> {
    Ok(jq(
        &[
            "-r",
            r#"[(.messages // .input)[] | select(.role == "user") | .content | if type == "array" then map(.text // "") | join("") else . end] | join("\n---\n")"#,
        ],
        request,
    )?
    .1)
}

fn nonce() -> Result<String> {
    Ok(format!("n{}", uuid()?.replace('-', "")))
}

fn a_command(config: &Config, sheet: &mut Sheet, folder: &Folder) -> Result<()> {
    let nonce = nonce()?;
    let typed = format!("/explain acme/app [mock:commands] {nonce}");
    let Some((thread, first)) = send(config, sheet, &typed, &nonce)? else {
        return Ok(());
    };
    sheet.say(format!("thread {thread}"));
    let user = user_text(&first)?;
    let Folder {
        first_line,
        want_line,
        ..
    } = folder;
    sheet.check(
        user.contains(want_line),
        &format!(
            "the first model request holds the template's line with the arguments: {want_line}"
        ),
        &format!(
            "the first model request does not hold \"{want_line}\": {}",
            head(&user, 300)
        ),
    );
    sheet.check(
        user.contains(first_line),
        &format!("it holds the template's own words: {first_line}"),
        &format!("it does not hold the template's first line \"{first_line}\""),
    );
    sheet.check(
        !user.contains("$ARGUMENTS"),
        "no $ARGUMENTS is left in the request",
        "the template's $ARGUMENTS was left in the request",
    );
    let raw = r#"[(.messages // .input)[] | select(.role == "user") | .content | if type == "array" then map(.text // "") | join("") else . end | startswith("/explain")] | any | not"#;
    sheet.check(
        jq(&["-e", raw], &first)?.0,
        "no user message of the request begins with /explain: the raw command did not reach the model",
        "a user message of the model's request still begins with /explain",
    );
    // The orchestrator logs and sends the person's text as typed (docs/api/commands-v1.md): the
    // expansion is the agent's.
    let export = config.rpc.export_or(&thread, r#"{"events":[]}"#)?;
    let as_typed = r#"[.events[] | select(.kind == "user_message") | .data.text] == [$t]"#;
    let texts = r#"[.events[] | select(.kind == "user_message") | .data.text]"#;
    let exact = jq(&["-e", "--arg", "t", &typed, as_typed], &export)?.0;
    sheet.check(
        exact,
        "the log holds one user_message, its text exactly as typed",
        &format!(
            "the log's user_message is not exactly the typed text: {}",
            jq(&["-c", texts], &export)?.1
        ),
    );
    sheet.check(
        jq(
            &[
                "-e",
                "--arg",
                "l",
                first_line,
                "[.events[] | tojson | contains($l)] | any | not",
            ],
            &export,
        )?
        .0,
        "nothing of the expansion is in the log",
        "the template's words are in the log: the expansion was written to it",
    );
    Ok(())
}

fn an_escaped_command(config: &Config, sheet: &mut Sheet, folder: &Folder) -> Result<()> {
    let nonce = nonce()?;
    let typed = format!("//explain acme/app [mock:commands] {nonce}");
    let Some((thread, first)) = send(config, sheet, &typed, &nonce)? else {
        return Ok(());
    };
    sheet.say(format!("thread {thread}"));
    let user = user_text(&first)?;
    sheet.check(
        user.starts_with(&format!("/explain acme/app [mock:commands] {nonce}")),
        "//explain reaches the model as the literal text /explain acme/app",
        &format!(
            "the model's request does not hold the literal '/explain acme/app ...': {}",
            head(&user, 300)
        ),
    );
    sheet.check(
        !user.contains("//explain"),
        "one slash was dropped",
        "the second slash was not dropped: the request holds //explain",
    );
    sheet.check(
        !user.contains(&folder.first_line) && !user.contains(&folder.want_line),
        "nothing of the template was expanded",
        "the escaped command was expanded",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn env(base: &str) -> Env {
        Env::of(&[
            ("BASE_URL", base),
            ("MOCK_OPENAI_URL", base),
            ("CODER_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    #[test]
    fn the_template_of_the_coders_explain_command_is_read() -> Result<()> {
        let (first, args) = template_lines("---\nd: x\n---\nfirst\nthe $ARGUMENTS here\n");
        assert_eq!(
            (first.as_str(), args.as_str()),
            ("first", "the $ARGUMENTS here")
        );
        Ok(())
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"adam"},{"id":"chat"}]"#
            } else {
                "{}"
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &root(), &mut sheet)?, 1);
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("commands e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        // The card and the journal have the fixed 30 s of their curl: the calls are tested.
        let config = Config::of(&env(&silent()?), &root())?;
        let started = Instant::now();
        let mut sheet = Sheet::new();
        assert!(send(&config, &mut sheet, "hi", "n1")?.is_none());
        assert!(sheet.failed);
        config
            .rpc
            .run_to_end("t", r#"[{"kind":"cursor","id":1}]"#, config.timeout)?;
        assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
        Ok(())
    }
}
