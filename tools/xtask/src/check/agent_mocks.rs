//! `check agent-mocks`: the mocks of the agents' own tools and models answer over plain HTTP as
//! documented, one call per behaviour, so they cannot rot unnoticed (`check mocks` does the
//! WireMock stand-in agents). CI runs it after
//! `docker compose --profile app up -d --wait mock-mcp-search mock-model mock-openai`.
//!
//!     cargo xtask check agent-mocks [SEARCH_URL [MODEL_URL [CODER_MODEL_URL]]]
//!       SEARCH_URL       default: http://127.0.0.1:${MOCK_MCP_SEARCH_PORT:-8096}
//!       MODEL_URL        default: http://127.0.0.1:${MOCK_MODEL_PORT:-8094}
//!       CODER_MODEL_URL  default: http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}; when it is not given
//!                        and nothing answers there, the coder's checks are skipped (a stack
//!                        without mock-openai); given, they must pass
//!
//! It plays the MCP handshake as a client does, then the answers a client has to cope with, and it
//! EMPTIES the server's journal of calls and the request journal of the model mocks, so run it on a
//! stack you are not in the middle of a scenario on. `MOCK_MCP_TOKEN` names the bearer token
//! (default: the one of compose.yaml).
//!
//! Needs curl, jq, base64, and sha256sum, shasum or openssl (the journal of the mock search holds
//! the SHA-256 of the token a call carried). Prints one `ok` or `FAIL` line per check; exit 0 when
//! every check passes, 1 when one fails, 2 without a SHA-256 tool.
//!
//! - [`search`]: the mock web-search MCP server (dev/mock-mcp-search, dev/README.md).
//! - [`persona`]: the scripted models of the agents that are only a folder (dev/wiremock/model):
//!   `mock-persona`, `mock-researcher` and its `[mock:cards]` script.
//! - [`tools`]: `[mock:websearch]`, `[mock:own-search]` (ADR 0046), `[mock:window]`, and their SSE
//!   twins.
//! - [`utility`]: `[mock:slow]`, `[mock:think]` (ADR 0044) and the orchestrator's own title,
//!   description and suggestion calls (ADR 0035, ADR 0123).
//! - [`team`]: `[mock:football]`, `[mock:team-read]` and `[mock:team-summary]`.
//! - [`browse`]: `[mock:browse]`, `mock-browse` (ADR 0057) and `[mock:browser-tool]`.
//! - [`plan`]: `[mock:plan]` and `[mock:plan-session]` (ADR 0050), and the unmatched requests.
//! - [`coder`]: the coder's model, `mock-coder` on `mock-openai`: `[mock:share]`, `[mock:tier]`,
//!   `[mock:person]`, `[mock:upload]` and `[mock:commands]`.
//!
//! Since adam-rs cf6ddbb the agents stream their model calls, so each script has an SSE twin
//! (`*-stream.json`); [`Run::twin`] plays both ways and both must say the same.

mod browse;
mod coder;
mod persona;
mod plan;
mod search;
mod team;
mod tools;
mod utility;

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};

use crate::util::{Exit, root, which};

/// The `tools` of a request that offers only `turn_output`.
const TURN_ONLY: &str =
    r#"[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}}]"#;

/// Set when jq could not run its filter. The job still goes on, so that every check is reported,
/// and then fails: an answer that jq cannot read never passes, whatever a check expects of it.
static JQ_BROKE: AtomicBool = AtomicBool::new(false);

/// jq's exit codes for a usage, compile or input error; 1 and 4 are `jq -e` saying no.
fn jq_broke(prog: &str, code: i32) -> bool {
    prog == "jq" && matches!(code, 2 | 3 | 5)
}

/// Where the mocks answer, the token, and whether a check has failed.
struct Run {
    search: String,
    model: String,
    coder: String,
    /// CODER_MODEL_URL was not given, so an absent coder mock is a skip.
    coder_optional: bool,
    token: String,
    sha256: &'static [&'static str],
    failed: bool,
}

