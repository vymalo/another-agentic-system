//! `cargo xtask dev try-thread TEXT...`: drive one chat thread against a running orchestrator,
//! over AG-UI, and print its events.
//!
//!     cargo xtask dev try-thread "add a health endpoint"         # mock-coder (see AGENT_ID below)
//!     AGENT_ID=mock-coder-releases RELEASE=staging cargo xtask dev try-thread "do it"
//!     cargo xtask dev try-thread "ask which branch"              # ends `blocked` ...
//!     THREAD_ID=<id> cargo xtask dev try-thread "main"           # ... answer it (a follow-up)
//!
//! It speaks what the web speaks (docs/api/agui.md): a run is one runAgent {agentId} with a thread
//! id the job mints (a UUID v7), whose response streams until the run ends; the thread's state is
//! read from the resource API (getThread); the events printed are the thread's AG-UI frames,
//! replayed by connectThread, mode run.
//!
//! Environment (all optional):
//!   BASE_URL    where the API is served     (default http://127.0.0.1:8080, the compose `edge`)
//!   AGENT_ID    target agent id             (default mock-coder, NOT the default agent of
//!               dev/agents.yaml, which is the real `coder`: use cargo xtask dev e2e coder for that one)
//!   RELEASE     channel or revision         (only for mock-coder-releases)
//!   THREAD_ID   send TEXT as a follow-up to this thread instead of creating one
//!   AUTH_EMAIL  the user (default dev@example.com): a token of the mock issuer
//!               (dev/auth-header.sh), which the compose `edge` wants. Talking to `cargo run`
//!               directly with `auth.mode: proxy_header` (or AUTH_DEV_USER), use
//!               AUTH_MODE=proxy-header: it sends X-Auth-Request-Email, which identifies you.
//!   TIMEOUT     seconds to wait for the thread to stop moving (default 60)
//!
//! Exit status: 0 when the thread ends `done` or `blocked`, 1 on `failed`/`cancelled` or a timeout,
//! 2 without TEXT. Needs curl, jq and sh (for dev/auth-header.sh).

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use crate::ci::upload_e2e::{Rpc, auth_header, new_uuid};
use crate::util::{Cmd, Exit, TempDir, pass_on, which};

/// The body of `runAgent`. The release channel or revision (ADR 0008) travels in forwardedProps,
/// under the extension's URI.
const INPUT: &str = r#"{agentId: $agent, body: {
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}],
    forwardedProps: (if $release == "" then {} else
      {"https://agents.vymalo.com/a2a/extensions/release-channels/v1": {release: $release}} end)
  }}"#;

