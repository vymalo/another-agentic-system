//! What the scenarios of attached tools, sharing, the registry and the workspaces share: `jq` with
//! named arguments, a run read as events, and the waits that end at the states a step can end in.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::docker::Docker;
use super::rpc::{Arg, Reply, Rpc, auth_header, events_of};
use super::{Env, Sheet, Stop, jq, jq_or, jqr};
use crate::util::TempDir;

/// `jq -r --arg/--argjson ... <program>` over `input`: whether it left with 0, and what it printed.
pub(super) fn asked(input: &str, args: &[Arg], program: &str) -> Result<(bool, String)> {
    jq(&words("-r", args, program), input)
}

/// What [`asked`] printed, whether or not it failed.
pub(super) fn show(input: &str, args: &[Arg], program: &str) -> Result<String> {
    Ok(asked(input, args, program)?.1)
}

/// What [`asked`] printed, and `otherwise` when jq failed (`... || echo otherwise`).
pub(super) fn show_or(input: &str, args: &[Arg], program: &str, otherwise: &str) -> Result<String> {
    let (ok, out) = asked(input, args, program)?;
    Ok(if ok { out } else { otherwise.to_string() })
}

/// Whether `jq -e` says yes.
pub(super) fn holds(input: &str, args: &[Arg], program: &str) -> Result<bool> {
    Ok(jq(&words("-e", args, program), input)?.0)
}

/// A JSON document made of the arguments alone (`jq -cn`).
pub(super) fn made(args: &[Arg], program: &str) -> Result<String> {
    Ok(jq(&words("-cn", args, program), "")?.1)
}

fn words<'a>(flag: &'a str, args: &[Arg<'a>], program: &'a str) -> Vec<&'a str> {
    let mut all = vec![flag];
    for arg in args {
        match arg {
            Arg::Text(name, value) => all.extend(["--arg", name, value]),
            Arg::Json(name, value) => all.extend(["--argjson", name, value]),
        }
    }
    all.push(program);
    all
}

/// The edge, `BASE_URL`.
pub(super) fn edge(env: &Env) -> String {
    let default = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    env.url("BASE_URL", &default)
}

/// A mock on this machine: the URL of `variable`, else the port of `port_variable`.
pub(super) fn mock(env: &Env, variable: &str, port_variable: &str, port: &str) -> String {
    let default = format!("http://127.0.0.1:{}", env.or(port_variable, port));
    env.url(variable, &default)
}

/// The stack, asked as `email`.
pub(super) fn person(env: &Env, email: &str) -> Result<Rpc> {
    Rpc::new(env, &edge(env), auth_header(env, email)?)
}

/// The events of an array of frames, as an array.
pub(super) fn events(frames: &str) -> Result<String> {
    Ok(jq(&["-s", "."], &events_of(frames)?)?.1)
}