/// `${NAME:-default}`.
fn var(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.into())
}

/// The command that prints the SHA-256 of its input in hex: `sha256sum` is GNU's, macOS has
/// `shasum`, `openssl` is nearly everywhere.
fn sha256_tool(found: impl Fn(&str) -> bool) -> Option<&'static [&'static str]> {
    [
        &["sha256sum"][..],
        &["shasum", "-a", "256"],
        &["openssl", "dgst", "-sha256", "-r"],
    ]
    .into_iter()
    .find(|c| found(c[0]))
}

/// Runs a program with `input` on its standard input: its exit code and its output as it is. Its
/// standard error stays on the terminal.
fn exec(prog: &str, args: &[&str], input: &[u8]) -> Result<(i32, Vec<u8>)> {
    let mut child = Command::new(prog)
        .args(args)
        .current_dir(root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .with_context(|| format!("start {prog}"))?;
    let mut stdin = child.stdin.take().context("no standard input")?;
    let input = input.to_owned();
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let out = child
        .wait_with_output()
        .with_context(|| format!("run {prog}"))?;
    // A program that stops before it has read everything closes the pipe: not an error here.
    let _ = writer.join();
    let code = out.status.code().unwrap_or(-1);
    if jq_broke(prog, code) {
        JQ_BROKE.store(true, Ordering::Relaxed);
    }
    Ok((code, out.stdout))
}

/// The output without its trailing newlines, as `$(...)` leaves it.
fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out)
        .trim_end_matches('\n')
        .to_string()
}

/// A program's output. Its exit code is not read: a failed step leaves the text a check refuses.
fn pipe(prog: &str, args: &[&str], input: &str) -> Result<String> {
    Ok(text(&exec(prog, args, input.as_bytes())?.1))
}

/// `jq <options> <filter>` over `input`.
fn jq(options: &[&str], filter: &str, input: &str) -> Result<String> {
    let mut args = options.to_vec();
    args.push(filter);
    pipe("jq", &args, input)
}

fn jqr(input: &str, filter: &str) -> Result<String> {
    jq(&["-r"], filter, input)
}

fn jqc(input: &str, filter: &str) -> Result<String> {
    jq(&["-c"], filter, input)
}

/// `curl <args>`, with `input` on its standard input for `--data-binary @-`.
fn curl(args: &[&str], input: &str) -> Result<String> {
    pipe("curl", args, input)
}

/// A request the run cannot go on without: a curl that fails ends the job with its exit code.
fn must_curl(args: &[&str]) -> Result<()> {
    let (code, _) = exec("curl", args, b"")?;
    if code != 0 {
        return Err(Exit(code).into());
    }
    Ok(())
}

/// The status of a request, `000` when nothing answered.
fn http_code(args: &[&str], input: &str) -> Result<String> {
    let mut all = vec!["-s", "-o", "/dev/null", "-w", "%{http_code}"];
    all.extend_from_slice(args);
    curl(&all, input)
}

/// The payloads of the `data: ` lines of an event stream, without `[DONE]`.
fn events(body: &str) -> String {
    let lines: Vec<&str> = body
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter(|l| !l.starts_with("[DONE]"))
        .collect();
    lines.join("\n")
}

/// The system prompt of an agent that follows the persona convention (the two opening lines).
fn system(name: &str, summary: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "n",
            name,
            "--arg",
            "s",
            summary,
            r#"{role: "system", content: ("Your name is \($n).\nIn one sentence: \($s).\n\nYou are \($n), a test persona.")}"#,
        ],
        "",
    )
}

/// The persona of the chat agent.
fn chat_system() -> Result<String> {
    system(
        "Chat",
        "I chat with you and answer your questions in plain words",
    )
}

fn user(content: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "t",
            content,
            r#"{role: "user", content: $t}"#,
        ],
        "",
    )
}