/// The thread's frames, one line each.
const PRINT: &str = r#"
  to_entries[] | .key as $n | .value
  | ((.metadata // {})["vymalo.actor"].revision // "") as $rev
  | (if $rev == "" then "" else "[\($rev)] " end) as $r
  | "\($n + 1)\t\(.type)\t" + (
      if .type == "TEXT_MESSAGE_START" then "\($r)\(.role)"
      elif .type == "TEXT_MESSAGE_CONTENT" then .delta
      elif .type == "ACTIVITY_SNAPSHOT" then
        "\($r)\(.activityType) " + (
          if .activityType == "vymalo.status" then "\(.content.status): \(.content.detail // "")"
          elif .activityType == "vymalo.artifact" then "\(.content.name) \(.content.uri // .content.text // "")"
          else (.content | tostring) end)
      elif .type == "STATE_SNAPSHOT" then .snapshot.thread.state
      elif .type == "RUN_STARTED" then .runId
      elif .type == "RUN_FINISHED" then (.outcome.type // "success")
      elif .type == "RUN_ERROR" then "\(.code // ""): \(.message)"
      elif .type == "SUBAGENT_STARTED" then "\($r)\(.name)"
      else "" end)"#;

struct Ask {
    agent: String,
    release: String,
    /// Empty: a new thread.
    thread: String,
    text: String,
    timeout: u64,
    /// The bound of a call that is not the run itself (`RPC_TIMEOUT`).
    call_timeout: u64,
}

/// `${NAME:-default}`.
fn var(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.into())
}

fn seconds(name: &str) -> Result<u64> {
    let value = var(name, "60");
    match value.parse() {
        Ok(n) => Ok(n),
        Err(_) => crate::util::refuse!("{name} is no number of seconds: {value}"),
    }
}

pub fn run(words: &[String]) -> Result<()> {
    for tool in ["curl", "jq", "sh"] {
        if which(tool).is_none() {
            bail!("{tool} is needed and is not on PATH");
        }
    }
    // The API wants a bearer token of the mock issuer (ADR 0033): dev/auth-header.sh prints the
    // header line.
    let auth = auth_header(&var("AUTH_EMAIL", "dev@example.com"))?;
    if words.is_empty() {
        eprintln!("usage: cargo xtask dev try-thread TEXT...");
        return Err(Exit(2).into());
    }
    let ask = Ask {
        agent: var("AGENT_ID", "mock-coder"),
        release: var("RELEASE", ""),
        thread: var("THREAD_ID", ""),
        text: words.join(" "),
        timeout: seconds("TIMEOUT")?,
        call_timeout: seconds("RPC_TIMEOUT")?,
    };
    let base = var("BASE_URL", "http://127.0.0.1:8080");
    drive(base.trim_end_matches('/'), auth, &ask)
}

/// `jq <args> <program> [file]`: its output; a jq that fails ends the job with its exit code.
fn jq(args: &[&str], program: &str, file: Option<&Path>) -> Result<String> {
    let mut cmd = Cmd::new("jq").args(args).arg(program);
    if let Some(file) = file {
        cmd = cmd.arg(file);
    }
    let (code, out) = cmd.output_code()?;
    pass_on(code)?;
    Ok(out)
}

/// The first `max` bytes of a file, as `head -c` shows them.
fn head(path: &Path, max: usize) -> String {
    let bytes = fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&bytes[..bytes.len().min(max)]).into_owned()
}

fn drive(base: &str, auth: String, ask: &Ask) -> Result<()> {
    let tmp = TempDir::new("try-thread")?;
    let rpc = Rpc {
        base: base.to_string(),
        auth,
        tmp: tmp.path().to_path_buf(),
        n: Cell::new(0),
    };
    let id = if ask.thread.is_empty() {
        new_uuid()?
    } else {
        ask.thread.clone()
    };
    let (run_id, message_id) = (new_uuid()?, new_uuid()?);
    let mut args: Vec<&str> = vec!["-nc"];
    for (name, value) in [
        ("agent", &ask.agent),
        ("thread", &id),
        ("run", &run_id),
        ("msg", &message_id),
        ("text", &ask.text),
        ("release", &ask.release),
    ] {
        args.extend(["--arg", name, value.as_str()]);
    }
    let input = jq(&args, INPUT, None)?;
    eprintln!("thread {id}");

    // The response streams until the run ends (a finished, blocked or failed run), or until
    // TIMEOUT. Closing it early would not cancel the run; the state loop below is what decides.
    let deadline = Instant::now() + Duration::from_secs(ask.timeout);
    let frames = tmp.path().join("run.frames");
    let code = rpc.frames_code(ask.timeout, "runAgent", input.trim(), &frames);
    if code != "200" {
        eprintln!(
            "runAgent {} answered HTTP {code}: {}",
            ask.agent,
            head(&frames, 400)
        );
        return Err(Exit(1).into());
    }

    let thread_args = jq(&["-nc", "--arg", "t", &id], "{threadId: $t}", None)?;
    let body = tmp.path().join("thread.json");
    let state = loop {
        let _ = fs::remove_file(&body);
        let answer = rpc.call(
            &rpc.auth,
            ask.call_timeout,
            "getThread",
            thread_args.trim(),
            &body,
        );
        if !answer.status.starts_with('2') {
            eprintln!(
                "rpc: getThread answered HTTP {} {}",
                answer.status,
                answer.err.trim_end()
            );
        }
        if !body.is_file() {
            fs::write(&body, "")?;
        }
        let state = jq(&["-r"], ".state", Some(&body))?.trim_end().to_string();
        if matches!(state.as_str(), "done" | "blocked" | "failed" | "cancelled") {
            break state;
        }
        if Instant::now() >= deadline {
            eprintln!("timed out in state {state}");
            return Err(Exit(1).into());
        }
        std::thread::sleep(Duration::from_millis(500));
    };

    // The thread's frames: the whole conversation, every run. `mode=run` ends the stream once the
    // replay is done and no run is open. A replay that fails says why and prints no event.
    let replay = tmp.path().join("replay.frames");
    let args = jq(
        &["-nc", "--arg", "t", &id],
        r#"{threadId: $t, mode: "run"}"#,
        None,
    )?;
    let (ok, answer) = rpc.frames(ask.call_timeout, "connectThread", args.trim(), &replay);
    let events = tmp.path().join("events.ndjson");
    let lines = if ok {
        Rpc::events_of(&replay)
    } else {
        eprintln!(
            "rpc: connectThread answered HTTP {} {}",
            answer.status,
            answer.err.trim_end()
        );
        Vec::new()
    };
    fs::write(&events, lines.join("\n")).context("write the events")?;
    print!("{}", jq(&["-rs"], PRINT, Some(&events))?);
    eprintln!("state: {state}");
    match state.as_str() {
        "done" | "blocked" => Ok(()),
        _ => Err(Exit(1).into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::scratch;

    fn lines(events: &str) -> String {
        let file = scratch("try-thread-print").join("events");
        fs::write(&file, events).unwrap();
        jq(&["-rs"], PRINT, Some(&file)).unwrap()
    }

    #[test]
    fn an_event_is_one_numbered_line() {
        let events = r#"{"type":"RUN_STARTED","runId":"r1"}
{"type":"TEXT_MESSAGE_START","role":"assistant","metadata":{"vymalo.actor":{"revision":"v2"}}}
{"type":"ACTIVITY_SNAPSHOT","activityType":"vymalo.status","content":{"status":"working"}}
{"type":"RUN_FINISHED"}"#;
        assert_eq!(
            lines(events),
            "1\tRUN_STARTED\tr1\n2\tTEXT_MESSAGE_START\t[v2] assistant\n\
             3\tACTIVITY_SNAPSHOT\tvymalo.status working: \n4\tRUN_FINISHED\tsuccess\n"
        );
    }

    #[test]
    fn a_release_goes_under_the_extension_uri() {
        let input = |release: &str| {
            let mut args = vec!["-nc"];
            for name in ["agent", "thread", "run", "msg", "text"] {
                args.extend(["--arg", name, "x"]);
            }
            args.extend(["--arg", "release", release]);
            jq(&args, INPUT, None).unwrap()
        };
        assert!(input("").contains(r#""forwardedProps":{}"#));
        assert!(input("staging").contains(
            r#""forwardedProps":{"https://agents.vymalo.com/a2a/extensions/release-channels/v1":{"release":"staging"}}"#
        ));
    }

    #[test]
    fn a_server_that_does_not_answer_is_exit_1() {
        let ask = Ask {
            agent: "a".into(),
            release: String::new(),
            thread: "t".into(),
            text: "hi".into(),
            timeout: 5,
            call_timeout: 5,
        };
        // Nothing listens on port 1.
        let error = drive("http://127.0.0.1:1", String::new(), &ask).expect_err("fails");
        assert_eq!(error.downcast_ref::<Exit>().map(|e| e.0), Some(1));
    }
}
