//! `cargo xtask dev export-thread THREAD_ID [OUT_FILE | -]`: saves one chat thread as a JSON file,
//! to send to a developer. It is the file the web's "Export JSON" button downloads (the
//! `exportThread` procedure, orchestrator/schema/chat/files.cstack; dev/README.md, section "Share a
//! chat with a developer").
//!
//!     cargo xtask dev export-thread 0190a1b2-...             # writes thread-0190a1b2-....json here
//!     cargo xtask dev export-thread 0190a1b2-... chat.json   # writes chat.json
//!     cargo xtask dev export-thread 0190a1b2-... -           # writes the document to stdout
//!
//! The thread id is in the address bar of the thread (`/threads/<id>`), and `thread <id>` on the
//! first line of `cargo xtask dev try-thread`. The file is the whole chat: the thread, its full job,
//! the agent binding and every event of the log in order. It holds what you and the agents wrote,
//! and your e-mail address as the author of your messages; it holds no credential of the
//! orchestrator. Read it before you send it: a person can paste anything into a chat.
//!
//! The job prints the path it wrote and a one-line summary on stderr, and checks the document is
//! what it says it is (`format`, `version`, and that the events start at 1 and run without a gap).
//!
//! Environment (all optional):
//!   BASE_URL    where the API is served     (default http://127.0.0.1:${EDGE_PORT:-8080}, the
//!               compose `edge`)
//!   AUTH_EMAIL  the user (default dev@example.com): a token of the mock issuer,
//!               dev/auth-header.sh (AUTH_MODE=proxy-header sends X-Auth-Request-Email to an
//!               orchestrator without the edge). Another user than the thread's owner is a 404, as
//!               in the web (an administrator reads every thread).
//!   RPC_TIMEOUT seconds that bound the call (default 60); RPC_BASE and RPC_AUTH name another base
//!               or header line, as in dev/lib/rpc.sh.
//!
//! Exit status: 0 when the file was written and checks out, 2 on a bad argument, 1 otherwise (the
//! server's problem is printed when it refused). Needs curl, jq and sh (for dev/auth-header.sh).

use std::cell::Cell;
use std::fs;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::ci::upload_e2e::{Rpc, auth_header};
use crate::util::{Cmd, Exit, TempDir, which};

/// The document is what it says it is: our format, a version this job knows, and a log without a
/// gap. The answer is the one-line summary; anything else selects nothing and `jq -e` fails.
const SUMMARY: &str = r#"
  select(.format == "another-agentic-system/thread-export" and .version == 1)
  | select([.events[].seq] == [range(1; (.events | length) + 1)])
  | "\(.events | length) events, state \(.thread.state)"
    + (if .job.attempt then ", attempt \(.job.attempt)" else "" end)
    + (if .eventsTruncated then ", TRUNCATED: the log is longer than the export reads" else "" end)
"#;

/// The thread id and the file it goes to, from the words of the command line.
fn arguments(args: &[String]) -> Result<(String, String)> {
    if args.is_empty() || args.len() > 2 {
        eprintln!("usage: cargo xtask dev export-thread THREAD_ID [OUT_FILE | -]");
        return Err(Exit(2).into());
    }
    let id = args[0].clone();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        eprintln!("FAIL '{id}' is not a thread id (a UUID)");
        return Err(Exit(2).into());
    }
    let out = args
        .get(1)
        .filter(|a| !a.is_empty())
        .cloned()
        .unwrap_or_else(|| format!("thread-{id}.json"));
    Ok((id, out))
}

/// `${NAME:-default}`.
fn var(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.into())
}

/// `jq <args> <program> <file>`: the exit code and the output.
fn jq(args: &[&str], program: &str, file: &Path) -> Result<(i32, String)> {
    Cmd::new("jq")
        .args(args)
        .arg(program)
        .arg(file)
        .output_code()
}

/// The first `max` bytes of a file, as `$(head -c)` shows them: without the trailing newlines.
fn head(path: &Path, max: usize) -> String {
    let bytes = fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&bytes[..bytes.len().min(max)])
        .trim_end_matches('\n')
        .to_string()
}

fn fail(message: String) -> anyhow::Error {
    eprintln!("FAIL {message}");
    Exit(1).into()
}