fn assistant(content: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "t",
            content,
            r#"{role: "assistant", content: $t}"#,
        ],
        "",
    )
}

/// An assistant message that calls a tool.
fn call(id: &str, tool: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "id",
            id,
            "--arg",
            "tool",
            tool,
            r#"{role: "assistant", content: null, tool_calls: [{id: $id, type: "function", function: {name: $tool, arguments: "{}"}}]}"#,
        ],
        "",
    )
}

fn result(id: &str, content: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "id",
            id,
            "--arg",
            "c",
            content,
            r#"{role: "tool", tool_call_id: $id, content: $c}"#,
        ],
        "",
    )
}

/// The `messages` of a request: the parts, each one message or several, as a JSON array.
fn msgs(parts: &[&str]) -> String {
    format!("[{}]", parts.join(", "))
}

/// A call and its result, two messages.
fn step(id: &str, tool: &str, content: &str) -> Result<String> {
    Ok(format!("{}, {}", call(id, tool)?, result(id, content)?))
}

impl Run {
    fn check(&mut self, what: &str, actual: &str, expected: &str) {
        if actual == expected {
            println!("ok    {what}");
        } else {
            eprintln!("FAIL  {what}: expected '{expected}', got '{actual}'");
            self.failed = true;
        }
    }

    /// The body of a chat completion request (`stream` asks for the SSE answer with its usage).
    fn request(model: &str, messages: &str, tools: Option<&str>, stream: bool) -> Result<String> {
        let filter = if stream {
            r#"{model: $m, messages: $msgs, stream: true, stream_options: {include_usage: true}} + (if $tools == null then {} else {tools: $tools} end)"#
        } else {
            r#"{model: $m, messages: $msgs} + (if $tools == null then {} else {tools: $tools} end)"#
        };
        pipe(
            "jq",
            &[
                "-cn",
                "--arg",
                "m",
                model,
                "--argjson",
                "msgs",
                messages,
                "--argjson",
                "tools",
                tools.unwrap_or("null"),
                filter,
            ],
            "",
        )
    }

    /// The answer of the model mock to a chat completion request body.
    fn post_chat(&self, body: &str) -> Result<String> {
        let url = format!("{}/v1/chat/completions", self.model);
        curl(
            &[
                "-sS",
                "-X",
                "POST",
                &url,
                "-H",
                "content-type: application/json",
                "--data-binary",
                "@-",
            ],
            body,
        )
    }

    /// The first choice of a chat completion, as JSON.
    fn completion(&self, model: &str, messages: &str, tools: Option<&str>) -> Result<String> {
        let body = Self::request(model, messages, tools, false)?;
        jqc(&self.post_chat(&body)?, ".choices[0]")
    }