/// How the run of these frames ended: `success`, `interrupt`, `error: <code>`, or empty.
pub(super) fn outcome(frames: &str) -> Result<String> {
    jqr(
        r#"[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last
    | if . == null then "" elif .type == "RUN_ERROR" then "error: \(.code // "")" else (.outcome.type // "success") end"#,
        &events(frames)?,
    )
}

/// The thread's state, empty when it is not read.
pub(super) fn state(rpc: &Rpc, thread: &str) -> Result<String> {
    let reply = rpc.call("getThread", &[Arg::Text("threadId", thread)])?;
    jqr(".state // empty", &reply.body)
}

/// Asks every 2 s until the thread is in one of `wanted`, `failed` or `cancelled`, for at most
/// `seconds`; the last state seen, `unknown` when there was none.
pub(super) fn wait_for(rpc: &Rpc, thread: &str, wanted: &[&str], seconds: u64) -> Result<String> {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        let now = state(rpc, thread)?;
        if wanted.contains(&now.as_str()) || ["failed", "cancelled"].contains(&now.as_str()) {
            return Ok(now);
        }
        if Instant::now() >= deadline {
            return Ok(if now.is_empty() {
                "unknown".into()
            } else {
                now
            });
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// The capabilities of an agent, with `otherwise` after what a refused call answered.
pub(super) fn capabilities(rpc: &Rpc, agent: &str, otherwise: &str) -> Result<String> {
    let reply = rpc.call("getAgentCapabilities", &[Arg::Text("agentId", agent)])?;
    Ok(if reply.ok() {
        reply.body
    } else {
        format!("{}\n{otherwise}", reply.body)
    })
}

/// `curl <args>`: whether it left with 0, what it printed, and what it said on stderr.
pub(super) fn curl(args: &[&str]) -> Result<(bool, String, String)> {
    let out = Command::new("curl")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .context("run curl")?;
    let text = |bytes: &[u8]| {
        String::from_utf8_lossy(bytes)
            .trim_end_matches('\n')
            .to_string()
    };
    Ok((out.status.success(), text(&out.stdout), text(&out.stderr)))
}

/// What a request that carries no credential of any kind was answered.
pub(super) struct Anonymous {
    pub(super) status: String,
    pub(super) headers: String,
    pub(super) body: String,
}

/// Such a request of `path`, with `more` arguments of curl. A redirect is not followed.
pub(super) fn anonymous(base: &str, method: &str, path: &str, more: &[&str]) -> Result<Anonymous> {
    let dir = TempDir::new("anonymous")?;
    let file = |name: &str| dir.path().join(name).display().to_string();
    let (body, headers) = (file("body"), file("headers"));
    let url = format!("{base}{path}");
    let mut args = vec!["-sS", "--max-time", "60", "-o", &body, "-D", &headers];
    args.extend(["-w", "%{http_code}"]);
    if method == "HEAD" {
        args.push("-I");
    } else {
        args.extend(["-X", method]);
    }
    args.extend(more);
    args.push(&url);
    let (_, status, _) = curl(&args)?;
    // No file is no answer: the status says so.
    let read = |path: &str| {
        let bytes = std::fs::read(path).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    };
    Ok(Anonymous {
        status,
        headers: read(&headers),
        body: read(&body),
    })
}

/// The value of a response header, the last one when it is repeated; empty when there is none.
pub(super) fn header<'a>(headers: &'a str, name: &str) -> &'a str {
    headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .rfind(|(n, _)| n.eq_ignore_ascii_case(name))
        .map_or("", |(_, value)| value.trim())
}

/// The names of `values` this text holds, by their first `shown` characters.
pub(super) fn held(text: &str, values: &[&str], shown: usize) -> Vec<String> {
    values
        .iter()
        .filter(|v| text.contains(**v))
        .map(|v| format!("{}...", v.chars().take(shown).collect::<String>()))
        .collect()
}

/// `ok name: want`, else `FAIL name: got '...', want '...'`.
pub(super) fn same(sheet: &mut Sheet, name: &str, got: &str, want: &str) {
    sheet.check(
        got == want,
        &format!("{name}: {want}"),
        &format!("{name}: got '{got}', want '{want}'"),
    );
}

/// The status and body of the calls of a scenario, and everything the API said in them: what a secret
/// is looked for in.
#[derive(Default)]
pub(super) struct Said {
    pub(super) seen: String,
}

impl Said {
    /// A call of `person`, whatever it answers.
    pub(super) fn call(&mut self, person: &Rpc, procedure: &str, args: &[Arg]) -> Result<Reply> {
        let reply = person.call(procedure, args)?;
        self.keep(&reply.body);
        Ok(reply)
    }

    pub(super) fn keep(&mut self, text: &str) {
        self.seen.push_str(text);
        self.seen.push('\n');
    }
}

/// The body of a server a person adds, with a `secret` or none.
pub(super) fn tool_server(
    name: &str,
    url: &str,
    auth: &str,
    secret: Option<&str>,
) -> Result<String> {
    let mut args = vec![
        Arg::Text("name", name),
        Arg::Text("url", url),
        Arg::Json("auth", auth),
    ];
    args.extend(secret.map(|s| Arg::Text("secret", s)));
    let secret = if secret.is_some() {
        ", secret: $secret"
    } else {
        ""
    };
    made(
        &args,
        &format!("{{name: $name, url: $url, auth: $auth{secret}}}"),
    )
}

/// Deletes every MCP server the person added; a listing that is refused leaves them.
pub(super) fn forget_tool_servers(said: &mut Said, person: &Rpc) -> Result<()> {
    let listed = said.call(person, "listUserToolServers", &[])?;
    if listed.status != "200" {
        return Ok(());
    }
    for id in jqr(".servers[].id", &listed.body)?.lines() {
        said.call(person, "deleteUserToolServer", &[Arg::Text("serverId", id)])?;
    }
    Ok(())
}

/// Whether the person of this getMe holds a permission.
pub(super) fn permitted(me: &str, permission: &str) -> Result<(bool, String)> {
    let held = jq_or(
        r#"[.permissions[].permission] | join(",")"#,
        me,
        "unreadable",
    )?;
    Ok((held.split(',').any(|p| p == permission), held))
}

/// Why the compose project of this checkout cannot be asked, if it cannot.
pub(super) fn no_stack(docker: &Docker) -> Result<Option<String>> {
    Ok(if !docker.found() {
        Some("docker is not installed here".into())
    } else if !docker.run(&["compose", "version"])?.status.success() {
        Some("docker compose is not available here".into())
    } else if docker.app(&["ps", "-q", "postgres"])?.stdout.is_empty() {
        Some("the compose project of compose.yaml has no postgres: the stack is not up from this checkout".into())
    } else {
        None
    })
}

/// The log of a service, stdout and stderr, or what was said when it cannot be read.
pub(super) fn log_of_service(
    docker: &Docker,
    service: &str,
) -> Result<std::result::Result<String, String>> {
    let out = docker.app(&["logs", "--no-color", service])?;
    let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
    Ok(if out.status.success() {
        Ok(text)
    } else {
        Err(text)
    })
}

/// The end of a scenario that cannot go on: its verdict line is still said.
#[derive(Debug)]
pub(super) struct Judged;

impl std::fmt::Display for Judged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the scenario ended at a failed check")
    }
}