pub fn run(args: &[String]) -> Result<()> {
    let (id, out) = arguments(args)?;
    for tool in ["curl", "jq", "sh"] {
        if which(tool).is_none() {
            bail!("{tool} is needed and is not on PATH");
        }
    }
    let edge = format!("http://127.0.0.1:{}", var("EDGE_PORT", "8080"));
    let base = var("RPC_BASE", &var("BASE_URL", &edge));
    // The API wants a bearer token of the mock issuer, not a header (ADR 0033):
    // dev/auth-header.sh prints the header line.
    let auth = auth_header(&var("AUTH_EMAIL", "dev@example.com"))?;
    let auth = var("RPC_AUTH", &auth);
    let timeout = var("RPC_TIMEOUT", "60");
    let timeout = match timeout.parse() {
        Ok(n) => n,
        Err(_) => crate::util::refuse!("RPC_TIMEOUT is no number of seconds: {timeout}"),
    };
    export(base.trim_end_matches('/'), auth, timeout, &id, &out)
}

fn export(base: &str, auth: String, timeout: u64, id: &str, out: &str) -> Result<()> {
    let tmp = TempDir::new("export-thread")?;
    let rpc = Rpc {
        base: base.to_string(),
        auth,
        tmp: tmp.path().to_path_buf(),
        n: Cell::new(0),
    };
    let (document, head_file) = (tmp.path().join("export.json"), tmp.path().join("head.json"));
    // `exportThread` answers a stream of file frames (ADR 0133), joined into the document. The head
    // says the media type.
    let args = format!(r#"{{"threadId":"{id}"}}"#);
    let code = rpc.file(
        &rpc.auth,
        timeout,
        "exportThread",
        &args,
        &document,
        &head_file,
    );
    if code != "200" {
        return Err(fail(format!(
            "exportThread answered {}: {}",
            if code.is_empty() { "none" } else { &code },
            head(&head_file, 400)
        )));
    }
    let media = jq(&["-r"], ".mediaType // empty", &head_file)?
        .1
        .trim_end_matches('\n')
        .to_string();
    if media != "application/json" {
        return Err(fail(format!(
            "the export is '{media}', not application/json"
        )));
    }
    let (code, summary) = jq(&["-er"], SUMMARY, &document)?;
    if code != 0 {
        return Err(fail(
            "the answer is not a version 1 thread export with a gapless log".to_string(),
        ));
    }
    if out == "-" {
        std::io::stdout()
            .write_all(&fs::read(&document)?)
            .context("write the document to stdout")?;
    } else {
        fs::copy(&document, out).with_context(|| format!("write {out}"))?;
        eprintln!("wrote {out}");
    }
    eprintln!("thread {id}: {}", summary.trim_end_matches('\n'));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::scratch;

    fn words(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_string()).collect()
    }

    fn code(error: anyhow::Error) -> Option<i32> {
        error.downcast_ref::<Exit>().map(|e| e.0)
    }

    #[test]
    fn a_bad_argument_is_exit_2() {
        for bad in [&[][..], &["a", "b", "c"], &["../x"], &[""]] {
            assert_eq!(code(arguments(&words(bad)).expect_err("refused")), Some(2));
        }
        assert_eq!(
            arguments(&words(&["0190a1b2-ffff"])).unwrap(),
            ("0190a1b2-ffff".into(), "thread-0190a1b2-ffff.json".into())
        );
        assert_eq!(arguments(&words(&["a1", "-"])).unwrap().1, "-");
    }

    #[test]
    fn the_summary_refuses_another_format_version_or_a_gap() {
        let file = scratch("export-thread-summary").join("d.json");
        let summary = |document: &str| {
            fs::write(&file, document).unwrap();
            jq(&["-er"], SUMMARY, &file).unwrap()
        };
        let good = r#"{"format":"another-agentic-system/thread-export","version":1,"thread":{"state":"done"},
            "job":{"attempt":2},"events":[{"seq":1},{"seq":2}],"eventsTruncated":true}"#;
        assert_eq!(
            summary(good),
            (
                0,
                "2 events, state done, attempt 2, TRUNCATED: the log is longer than the export reads\n"
                    .into()
            )
        );
        for bad in [
            good.replace("thread-export", "other"),
            good.replace(r#""version":1"#, r#""version":2"#),
            good.replace(r#"{"seq":2}"#, r#"{"seq":3}"#),
            good.replace(r#"{"seq":1},"#, ""),
        ] {
            assert_ne!(summary(&bad).0, 0, "{bad}");
        }
    }

    #[test]
    fn a_server_that_does_not_answer_is_exit_1() {
        // Nothing listens on port 1.
        let error = export("http://127.0.0.1:1", String::new(), 5, "a1", "-").expect_err("fails");
        assert_eq!(code(error), Some(1));
    }
}
