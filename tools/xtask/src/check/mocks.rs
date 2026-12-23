//! `check mocks`: the WireMock stand-in agents of `compose.yaml` answer every scenario as
//! documented, so the mocks cannot rot unnoticed. CI runs it after `docker compose up -d --wait`.
//!
//!     cargo xtask check mocks [AGENT_URL [RELEASES_URL [VERIFIER_URL [REGISTRY_URL [RESEARCHER_URL
//!         [BROWSER_URL [USAGE_URL [TIERED_URL [SESSIONS_URL [TEAM_URL]]]]]]]]]]
//!
//! The defaults are the ports `compose.yaml` publishes on `127.0.0.1` (8081, 8082, 8083, 8084,
//! 8086, 8087, 8088, 8089, 8102, 8108); an empty argument is its default too. `CTX` replaces the
//! context a message names (`check-ctx`). Needs curl and jq. Prints one `ok` or `FAIL` line per
//! check and exits 1 if any failed. A card or a document that cannot be fetched ends the run with
//! curl's exit code.
//!
//! - [`coder`]: the first mock and the release-channels one, with the scripted scenarios of the
//!   first: the gate's `branch` and `checks` artifacts and rework prompts (`red-once`,
//!   `red-always`, `push-flawed`, `push-clean`), steps/v1, text-stream/v1, prompt-statement/v1.
//! - [`peers`]: the verifier (ADR 0018), the registry (agent-registry/v1, ADR 0022 and 0045), the
//!   researcher and browser of the football example, and the agent that reports its usage
//!   (usage/v1, ADR 0056).
//! - [`sessions`]: the agent under an access tier (access-tier/v1, ADR 0061), the agent that runs
//!   a helper as a session (child-sessions/v1, ADR 0072) and the members of a team.
//!
//! The jq expressions read the answers: each check is one request, one expression and the text it
//! must give.

mod coder;
mod peers;
mod sessions;

use std::io::Write;
use std::process::{Command, Stdio};

use anyhow::{Context, Result};

use crate::util::{Cmd, Exit};

pub(super) const RELEASE_EXT: &str = "https://agents.vymalo.com/a2a/extensions/release-channels/v1";
pub(super) const USAGE_EXT: &str = "https://agents.vymalo.com/a2a/extensions/usage/v1";
pub(super) const TIER_EXT: &str = "https://agents.vymalo.com/a2a/extensions/access-tier/v1";
pub(super) const SESSIONS_EXT: &str = "https://agents.vymalo.com/a2a/extensions/child-sessions/v1";

/// The token every mock takes.
pub(super) const AUTH: &str = "Authorization: Bearer dev-mock-token";

const DEFAULTS: [&str; 10] = [
    "http://127.0.0.1:8081",
    "http://127.0.0.1:8082",
    "http://127.0.0.1:8083",
    "http://127.0.0.1:8084",
    "http://127.0.0.1:8086",
    "http://127.0.0.1:8087",
    "http://127.0.0.1:8088",
    "http://127.0.0.1:8089",
    "http://127.0.0.1:8102",
    "http://127.0.0.1:8108",
];

/// Where each mock answers.
#[derive(Debug, PartialEq)]
pub(super) struct Urls {
    pub agent: String,
    pub releases: String,
    pub verifier: String,
    pub registry: String,
    pub researcher: String,
    pub browser: String,
    pub usage: String,
    pub tiered: String,
    pub sessions: String,
    pub team: String,
}

impl Urls {
    fn from_args(args: &[String]) -> Self {
        let url = |i: usize| match args.get(i) {
            Some(a) if !a.is_empty() => a.clone(),
            _ => DEFAULTS[i].to_string(),
        };
        Self {
            agent: url(0),
            releases: url(1),
            verifier: url(2),
            registry: url(3),
            researcher: url(4),
            browser: url(5),
            usage: url(6),
            tiered: url(7),
            sessions: url(8),
            team: url(9),
        }
    }
}