impl std::error::Error for Judged {}

/// A FAIL line that ends the scenario (`bad ...; finish`).
pub(super) fn give_up<T>(sheet: &mut Sheet, what: &str) -> Result<T> {
    sheet.bad(what);
    Err(Judged.into())
}

/// The verdict of a scenario, one that [`give_up`] ended included.
pub(super) fn verdict(sheet: &mut Sheet, body: Result<()>, name: &str) -> Result<i32> {
    let body = match body {
        Err(e) if e.is::<Judged>() => Ok(()),
        other => other,
    };
    super::finished(sheet, body, name)
}

/// The FAIL line of a run that was not answered 200, which ends the scenario.
pub(super) fn not_answered<T>(
    sheet: &mut Sheet,
    agent: &str,
    code: &str,
    reply: &Reply,
) -> Result<T> {
    let what = format!(
        "runAgent {agent} answered HTTP {}: {} {}",
        if code.is_empty() { "none" } else { code },
        super::head(&reply.error, 300),
        super::head(&reply.body, 300)
    );
    give_up(sheet, &what)
}

/// Whether the logs must be readable: in CI, and with `REQUIRE_DOCKER=1`.
pub(super) fn docker_required(env: &Env) -> bool {
    env.get("REQUIRE_DOCKER").as_deref() == Some("1")
        || env.get("GITHUB_ACTIONS").is_some()
        || env
            .get("CI")
            .is_some_and(|ci| !["0", "false"].contains(&ci.as_str()))
}

/// Exit with `code`, after `line` on stderr.
pub(super) fn stop<T>(code: i32, line: &str) -> Result<T> {
    eprintln!("{line}");
    Err(Stop(code).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_header_of_a_name_is_read() {
        let headers = "HTTP/1.1 200 OK\r\nX-A: 1\r\nx-a:  2 \r\n\r\n";
        assert_eq!(header(headers, "X-A"), "2");
        assert_eq!(header(headers, "x-b"), "");
    }

    #[test]
    fn a_scenario_that_gives_up_still_says_its_verdict() -> Result<()> {
        let mut sheet = Sheet::new();
        let body = give_up(&mut sheet, "no answer");
        assert_eq!(verdict(&mut sheet, body, "some e2e")?, 1);
        assert_eq!(sheet.lines, ["FAIL no answer", "some e2e FAILED"]);
        Ok(())
    }

    #[test]
    fn a_ci_that_says_no_needs_no_docker() {
        assert!(!docker_required(&Env::of(&[("CI", "false")])));
        assert!(docker_required(&Env::of(&[("CI", "true")])));
        assert!(docker_required(&Env::of(&[("REQUIRE_DOCKER", "1")])));
    }
}
