//! `cargo xtask dev ci-webhook`: signs and posts one CI report to the orchestrator's webhook, the way
//! a CI system would (docs/api/webhooks.md, ADR 0017). `--help` prints [`USAGE`].
//!
//! Needs curl, jq and openssl (and date).

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

use crate::util::{Exit, TempDir, pass_on, refuse};

const USAGE: &str = "\
Signs and posts one CI report to the orchestrator's webhook, the way a CI system would
(docs/api/webhooks.md, ADR 0017). Use it to play CI by hand, or from cargo xtask dev e2e ci.

  cargo xtask dev ci-webhook --sha 1111111111111111111111111111111111111111 --conclusion failure
  cargo xtask dev ci-webhook --repo https://github.com/example/sandbox.git --sha <40 hex> --name ci/build \\
                    --conclusion success --branch agent/red-once --summary '212 tests passed'
  cargo xtask dev ci-webhook --sha <40 hex> --secret wrong --expect 401     # a bad signature is refused

Options (all optional except --sha):
  --shape SHAPE       generic (POST /webhooks/ci, the default), or github (POST /webhooks/github: a
                      GitHub delivery, signed over the raw body with X-Hub-Signature-256)
  --event EVENT       github only: check_run (default) or workflow_run, always with action completed.
                      The check's name is the run's name or the workflow's name (a `check_suite` is
                      not reported: it names an app, not a check); only check_run carries a summary
  --run-id N          github only: the id of the check run or workflow run (default: a new one). The
                      same id and completion time twice is one report
  --completed-at T    github only: the completion time, ISO 8601 UTC (default: now); an event older
                      than WEBHOOK_GITHUB_MAX_AGE_SECS (a day) is acknowledged and not stored
  --fork              github only: the run is of a fork's code (head repository differs): acknowledged
                      (202) and not stored
  --sha SHA           the commit the check ran on: 40 hex characters
  --repo URL          the repository (default https://github.com/example/sandbox.git, the one the
                      mock agent reports in its `branch` artifact)
  --name NAME         the check's name (default ci/build)
  --conclusion C      success (default), neutral, skipped, failure, cancelled, timed_out,
                      action_required, stale
  --branch BRANCH     the branch, for display (default: none)
  --url URL           a link to the run, shown on the card (default: none)
  --summary TEXT      a short text, shown on the card and quoted, as untrusted data, in a rework
                      prompt (default: none)
  --delivery ID       the delivery id, for the logs only: it is not signed, so it decides nothing (the
                      generic report is one delivery by its timestamp and body) (default: a new one)
  --secret SECRET     the shared secret (default $WEBHOOK_SECRET, else the value of
                      WEBHOOK_GENERIC_SECRETS and WEBHOOK_GITHUB_SECRETS in compose.yaml)
  --timestamp SECONDS generic only: the Unix time to sign (default: now); an old one is refused with 401.
                      The same timestamp and body twice is one report
  --base URL          where the orchestrator is served (default $BASE_URL, else
                      http://127.0.0.1:${EDGE_PORT:-8080}, the compose `edge`, which passes
                      /webhooks/* on without an identity)
  --expect CODE       the status that counts as success (default 202; 204 for a github ping);
                      anything else exits 1
  --ping              github only: send the `ping` event GitHub sends when a webhook is created

Prints the HTTP status and the body. Needs curl, jq and openssl.
";

const GENERIC_BODY: &str = r#"{
        version: 1, repository: $repo, sha: $sha, name: $name, conclusion: $conclusion}
        + (if $branch == "" then {} else {branch: $branch} end)
        + (if $url == "" then {} else {url: $url} end)
        + (if $summary == "" then {} else {summary: $summary} end)"#;

const PING_BODY: &str = r#"{zen: "Keep it logically awesome.", hook_id: 1, hook: {type: "Repository", id: 1, active: true, events: ["check_run", "workflow_run"]}}"#;

const GITHUB_BODY: &str = r#"
        def opt(k; v): if v == "" then {} else {(k): v} end;
        def repo(i): {id: i, full_name: ($html | sub("^https?://[^/]+/"; "")), html_url: $html};
        {action: "completed", repository: repo(1)} +
        (if $event == "check_run" then
           {check_run: ({id: $id, head_sha: $sha, name: $name, status: "completed", conclusion: $conclusion,
                         completed_at: $at,
                         check_suite: (if $branch == "" then {head_branch: null} else {head_branch: $branch} end),
                         pull_requests: (if $head == 1 then [] else [{head: {repo: {id: $head}}}] end),
                         output: ({title: $name} + opt("summary"; $summary))} + opt("html_url"; $url))}
         elif $event == "workflow_run" then
           {workflow_run: ({id: $id, head_sha: $sha, name: $name, status: "completed", conclusion: $conclusion,
                            run_attempt: 1, updated_at: $at, head_repository: repo($head)}
                           + (if $branch == "" then {head_branch: null} else {head_branch: $branch} end) + opt("html_url"; $url))}
         else error("unknown --event " + $event) end)"#;

#[derive(Debug)]
struct Options {
    shape: String,
    event: String,
    run_id: String,
    completed_at: String,
    fork: bool,
    ping: bool,
    sha: String,
    repo: String,
    name: String,
    conclusion: String,
    branch: String,
    url: String,
    summary: String,
    delivery: String,
    secret: String,
    timestamp: String,
    base: String,
    expect: String,
}

/// `${NAME:-default}`.
fn or(env: &dyn Fn(&str) -> Option<String>, name: &str, default: &str) -> String {
    env(name)
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// `None` for `--help`.
fn parse(args: &[String], env: &dyn Fn(&str) -> Option<String>) -> Result<Option<Options>> {
    let edge = format!("http://127.0.0.1:{}", or(env, "EDGE_PORT", "8080"));
    let mut o = Options {
        shape: "generic".into(),
        event: "check_run".into(),
        run_id: String::new(),
        completed_at: String::new(),
        fork: false,
        ping: false,
        sha: String::new(),
        repo: "https://github.com/example/sandbox.git".into(),
        name: "ci/build".into(),
        conclusion: "success".into(),
        branch: String::new(),
        url: String::new(),
        summary: String::new(),
        delivery: String::new(),
        secret: or(
            env,
            "WEBHOOK_SECRET",
            "dev-webhook-secret-0123456789abcdef0123",
        ),
        timestamp: String::new(),
        base: or(env, "BASE_URL", &edge),
        expect: "202".into(),
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let slot = match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--ping" => {
                o.ping = true;
                continue;
            }
            "--fork" => {
                o.fork = true;
                continue;
            }
            "--shape" => &mut o.shape,
            "--event" => &mut o.event,
            "--sha" => &mut o.sha,
            "--repo" => &mut o.repo,
            "--name" => &mut o.name,
            "--conclusion" => &mut o.conclusion,
            "--branch" => &mut o.branch,
            "--url" => &mut o.url,
            "--summary" => &mut o.summary,
            "--delivery" => &mut o.delivery,
            "--secret" => &mut o.secret,
            "--timestamp" => &mut o.timestamp,
            "--base" => &mut o.base,
            "--expect" => &mut o.expect,
            "--run-id" => &mut o.run_id,
            "--completed-at" => &mut o.completed_at,
            _ => refuse!("ci-webhook: unknown option {arg} (--help lists them)"),
        };
        match args.next() {
            Some(value) => slot.clone_from(value),
            None => refuse!("ci-webhook: {arg} needs a value"),
        }
    }
    if let Some(base) = o.base.strip_suffix('/') {
        o.base = base.to_string();
    }
    if o.sha.is_empty() && !o.ping {
        refuse!("ci-webhook: --sha is required");
    }
    Ok(Some(o))
}

fn now() -> Result<std::time::Duration> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?)
}

/// A version 7 UUID: 48 bits of milliseconds, then random bits, so recent means creation order.
pub(super) fn uuid7() -> Result<String> {
    let mut r = [0_u8; 10];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut r)?;
    let ms = u64::try_from(now()?.as_millis())?;
    Ok(format!(
        "{:08x}-{:04x}-7{:03x}-{:04x}-{:012x}",
        ms >> 16,
        ms & 0xffff,
        u16::from_be_bytes([r[0], r[1]]) & 0x0fff,
        0x8000 | (u16::from_be_bytes([r[2], r[3]]) & 0x3fff),
        u64::from_be_bytes([0, 0, r[4], r[5], r[6], r[7], r[8], r[9]]),
    ))
}

/// The standard output of a command that must succeed, without its trailing newlines.
fn output(command: &mut Command) -> Result<String> {
    let out = command
        .stderr(Stdio::inherit())
        .output()
        .with_context(|| format!("run {command:?}"))?;
    if !out.status.success() {
        pass_on(out.status.code().unwrap_or(1))?;
    }
    Ok(String::from_utf8(out.stdout)?
        .trim_end_matches('\n')
        .to_string())
}

fn jq(vars: &[(&str, &str)], json: &[(&str, &str)], program: &str) -> Result<String> {
    let mut jq = Command::new("jq");
    jq.arg("-cn");
    for (name, value) in vars {
        jq.args(["--arg", name, value]);
    }
    for (name, value) in json {
        jq.args(["--argjson", name, value]);
    }
    output(jq.arg(program))
}

/// HMAC-SHA-256 of `message` as lowercase hex.
fn hmac(secret: &str, message: &str) -> Result<String> {
    let dir = TempDir::new("ci-webhook-hmac")?;
    let file = dir.path().join("message");
    std::fs::write(&file, message)?;
    let line = output(
        Command::new("openssl")
            .args(["dgst", "-sha256", "-hmac", secret, "-r"])
            .stdin(std::fs::File::open(&file)?),
    )?;
    Ok(line.split(' ').next().unwrap_or_default().to_string())
}

/// What to send: the path, the headers and the body; and the status that counts as success.
#[derive(Debug)]
struct Report {
    path: &'static str,
    headers: Vec<String>,
    body: String,
    expect: String,
}

fn report(o: &Options) -> Result<Report> {
    let repository: &[(&str, &str)] = &[
        ("sha", &o.sha),
        ("name", &o.name),
        ("conclusion", &o.conclusion),
        ("branch", &o.branch),
        ("url", &o.url),
        ("summary", &o.summary),
    ];
    match o.shape.as_str() {
        "generic" => {
            let mut vars = vec![("repo", o.repo.as_str())];
            vars.extend_from_slice(repository);
            let body = jq(&vars, &[], GENERIC_BODY)?;
            // The signature covers "<timestamp>.<body>", the timestamp as sent, then a full stop,
            // then the exact body bytes.
            let timestamp = if o.timestamp.is_empty() {
                now()?.as_secs().to_string()
            } else {
                o.timestamp.clone()
            };
            let signature = hmac(&o.secret, &format!("{timestamp}.{body}"))?;
            Ok(Report {
                path: "/webhooks/ci",
                headers: vec![
                    "Content-Type: application/json".into(),
                    format!("X-Vymalo-Delivery: {}", o.delivery),
                    format!("X-Vymalo-Timestamp: {timestamp}"),
                    format!("X-Vymalo-Signature-256: sha256={signature}"),
                ],
                body,
                expect: o.expect.clone(),
            })
        }
        "github" => {
            let (event, default, body) = if o.ping {
                ("ping", "204", jq(&[], &[], PING_BODY)?)
            } else {
                // The repository's web address: the repository without `.git`.
                let html = o.repo.strip_suffix(".git").unwrap_or(&o.repo);
                // The head repository of a workflow run is the repository, or (--fork) another one.
                let head = if o.fork { "2" } else { "1" };
                let mut vars = vec![("event", o.event.as_str()), ("html", html)];
                vars.extend_from_slice(repository);
                vars.push(("at", &o.completed_at));
                let body = match jq(&vars, &[("id", &o.run_id), ("head", head)], GITHUB_BODY) {
                    Ok(body) => body,
                    Err(_) => refuse!("ci-webhook: --event must be check_run or workflow_run"),
                };
                (o.event.as_str(), "202", body)
            };
            // GitHub signs the raw body alone (no timestamp) and names the event and the delivery.
            let signature = hmac(&o.secret, &body)?;
            Ok(Report {
                path: "/webhooks/github",
                headers: vec![
                    "Content-Type: application/json".into(),
                    "User-Agent: GitHub-Hookshot/dev".into(),
                    format!("X-GitHub-Event: {event}"),
                    format!("X-GitHub-Delivery: {}", o.delivery),
                    format!("X-Hub-Signature-256: sha256={signature}"),
                ],
                body,
                expect: if o.expect == "202" {
                    default.into()
                } else {
                    o.expect.clone()
                },
            })
        }
        other => refuse!("ci-webhook: unknown --shape '{other}' (generic or github)"),
    }
}

/// What a delivery got: the status line, the body of the answer, and whether the status was the one
/// expected.
struct Sent {
    line: String,
    text: Vec<u8>,
    expected: bool,
    expect: String,
}

fn post(o: &mut Options) -> Result<Sent> {
    if o.delivery.is_empty() {
        o.delivery = uuid7()?;
    }
    if o.run_id.is_empty() {
        let id = now()?.as_secs() * 1000 + u64::from(std::process::id() % 1000);
        o.run_id = id.to_string();
    }
    if o.completed_at.is_empty() {
        o.completed_at = output(Command::new("date").args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]))?;
    }
    let report = report(o)?;
    let tmp = TempDir::new("ci-webhook")?;
    let answer = tmp.path().join("answer");
    let url = format!("{}{}", o.base, report.path);
    let mut curl = Command::new("curl");
    curl.args(["-sS", "-o"]).arg(&answer);
    curl.args(["-w", "%{http_code}", "--max-time", "30", "-X", "POST", &url]);
    for header in &report.headers {
        curl.args(["-H", header]);
    }
    let out = curl
        .args(["--data-binary", &report.body])
        .stderr(Stdio::inherit())
        .output()
        .context("run curl")?;
    if !out.status.success() {
        refuse!("ci-webhook: cannot reach {url}");
    }
    let status = String::from_utf8(out.stdout)?;
    let what = if o.ping {
        "ping".to_string()
    } else {
        let short: String = o.sha.chars().take(7).collect();
        format!("{} {} on {short}", o.conclusion, o.name)
    };
    Ok(Sent {
        line: format!(
            "HTTP {status} ({}, delivery {}, {what})",
            o.shape, o.delivery
        ),
        text: std::fs::read(&answer).unwrap_or_default(),
        expected: status == report.expect,
        expect: report.expect,
    })
}

fn send(o: &mut Options) -> Result<()> {
    let sent = post(o)?;
    println!("{}", sent.line);
    if !sent.text.is_empty() {
        // A reader that stopped after the status line (`| head -n 1`) is not an error.
        let _ = writeln!(std::io::stdout(), "{}", String::from_utf8_lossy(&sent.text));
    }
    if !sent.expected {
        eprintln!("ci-webhook: expected HTTP {}", sent.expect);
        return Err(Exit(1).into());
    }
    Ok(())
}

/// One delivery, for a scenario: its status line. A status that is not the expected one is said on
/// stderr. `env` gives the variables.
pub(super) fn status_line(args: &[String], env: &dyn Fn(&str) -> Option<String>) -> Result<String> {
    let Some(mut options) = parse(args, env)? else {
        return Ok(String::new());
    };
    let sent = post(&mut options)?;
    if !sent.expected {
        eprintln!("ci-webhook: expected HTTP {}", sent.expect);
    }
    Ok(sent.line)
}

pub fn run(args: &[String]) -> Result<()> {
    match parse(args, &|name| std::env::var(name).ok())? {
        None => print!("{USAGE}"),
        Some(mut options) => send(&mut options)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use anyhow::bail;

    use super::*;
    use crate::util::Refused;

    fn words(args: &str) -> Vec<String> {
        args.split_whitespace().map(String::from).collect()
    }

    /// Answers one request with `status`, and gives the URL.
    fn answering(status: &'static str) -> Result<String> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}", listener.local_addr()?);
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0_u8; 8192];
                let _ = stream.read(&mut buf);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
        });
        Ok(url)
    }

    fn post(status: &'static str, more: &str) -> Result<Result<()>> {
        let base = answering(status)?;
        Ok(run(&words(&format!(
            "--base {base} --sha 1111111111111111111111111111111111111111 {more}"
        ))))
    }

    #[test]
    fn the_status_asked_for_is_success() -> Result<()> {
        assert!(post("202 Accepted", "")?.is_ok());
        assert!(post("401 Unauthorized", "--expect 401")?.is_ok());
        assert!(post("204 No Content", "--shape github --ping")?.is_ok());
        Ok(())
    }

    #[test]
    fn another_status_exits_non_zero() -> Result<()> {
        let error = post("401 Unauthorized", "")?.err();
        assert_eq!(
            error.and_then(|e| e.downcast_ref::<Exit>().map(|x| x.0)),
            Some(1)
        );
        Ok(())
    }

    #[test]
    fn bad_arguments_are_refused() {
        for args in [
            "",
            "--sha",
            "--nope",
            "--sha a --shape other",
            "--sha a --shape github --event push",
        ] {
            let error = run(&words(args)).err();
            assert!(
                error.is_some_and(|e| e.is::<Refused>()),
                "{args:?} is not refused"
            );
        }
    }

    #[test]
    fn the_delivery_id_is_a_version_7_uuid() -> Result<()> {
        let id = uuid7()?;
        let parts: Vec<usize> = id.split('-').map(str::len).collect();
        assert_eq!(parts, [8, 4, 4, 4, 12]);
        if id.as_bytes()[14] != b'7' {
            bail!("not version 7: {id}");
        }
        Ok(())
    }
}