/// Runs a program with `input` on its standard input and returns what it printed, without the
/// trailing newlines (as `$(...)` does). Its standard error stays on the terminal, and its exit
/// code is not read: a failed step leaves the text a check then refuses.
fn pipe(prog: &str, args: &[&str], input: &str) -> Result<String> {
    let mut child = Command::new(prog)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .with_context(|| format!("start {prog}"))?;
    let mut stdin = child.stdin.take().context("no standard input")?;
    let input = input.to_owned();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let out = child
        .wait_with_output()
        .with_context(|| format!("run {prog}"))?;
    // A program that stops before it has read everything closes the pipe: not an error here.
    let _ = writer.join();
    Ok(String::from_utf8_lossy(&out.stdout)
        .trim_end_matches('\n')
        .to_string())
}

/// `jq <options> <filter>` over `input`.
pub(super) fn jq(options: &[&str], filter: &str, input: &str) -> Result<String> {
    let mut args = options.to_vec();
    args.push(filter);
    pipe("jq", &args, input)
}

/// `jq -r <filter>` over `input`.
pub(super) fn jqr(input: &str, filter: &str) -> Result<String> {
    jq(&["-r"], filter, input)
}

/// The payloads of the `data: ` lines of a server-sent event stream, one per line.
pub(super) fn data_lines(body: &str) -> String {
    let lines: Vec<&str> = body
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .collect();
    lines.join("\n")
}

/// The lines of `text` joined with commas (`paste -sd, -`).
pub(super) fn commas(text: &str) -> String {
    text.lines().collect::<Vec<_>>().join(",")
}

/// Each line's first `n` characters (`cut -c1-n`).
pub(super) fn cut(text: &str, n: usize) -> String {
    let lines: Vec<String> = text.lines().map(|l| l.chars().take(n).collect()).collect();
    lines.join("\n")
}

/// Each value of a header of a `curl -D` dump, without the carriage return: of
/// `Content-Type` only what stands before the first `;`.
pub(super) fn header(dump: &str, name: &str) -> String {
    let values: Vec<String> = dump
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then_some(value)
        })
        .map(|value| {
            let value = value.trim_start_matches(' ').replace('\r', "");
            if name.eq_ignore_ascii_case("content-type") {
                value.split(';').next().unwrap_or_default().to_string()
            } else {
                value
            }
        })
        .collect();
    values.join("\n")
}

/// `curl -fsS <args>`, with `input` on its standard input for `--data-binary @-`: the body. A
/// failed request gives an empty text and curl says why.
pub(super) fn curl(args: &[&str], input: &str) -> Result<String> {
    let mut all = vec!["-fsS"];
    all.extend_from_slice(args);
    pipe("curl", &all, input)
}

/// A document a check cannot do without (a card, the linkset): a failed request ends the run.
pub(super) fn fetch(args: &[&str]) -> Result<String> {
    let (code, body) = Cmd::new("curl").arg("-fsS").args(args).output_code()?;
    if code != 0 {
        return Err(Exit(code).into());
    }
    Ok(body.trim_end_matches('\n').to_string())
}

/// The card of the agent at `base`.
pub(super) fn card(base: &str) -> Result<String> {
    fetch(&[&format!("{base}/.well-known/agent-card.json")])
}

/// The HTTP status of a request (`000` when nothing answered).
pub(super) fn http_status(args: &[&str]) -> Result<String> {
    let (_, out) = Cmd::new("curl")
        .args(["-s", "-o", "/dev/null", "-w", "%{http_code}"])
        .args(args)
        .output_code()?;
    Ok(out)
}

/// One JSON-RPC call: what `rpc` sends.
#[derive(Clone, Copy)]
pub(super) struct Call<'a> {
    pub method: &'a str,
    pub text: &'a str,
    /// The task a follow-up names, or empty.
    pub task: &'a str,
    /// The release the message's metadata names, or empty.
    pub release: &'a str,
    /// The context the message names; `None` is `$CTX` or `check-ctx`, empty names none, as the
    /// first message of a thread does (ADR 0055), and the mock answers in a context of its own.
    pub context: Option<&'a str>,
}

impl<'a> Call<'a> {
    pub fn new(method: &'a str, text: &'a str) -> Self {
        Self {
            method,
            text,
            task: "",
            release: "",
            context: None,
        }
    }
}