    /// The request with `"stream": true`, assembled as a client does, as
    /// `{finish, content, deltas, calls}`.
    fn streamed(&self, model: &str, messages: &str, tools: Option<&str>) -> Result<String> {
        let body = Self::request(model, messages, tools, true)?;
        jq(
            &["-cs"],
            r#"[.[] | select((.choices | length) > 0) | .choices[0]] as $cs | {
      finish: ([$cs[].finish_reason | select(. != null)] | last),
      content: ([$cs[].delta.content // empty] | join("")),
      deltas: ([$cs[].delta.content // empty | select(. != "")] | length),
      calls: ([$cs[].delta.tool_calls // [] | .[]] | group_by(.index)
        | map({id: (map(.id // empty) | first), name: (map(.function.name // empty) | first), args: (map(.function.arguments // "") | join(""))}))}"#,
            &events(&self.post_chat(&body)?),
        )
    }

    /// The plain answer, in the shape [`Run::streamed`] assembles (without `deltas`).
    fn plain_shape(&self, model: &str, messages: &str, tools: Option<&str>) -> Result<String> {
        jqc(
            &self.completion(model, messages, tools)?,
            r#"{finish: .finish_reason, content: (.message.content // ""),
    calls: [(.message.tool_calls // [])[] | {id, name: .function.name, args: .function.arguments}]}"#,
        )
    }

    /// The SSE twin says what the plain script says, and a text arrives in at least `min` pieces.
    fn twin(
        &mut self,
        what: &str,
        model: &str,
        messages: &str,
        min: Option<u32>,
        tools: Option<&str>,
    ) -> Result<()> {
        let streamed = self.streamed(model, messages, tools)?;
        let assembled = jqc(&streamed, "del(.deltas)")?;
        let plain = self.plain_shape(model, messages, tools)?;
        self.check(
            &format!("twin, {what}: the stream assembles to the plain answer"),
            &assembled,
            &plain,
        );
        if let Some(min) = min {
            let enough = pipe(
                "jq",
                &["-r", "--argjson", "n", &min.to_string(), ".deltas >= $n"],
                &streamed,
            )?;
            self.check(
                &format!("twin, {what}: the text arrives in at least {min} deltas"),
                &enough,
                "true",
            );
        }
        Ok(())
    }

    fn all(&mut self) -> Result<()> {
        search::run(self)?;
        persona::run(self)?;
        tools::run(self)?;
        utility::run(self)?;
        team::run(self)?;
        browse::run(self)?;
        plan::run(self)?;
        coder::run(self)
    }
}

pub fn run(args: &[String]) -> Result<()> {
    let arg = |i: usize| args.get(i).filter(|a| !a.is_empty()).cloned();
    let Some(sha256) = sha256_tool(|p| which(p).is_some()) else {
        eprintln!("sha256sum, shasum or openssl is required and none was found");
        return Err(Exit(2).into());
    };
    let local = |port: &str, default: &str| format!("http://127.0.0.1:{}", var(port, default));
    let mut run = Run {
        search: arg(0).unwrap_or_else(|| local("MOCK_MCP_SEARCH_PORT", "8096")),
        model: arg(1).unwrap_or_else(|| local("MOCK_MODEL_PORT", "8094")),
        coder: arg(2).unwrap_or_else(|| local("MOCK_OPENAI_PORT", "8091")),
        coder_optional: arg(2).is_none(),
        token: var("MOCK_MCP_TOKEN", "dev-search-token"),
        sha256,
        failed: false,
    };
    run.all()?;
    if JQ_BROKE.load(Ordering::Relaxed) {
        println!("FAIL jq could not read an answer (see its errors above)");
        run.failed = true;
    }
    if run.failed {
        return Err(Exit(1).into());
    }
    println!("all checks passed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sha256_tool_is_picked_in_order_and_none_is_refused() {
        assert_eq!(sha256_tool(|_| true).unwrap()[0], "sha256sum");
        assert_eq!(sha256_tool(|p| p != "sha256sum").unwrap()[0], "shasum");
        assert_eq!(sha256_tool(|p| p == "openssl").unwrap()[0], "openssl");
        assert!(sha256_tool(|_| false).is_none());
    }

    #[test]
    fn a_jq_error_is_noticed_and_a_false_filter_is_not() {
        assert!([2, 3, 5].iter().all(|c| jq_broke("jq", *c)));
        assert!([0, 1, 4].iter().all(|c| !jq_broke("jq", *c)));
        assert!(!jq_broke("curl", 5));
    }

    #[test]
    fn a_difference_fails_the_run_and_a_match_does_not() {
        let mut run = Run {
            search: String::new(),
            model: String::new(),
            coder: String::new(),
            coder_optional: false,
            token: String::new(),
            sha256: &["sha256sum"],
            failed: false,
        };
        run.check("same", "a", "a");
        assert!(!run.failed);
        run.check("different", "a", "b");
        assert!(run.failed);
    }

    #[test]
    fn the_done_marker_is_not_an_event() {
        assert_eq!(events("data: {}\n\ndata: [DONE]\nevent: x\n"), "{}");
    }
}