const REQUEST: &str = r#"
    {jsonrpc: "2.0", id: "check-1", method: $m,
     params: (if ($m == "GetTask" or $m == "CancelTask" or $m == "SubscribeToTask") then {id: "task-check"}
              else {message: ({messageId: "check-msg", role: "ROLE_USER", parts: [{text: $t}]}
                      + (if $ctx == "" then {} else {contextId: $ctx} end)
                      + (if $task == "" then {} else {taskId: $task} end)
                      + (if $rel == "" then {} else {metadata: {($ext): {release: $rel}}} end))} end)}"#;

/// The raw answer of the agent at `base` to a JSON-RPC call with a bearer token.
pub(super) fn send(base: &str, call: Call) -> Result<String> {
    let context = match call.context {
        Some(c) => c.to_string(),
        None => std::env::var("CTX").unwrap_or_else(|_| "check-ctx".into()),
    };
    let text = if call.text.is_empty() {
        "hello"
    } else {
        call.text
    };
    let body = jq(
        &[
            "-n",
            "--arg",
            "m",
            call.method,
            "--arg",
            "t",
            text,
            "--arg",
            "task",
            call.task,
            "--arg",
            "rel",
            call.release,
            "--arg",
            "ext",
            RELEASE_EXT,
            "--arg",
            "ctx",
            &context,
        ],
        REQUEST,
        "",
    )?;
    curl(
        &[
            "-X",
            "POST",
            &format!("{base}/a2a"),
            "-H",
            AUTH,
            "-H",
            "content-type: application/json",
            "--data-binary",
            "@-",
        ],
        &body,
    )
}

/// The answer to `method`, with the text `hello` for the methods that send a message.
pub(super) fn rpc(base: &str, method: &str) -> Result<String> {
    send(base, Call::new(method, ""))
}

/// The data lines of a `SendStreamingMessage` answer.
pub(super) fn stream(base: &str, text: &str) -> Result<String> {
    Ok(data_lines(&send(
        base,
        Call::new("SendStreamingMessage", text),
    )?))
}

/// The data lines of a `SendStreamingMessage` answer to a message that names no context.
pub(super) fn stream_without_context(base: &str, text: &str) -> Result<String> {
    let call = Call {
        context: Some(""),
        ..Call::new("SendStreamingMessage", text)
    };
    Ok(data_lines(&send(base, call)?))
}

const STATES: &str = r#".result | (.task // .statusUpdate // .artifactUpdate) as $e |
           if .artifactUpdate then "artifact" else ($e.status.state | sub("TASK_STATE_"; "") | ascii_downcase) end"#;

/// The states of a `SendStreamingMessage` answer, in order, joined with commas.
pub(super) fn frames(base: &str, text: &str) -> Result<String> {
    frames_of(base, Call::new("SendStreamingMessage", text))
}

pub(super) fn frames_of(base: &str, call: Call) -> Result<String> {
    Ok(commas(&jqr(&data_lines(&send(base, call)?), STATES)?))
}

/// A jq expression over the data part of the artifact `name` of a streamed answer.
pub(super) fn artifact(base: &str, text: &str, name: &str, filter: &str) -> Result<String> {
    let filter = format!(
        ".result.artifactUpdate.artifact | select(. != null and .name == $n) | .parts[0].data | {filter}"
    );
    jq(&["-r", "--arg", "n", name], &filter, &stream(base, text)?)
}

/// The verdicts of a run: it prints one line per check and remembers a failure.
#[derive(Default)]
pub(super) struct Report {
    failed: bool,
}

impl Report {
    pub fn check(&mut self, what: impl AsRef<str>, actual: impl AsRef<str>, expected: &str) {
        let (what, actual) = (what.as_ref(), actual.as_ref());
        if actual == expected {
            println!("ok    {what}");
        } else {
            eprintln!("FAIL  {what}: expected '{expected}', got '{actual}'");
            self.failed = true;
        }
    }
}

pub fn run(args: &[String]) -> Result<()> {
    let urls = Urls::from_args(args);
    let mut r = Report::default();
    coder::run(&mut r, &urls)?;
    peers::run(&mut r, &urls)?;
    sessions::run(&mut r, &urls)?;
    if r.failed {
        return Err(Exit(1).into());
    }
    println!("all checks passed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_url_has_its_own_argument_and_an_empty_one_is_the_default() {
        let d = Urls::from_args(&[]);
        assert_eq!(d.agent, "http://127.0.0.1:8081");
        assert_eq!(d.sessions, "http://127.0.0.1:8102");
        assert_eq!(d.team, "http://127.0.0.1:8108");
        let args: Vec<String> = ["a", "", "c"].map(String::from).to_vec();
        let u = Urls::from_args(&args);
        assert_eq!((u.agent.as_str(), u.verifier.as_str()), ("a", "c"));
        assert_eq!(u.releases, "http://127.0.0.1:8082");
    }

    #[test]
    fn only_the_data_lines_of_a_stream_are_read() {
        let body = ": ping\ndata: {\"a\":1}\n\nevent: x\ndata: {\"b\":2}\n";
        assert_eq!(data_lines(body), "{\"a\":1}\n{\"b\":2}");
    }

    #[test]
    fn lines_are_joined_and_cut_like_the_shell_did() {
        assert_eq!(commas("a\nb\nc"), "a,b,c");
        assert_eq!(commas(""), "");
        assert_eq!(cut("abcdef\nxy", 3), "abc\nxy");
    }

    #[test]
    fn a_header_is_read_by_any_case() {
        let dump = "HTTP/1.1 200 OK\r\ncontent-type: application/linkset+json; charset=x\r\n\
                    ETag: \"r-1\"\r\nCache-Control: private, max-age=2\r\n\r\n";
        assert_eq!(header(dump, "Content-Type"), "application/linkset+json");
        assert_eq!(header(dump, "etag"), "\"r-1\"");
        assert_eq!(header(dump, "cache-control"), "private, max-age=2");
        assert_eq!(header(dump, "Server"), "");
    }

    #[test]
    fn a_check_that_differs_fails_the_run() {
        let mut r = Report::default();
        r.check("same", "a", "a");
        assert!(!r.failed);
        r.check("different", "a", "b");
        r.check("same again", "a", "a");
        assert!(r.failed);
    }

    #[test]
    fn a_program_reads_its_input_and_loses_the_trailing_newlines() {
        assert_eq!(pipe("cat", &[], "a\nb\n\n").unwrap(), "a\nb");
    }

    /// The lead reads the steps one call a turn (`cargo xtask dev e2e team-lead`). The read after a call may
    /// not see that call's step yet, so two pages can be the same. adam refuses a third call in a row
    /// with the same arguments and result, and then fails the run: no two turns may ask alike.
    #[test]
    fn the_team_lead_script_never_sends_the_same_arguments_twice_in_a_row() {
        // `<call number> <arguments>`, one line a scripted read, in the order of the calls. The
        // stream twin sends its arguments in pieces, one `data:` line each.
        let calls = r#"
            def sent: if .response.jsonBody
                then .response.jsonBody.choices[0].message.tool_calls[0]
                    | {id, arguments: .function.arguments}
                else [.response.body | split("\n")[] | select(startswith("data: {")) | .[6:]
                      | fromjson | .choices[0].delta.tool_calls[0]? // empty]
                    | {id: .[0].id, arguments: (map(.function.arguments) | join(""))}
                end;
            [.mappings[] | select(.name | test("call [0-9]+ of 30")) | sent
             | {n: (.id | ltrimstr("tl-") | tonumber), arguments: (.arguments | fromjson | tojson)}]
            | sort_by(.n)[] | "\(.n) \(.arguments)"
        "#;
        for file in ["team-lead.json", "team-lead-stream.json"] {
            let path = crate::util::root()
                .join("dev/wiremock/model/mappings")
                .join(file);
            let mapping = std::fs::read_to_string(&path).unwrap();
            let out = pipe("jq", &["-r", calls], &mapping).unwrap();
            let sent: Vec<(&str, &str)> = out.lines().filter_map(|l| l.split_once(' ')).collect();
            assert_eq!(sent.len(), 30, "{file}: thirty scripted reads");
            for pair in sent.windows(2) {
                assert_ne!(
                    pair[0].1, pair[1].1,
                    "{file}: calls {} and {} send the same arguments",
                    pair[0].0, pair[1].0
                );
            }
        }
    }
}
