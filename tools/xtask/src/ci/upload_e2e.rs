//! System-level test of a large file handed from an agent to a person BY REFERENCE (`uploads/v1`,
//! docs/api/uploads-v1.md, ADR 0058; parity gap 10): the real coder (the image the stack pins, as
//! `coder-share`, no gate) makes an 11 MiB file and shares it with `share_file`. The file is over
//! the coder's inline limit (10 MiB), so the coder asks the orchestrator's thread tools for a slot
//! (`request_upload`), `PUT`s the bytes to the presigned URL of a real S3-compatible server
//! (RustFS), and names the `uploadId` in an artifact that holds no bytes. The orchestrator
//! `HEAD`-checks the object, commits it, and the API serves it to the thread's owner.
//!
//!     cargo xtask ci upload-e2e   # CI: .github/workflows/coder-e2e.yml, "A large file by reference"
//!
//! Start the stack with the override first (dev/compose.upload.yaml says why `run --rm
//! rustfs-bucket` is its own step; the coder image is about 2.9 GB, linux/amd64 only):
//!
//!     export COMPOSE_PROFILES=app,s3
//!     docker compose -f compose.yaml -f dev/compose.upload.yaml run --rm rustfs-bucket
//!     docker compose -f compose.yaml -f dev/compose.upload.yaml up -d --build --wait
//!
//! The agent is `coder-share` and its model script `[mock:upload]` (dev/wiremock/coder-upload,
//! ours; `cargo xtask check agent-mocks` plays it): `start_scratch`; `run` (makes big.bin, 11 MiB of
//! 0xff, a file the model cannot write as text); `share_file` big.bin; then the answer. The job
//! speaks AG-UI as the web does (docs/api/agui.md): runAgent, getThread, connectThread,
//! exportThread, readArtifact, over CrateStack RPC (ADR 0125).
//!
//! It prints one `ok` or `FAIL` line per check and exits 1 if any failed:
//!   * the stack is the upload stack: `coder-share` is listed, RustFS answers ready and holds the
//!     bucket `orch-test`;
//!   * the run ends RUN_FINISHED (success) and the thread `done`, with no `error` in its log;
//!   * OFFERED: the model was offered `share_file`, and its result is the line of a file shared by
//!     upload (adam-rs `Artifact::by_reference_line`), which is what the coder says when it holds
//!     an `uploadId` and no bytes; an inline file would say "Shared big.bin (11534336 bytes, ...)";
//!   * PUT: RustFS holds the object `threads/<thread>/<sha256>`, `HEAD` answers 200 with the
//!     file's size and content type (the bucket took the bytes from a presigned `PUT`, signed for
//!     exactly this key);
//!   * NAMED: the thread has exactly one file artifact, `Big file`: in the frames
//!     (`vymalo.artifact`) and in the log (`artifact`) with the `href`
//!     /api/threads/<thread>/artifacts/<sha256>, the same hash, the size, the file name and the
//!     media type, a reference with no bytes, text or link;
//!   * SECRET: the frames and the export hold no URL of the bucket, no signature (`X-Amz`) and no
//!     `uploadId`;
//!   * READ: readArtifact serves 11534336 bytes whose SHA-256 is the hash, inline and as a
//!     download, and another user gets a 404.
//!
//! What it does not prove (docs/api/uploads-v1/verified.md): AWS S3, the files host (Caddy) and
//! Traefik in front of the bucket, a browser, and a run with no grant (the coder refuses it:
//! adam-rs's own tests).
//!
//! Variables: BASE_URL (http://127.0.0.1:$EDGE_PORT or 8080), RUSTFS_URL
//! (http://127.0.0.1:$RUSTFS_PORT or 9000), MOCK_OPENAI_URL (the journal of the coder's model,
//! port 8091), TIMEOUT (120 s per wait), AUTH_EMAIL and OTHER_EMAIL (users of
//! dev/mock-oidc/users.json). It EMPTIES the request journal of `mock-openai` first. Needs curl
//! and jq (and sha256sum or shasum), and `sh` for dev/auth-header.sh.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

use crate::util::{Cmd, Exit, TempDir, which};

const BUCKET: &str = "orch-test";
const FILE_SIZE: usize = 11_534_336;
const AGENT: &str = "coder-share";
const PROMPT: &str = "[mock:upload] make an 11 MiB file and share it with me";
const CONTENT_TYPE: &str = "application/octet-stream";
const SHARE_RESULT: &str = "Shared big.bin (application/octet-stream) by upload: the file is in the conversation's file store and the person gets it as a download.";

// ---- jq filters (the ones the shell script this replaced ran) ----

/// The last terminal event of a run: `success`, `error: <code>` or nothing.
const OUTCOME: &str = r#"[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last
  | if . == null then "" elif .type == "RUN_ERROR" then "error: \(.code // "")" else (.outcome.type // "success") end"#;

/// What the assistant said: its text messages, each once, joined.
const SAID: &str = r#"reduce .[] as $f ({order: [], text: {}};
    if $f.type == "TEXT_MESSAGE_START" and $f.role == "assistant" then
      (if (.text | has($f.messageId)) then . else (.order += [$f.messageId] | .text[$f.messageId] = "") end)
    elif $f.type == "TEXT_MESSAGE_CONTENT" and (.text | has($f.messageId)) then
      .text[$f.messageId] |= ((if $f.metadata["vymalo.live"].offset != null then .[0:$f.metadata["vymalo.live"].offset] else . end) + $f.delta)
    else . end)
  | [.order[] as $id | .text[$id]] | join(" ")"#;

/// The requests the coder's model mock saw, newest last.
const JOURNAL: &str = r#"[.requests | reverse | .[] | {status: .response.status, body: (.request.body | fromjson? // {})} | select(.body.model == "mock-coder")]"#;

/// The tools the first request offered.
const OFFERED: &str = r#".[0].body | (if (.tool_choice | type) == "object" and .tool_choice.type == "allowed_tools" then .tool_choice.tools else (.tools // []) end)
  | [.[] | (.name // .function.name)] | join(" ")"#;

/// The result of the tool call `$id`, in either shape of the model API.
const TOOL_RESULT: &str = r#"[.[] | ((.body.messages // [])[] | select(.role == "tool" and .tool_call_id == $id) | .content),
  ((.body.input // [])[] | select(.type == "function_call_output" and .call_id == $id) | .output)] | last // empty"#;

/// The `vymalo.artifact` activities of the events, one per message, as their content.
const ARTIFACT_FRAMES: &str = r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact")]
  | reduce .[] as $f ([]; if any(.[]; .messageId == $f.messageId) then . else . + [$f] end) | map(.content)"#;

const FRAME_ROW: &str = r#"first // {} | [.name, .kind, .href, .sha256, (.size | tostring), .filename, .mimeType] | map(. // "-") | join("|")"#;

const LOGGED: &str = r#"[.events[] | select(.kind == "artifact" and .data.file != null)]"#;

const LOGGED_ROW: &str = r#"map(.data.name + ":" + .data.file.sha256 + ":" + (.data.file.size | tostring) + ":" + .data.file.filename) | join(",")"#;

const LOGGED_IS_REFERENCE: &str = r#"all(.[]; .data.text == null and .data.raw == null and .data.uri == null and ((.data | tojson | length) < 600))"#;

const LOG_ERRORS: &str =
    r#"[.events[] | select(.kind == "error") | .data.message // .data] | map(tostring | .[0:160])"#;

const THREAD_PROBLEMS: &str = r#".[] | select(.type == "RUN_ERROR" or (.type == "ACTIVITY_SNAPSHOT" and (.activityType == "vymalo.status" or .activityType == "vymalo.error")))
         | "     \(.type) \(.activityType // "") \(.content.status // "") \(.content.message // .content.detail // .message // "")""#;

const FRAMES_OK: &str = r#"type == "array" and all(.[]; type == "object" and (.kind | IN("event", "cursor", "keepalive")))"#;

const TERMINAL: &str = r#"type == "array" and any(.[]; type == "object" and .kind == "event" and (.event.type | IN("RUN_FINISHED", "RUN_ERROR")))"#;

const LAST_ID: &str = r#"[.[]? | select(type == "object" and .id != null) | .id] | last // empty"#;

const TRUNCATE: &str = r#"if type != "array" then . else
      . as $f | ([range(0; length) | select($f[.].id != null)] | last) as $k
      | (if $k == null then [] else $f[0:($k + 1)] end) end"#;

const COMPACT: &str = r#"if type != "array" then . else
      reduce .[] as $f ({ids: {}, runs: {}, out: []};
        ($f.id) as $id
        | (if $f.kind == "event" then $f.event else null end) as $e
        | (if $e == null then null elif $e.type == "SUBAGENT_STARTED" then $e.subagentRunId else $e.runId end) as $run
        | (if $e != null and ($e.type == "RUN_STARTED" or $e.type == "SUBAGENT_STARTED") then true else false end) as $opens
        | if $id != null and (.ids[($id | tostring)] // false) then .
          elif $opens and $run != null and (.runs[$run] // false) then .
          else .out += [$f]
            | (if $id != null then .ids[($id | tostring)] = true else . end)
            | (if $opens and $run != null then .runs[$run] = true else . end)
          end)
      | .out end"#;

const FILE_FIRST: &str = r#"if type == "array" then (.[0] // {}) else . end | del(.data)"#;

const FILE_IS_WHOLE: &str = r#"type == "array" and .[0].kind == "head" and all(.[]; type == "object" and (.kind | IN("head", "data")))"#;

const FILE_BYTES: &str = r#".[] | select(.kind == "data") | (.data // [])[]"#;

const ERROR_STATUS: &str = r#"{unauthenticated: 401, permission_denied: 403, forbidden: 403, not_found: 404, conflict: 409, aborted: 409,
         failed_precondition: 412, resource_exhausted: 429, too_many_requests: 429, unavailable: 503, invalid_argument: 400,
         bad_request: 400}[.code // ""] // 500"#;

// ---- pure helpers ----

/// A UUID version 7 from a Unix time in milliseconds and ten random bytes, laid out as
/// the script's `uuid` did (48 bits of time, the version nibble 7, the variant bits 10).
fn uuid7(ms: u64, r: [u8; 10]) -> String {
    let rand2 = |a: u8, b: u8| u16::from_be_bytes([a, b]);
    let mut tail = [0u8; 8];
    tail[2..].copy_from_slice(&r[4..]);
    format!(
        "{:08x}-{:04x}-7{:03x}-{:04x}-{:012x}",
        (ms >> 16) & 0xffff_ffff,
        ms & 0xffff,
        rand2(r[0], r[1]) & 0x0fff,
        0x8000 | (rand2(r[2], r[3]) & 0x3fff),
        u64::from_be_bytes(tail),
    )
}

pub fn new_uuid() -> Result<String> {
    use std::io::Read;
    let mut r = [0u8; 10];
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut r))
        .context("read /dev/urandom")?;
    let ms = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
    Ok(uuid7(ms, r))
}

/// A JSON string literal, quoted and escaped.
fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The body of `runAgent`: one user message, the thread and the run named.
fn run_input(thread: &str, run: &str, msg: &str) -> String {
    format!(
        r#"{{"threadId":{},"runId":{},"state":{{}},"tools":[],"context":[],"messages":[{{"id":{},"role":"user","content":{}}}],"forwardedProps":{{}}}}"#,
        json_str(thread),
        json_str(run),
        json_str(msg),
        json_str(PROMPT),
    )
}

/// The arguments of a procedure with text members: `{"a":"x","b":"y"}`.
fn text_args(pairs: &[(&str, &str)]) -> String {
    let members: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{}:{}", json_str(k), json_str(v)))
        .collect();
    format!("{{{}}}", members.join(","))
}

/// `value` of an environment variable, `None` when it is unset or empty (`${VAR:-default}`).
fn nonempty(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.is_empty())
}

/// A base URL: the variable that names it, else `http://127.0.0.1:<port variable or default>`,
/// without a trailing slash.
fn base_url(url: Option<String>, port: Option<String>, default_port: u16) -> String {
    let url = nonempty(url).unwrap_or_else(|| {
        format!(
            "http://127.0.0.1:{}",
            nonempty(port).unwrap_or_else(|| default_port.to_string())
        )
    });
    url.trim_end_matches('/').to_string()
}

fn env_var(name: &str) -> Option<String> {
    nonempty(std::env::var(name).ok())
}

/// The status of an object `HEAD` answer: the second field of its first line.
fn status_line(head: &str) -> String {
    head.lines()
        .next()
        .map(|l| l.trim_end_matches('\r').to_string())
        .unwrap_or_default()
}

/// The value of the first header of that name (case-insensitive), as the script's `s3_header` read it.
fn header_value(head: &str, name: &str) -> String {
    let prefix = format!("{}:", name.to_ascii_lowercase());
    head.lines()
        .map(|l| l.trim_end_matches('\r'))
        .find(|l| l.to_ascii_lowercase().starts_with(&prefix))
        .map(|l| l[prefix.len()..].trim_start_matches(' ').to_string())
        .unwrap_or_default()
}

/// The 64 hex digits that lead a `sha256sum` or `shasum -a 256` line.
fn parse_sha_line(out: &str) -> Option<String> {
    let first = out.split_whitespace().next()?;
    (first.len() == 64 && first.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| first.to_ascii_lowercase())
}

/// Whether the text before a `:9000` ends in an IPv4 address (`[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+`).
fn ends_with_ipv4(before: &str) -> bool {
    let run_len = before
        .bytes()
        .rev()
        .take_while(|b| b.is_ascii_digit() || *b == b'.')
        .count();
    let run = &before[before.len() - run_len..];
    let parts: Vec<&str> = run.split('.').collect();
    parts.len() >= 4
        && parts[parts.len() - 4..]
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Something in `text` that names the bucket's URL, a signature or an upload id: the script's
/// `grep -Eqi 'x-amz|signature=|uploadid|rustfs:9000|<ipv4>:9000'`. Returns up to 40 characters
/// around the first hit.
fn find_leak(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let mut hit: Option<(usize, usize)> = None;
    let mut consider = |at: usize, len: usize| {
        if hit.is_none_or(|(h, _)| at < h) {
            hit = Some((at, len));
        }
    };
    for needle in ["x-amz", "signature=", "uploadid", "rustfs:9000"] {
        if let Some(at) = lower.find(needle) {
            consider(at, needle.len());
        }
    }
    for (at, _) in lower.match_indices(":9000") {
        if ends_with_ipv4(&lower[..at]) {
            consider(at, ":9000".len());
            break;
        }
    }
    hit.map(|(at, len)| {
        let mut from = at.saturating_sub(40);
        while !text.is_char_boundary(from) {
            from -= 1;
        }
        let mut to = (at + len + 40).min(text.len());
        while !text.is_char_boundary(to) {
            to += 1;
        }
        text[from..to].to_string()
    })
}

/// A disposition that is an attachment named big.bin: the script's glob
/// `attachment*"filename=\"big.bin\""*`.
fn is_big_bin_attachment(disposition: &str) -> bool {
    disposition
        .strip_prefix("attachment")
        .is_some_and(|rest| rest.contains("filename=\"big.bin\""))
}

/// The status a file refusal's `code` answers (the first item of the stream is no head).
fn first_item_kind_is_head(kind: &str) -> bool {
    kind == "head"
}

/// The text a failed call shows: at most 300 bytes of it, on a character boundary.
fn clip(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// What the person sees of a body: its first 300 bytes.
fn trimmed(s: &str) -> String {
    clip(s, 300).trim().to_string()
}

// ---- the tools it runs ----

fn jq_run(flags: &[&str], args: &[(&str, &str)], filter: &str, file: &Path) -> Option<String> {
    let mut cmd = Cmd::new("jq").args(flags);
    for (k, v) in args {
        cmd = cmd.args(["--arg", k, v]);
    }
    let (code, out, _) = cmd.arg(filter).arg(file).capture().ok()?;
    (code == 0).then_some(out)
}

/// `jq -r FILTER FILE` without the trailing line end (`$(...)`); `None` when jq fails.
fn jq_text(filter: &str, file: &Path) -> Option<String> {
    jq_run(&["-r"], &[], filter, file).map(|s| s.trim_end_matches('\n').to_string())
}

/// `jq -e FILTER FILE`: whether the result is truthy.
fn jq_true(filter: &str, file: &Path) -> bool {
    Cmd::new("jq")
        .args(["-e", filter])
        .arg(file)
        .capture()
        .is_ok_and(|(code, _, _)| code == 0)
}

/// Rewrites `file` as the output of `jq -c FILTER file`; leaves it when jq fails.
fn jq_replace(filter: &str, file: &Path) {
    if let Some(out) = jq_run(&["-c"], &[], filter, file) {
        let _ = fs::write(file, out);
    }
}

fn sha256_of(file: &Path) -> Result<String> {
    let (prog, args): (&str, &[&str]) = if which("sha256sum").is_some() {
        ("sha256sum", &[])
    } else {
        ("shasum", &["-a", "256"])
    };
    let out = Cmd::new(prog).args(args).arg(file).output()?;
    parse_sha_line(&out).with_context(|| format!("{prog} printed no SHA-256: {out}"))
}

fn size_of(file: &Path) -> u64 {
    fs::metadata(file).map(|m| m.len()).unwrap_or(0)
}

/// The HTTP status of a curl run that wrote its body to `out`; `000` when nothing answered.
fn status_of_curl(code_out: Result<(i32, String, String)>) -> (String, String) {
    match code_out {
        Ok((_, out, err)) => {
            let status = out.trim().to_string();
            (
                if status.is_empty() {
                    "000".into()
                } else {
                    status
                },
                err,
            )
        }
        Err(e) => ("000".into(), format!("{e:#}")),
    }
}

// ---- the RPC client (dev/lib/rpc.sh, the part this job uses) ----

pub struct Rpc {
    pub base: String,
    pub auth: String,
    pub tmp: PathBuf,
    pub n: std::cell::Cell<u32>,
}

/// One call's answer.
pub struct Answer {
    pub status: String,
    pub err: String,
}

impl Rpc {
    fn scratch(&self, label: &str) -> PathBuf {
        self.n.set(self.n.get() + 1);
        self.tmp.join(format!("{label}-{}", self.n.get()))
    }

    /// POSTs `args` to `procedure.NAME`; the body goes to `out`.
    pub fn call(&self, auth: &str, timeout: u64, proc: &str, args: &str, out: &Path) -> Answer {
        let args_file = self.scratch("args");
        let _ = fs::write(&args_file, args);
        let url = format!("{}/rpc/procedure.{proc}", self.base);
        let mut cmd = Cmd::new("curl")
            .args(["-sS", "--max-time", &timeout.to_string(), "-o"])
            .arg(out)
            .args(["-w", "%{http_code}", "-X", "POST"])
            .arg(url)
            .args([
                "-H",
                "content-type: application/json",
                "-H",
                "accept: application/json",
                "--data-binary",
            ])
            .arg(format!("@{}", args_file.display()));
        if !auth.is_empty() {
            cmd = cmd.args(["-H", auth]);
        }
        let (status, err) = status_of_curl(cmd.capture());
        let _ = fs::remove_file(&args_file);
        Answer { status, err }
    }

    /// `rpc PROC ARGS`: the body, and whether the status was 2xx.
    fn body(&self, proc: &str, args: &str) -> (bool, String, Answer) {
        let out = self.scratch("body");
        let a = self.call(&self.auth, 60, proc, args, &out);
        let body = fs::read_to_string(&out).unwrap_or_default();
        let _ = fs::remove_file(&out);
        (a.status.starts_with('2'), body, a)
    }

    /// `rpc_frames`: a stream procedure's frames into `out`. Fails (with the reason) when the
    /// status is not 200 or the array holds an item that is no frame (a refusal before the stream).
    pub fn frames(&self, timeout: u64, proc: &str, args: &str, out: &Path) -> (bool, Answer) {
        let a = self.call(&self.auth, timeout, proc, args, out);
        let ok = a.status == "200" && jq_true(FRAMES_OK, out);
        (ok, a)
    }

    /// `rpc_frames_code`: `200`, `refused` or the HTTP status.
    pub fn frames_code(&self, timeout: u64, proc: &str, args: &str, out: &Path) -> String {
        let (ok, a) = self.frames(timeout, proc, args, out);
        if ok {
            "200".into()
        } else if a.status == "200" || (a.status.starts_with('4') && a.status != "401") {
            "refused".into()
        } else {
            a.status
        }
    }

    /// `rpc_events_of`: the events of a file of frames, one JSON per line.
    pub fn events_of(file: &Path) -> Vec<String> {
        jq_run(
            &["-c"],
            &[],
            r#".[]? | select(type == "object" and .kind == "event") | .event"#,
            file,
        )
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default()
    }

    /// `rpc_run_to_end`: reopens `connectThread` from the last `id` the file holds, until the file
    /// holds a terminal event or `timeout` seconds pass (ADR 0082).
    fn run_to_end(&self, thread: &str, file: &Path, timeout: u64) {
        let deadline = Instant::now() + Duration::from_secs(timeout);
        let mut reopened = false;
        let mut quiet = 0;
        let reopen = PathBuf::from(format!("{}.reopen", file.display()));
        while !jq_true(TERMINAL, file) {
            if Instant::now() >= deadline {
                break;
            }
            let cursor = jq_text(LAST_ID, file).unwrap_or_default();
            // No resume point: the run wrote none (a refusal, or a stream cut before its first
            // frame). A cursor that is no number is no resume point either.
            if cursor.is_empty() || !cursor.bytes().all(|b| b.is_ascii_digit()) {
                break;
            }
            let args = format!(
                r#"{{"threadId":{},"mode":"run","lastEventId":{cursor}}}"#,
                json_str(thread)
            );
            let (ok, _) = self.frames(timeout, "connectThread", &args, &reopen);
            if !ok {
                let _ = fs::remove_file(&reopen);
                break;
            }
            reopened = true;
            let events: u32 = jq_text(r#"[.[] | select(.kind == "event")] | length"#, &reopen)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            // What the cut stream wrote after its last resume point is not one: the reopen says it again.
            jq_replace(TRUNCATE, file);
            if let Some(joined) = Cmd::new("jq")
                .args(["-c", "-s", ".[0] + .[1]"])
                .arg(file)
                .arg(&reopen)
                .capture()
                .ok()
                .filter(|(code, _, _)| *code == 0)
            {
                let _ = fs::write(file, joined.1);
            }
            let _ = fs::remove_file(&reopen);
            if events == 0 {
                // The stream ended at once: no run is open at the cursor. Three of those and the
                // log is not going to say a terminal event (a cancelled or dropped run).
                quiet += 1;
                if quiet >= 3 {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
            } else {
                quiet = 0;
            }
        }
        if reopened {
            jq_replace(COMPACT, file);
        }
    }

    /// `rpc_file`: a file procedure. The bytes go to `out`, the first item (without its data) to
    /// `head`; returns the status the old route would have answered: `200`, `302`, an HTTP or
    /// error status, or `broken`.
    pub fn file(
        &self,
        auth: &str,
        timeout: u64,
        proc: &str,
        args: &str,
        out: &Path,
        head: &Path,
    ) -> String {
        let _ = fs::write(out, b"");
        let raw = self.scratch("file");
        let a = self.call(auth, timeout, proc, args, &raw);
        let mut status = a.status;
        let first = jq_run(&["-c"], &[], FILE_FIRST, &raw)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "{}".into());
        let _ = fs::write(head, format!("{first}\n"));
        let first_file = self.scratch("first");
        let _ = fs::write(&first_file, &first);
        let kind = jq_text(r#".kind // "error""#, &first_file).unwrap_or_else(|| "error".into());
        if status.starts_with('2') {
            if first_item_kind_is_head(&kind) {
                status = match file_bytes(&raw) {
                    Some(bytes) => {
                        let size = jq_text(".size // empty", &first_file)
                            .and_then(|s| s.parse::<usize>().ok());
                        let got = bytes.len();
                        let _ = fs::write(out, &bytes);
                        if size.is_some_and(|s| s != got) {
                            eprintln!(
                                "rpc: {proc} gave {got} bytes, its head says {}",
                                size.unwrap_or(0)
                            );
                            "broken".into()
                        } else {
                            "200".into()
                        }
                    }
                    None => "broken".into(),
                };
            } else if kind == "redirect" {
                status = "302".into();
            } else {
                // a 2xx whose first item is no head: the refusal before the file opened
                status = jq_text(ERROR_STATUS, &first_file).unwrap_or_else(|| "500".into());
            }
        }
        let _ = fs::remove_file(&raw);
        let _ = fs::remove_file(&first_file);
        status
    }
}

/// `_rf_bytes`: the bytes of the `data` items of a file stream; `None` when an item is an error
/// or the head is not first.
fn file_bytes(raw: &Path) -> Option<Vec<u8>> {
    if !jq_true(FILE_IS_WHOLE, raw) {
        return None;
    }
    let numbers = jq_run(&[], &[], FILE_BYTES, raw)?;
    numbers
        .lines()
        .map(|l| l.trim().parse::<u8>().ok())
        .collect()
}

// ---- the job ----

struct E2e {
    failed: bool,
}

impl E2e {
    fn ok(&self, what: &str) {
        println!("ok   {what}");
    }

    fn bad(&mut self, what: &str) {
        println!("FAIL {what}");
        self.failed = true;
    }

    fn check(&mut self, passed: bool, ok: &str, bad: &str) {
        if passed {
            self.ok(ok);
        } else {
            self.bad(bad);
        }
    }

    fn finish(&self) -> Result<()> {
        if self.failed {
            println!("upload e2e FAILED");
            Err(Exit(1).into())
        } else {
            println!("upload e2e passed");
            Ok(())
        }
    }
}

/// A signed `HEAD` of RustFS (its dummy key, path style, as dev/compose.upload.yaml and
/// compose.yaml say): the status and the response headers.
fn s3_head(rustfs: &str, key: &str, head: &Path) -> String {
    let url = format!("{rustfs}/{BUCKET}/{key}");
    let _ = fs::remove_file(head);
    let out = Cmd::new("curl")
        .args(["-sS", "-o", "/dev/null", "-D"])
        .arg(head)
        .args(["-w", "%{http_code}", "--max-time", "30", "-I"])
        .args(["--user", "minioadmin:minioadmin"])
        .args(["--aws-sigv4", "aws:amz:us-east-1:s3"])
        .arg(url)
        .capture();
    status_of_curl(out).0
}

fn http_code(args: &[&str]) -> String {
    let out = Cmd::new("curl")
        .args(["-s", "-o", "/dev/null", "-w", "%{http_code}"])
        .args(args)
        .capture();
    match out {
        Ok((_, o, _)) => o.trim().to_string(),
        Err(_) => String::new(),
    }
}

pub fn auth_header(email: &str) -> Result<String> {
    let out = Cmd::new("sh")
        .arg("dev/auth-header.sh")
        .arg(email)
        .output()
        .with_context(|| format!("dev/auth-header.sh could not sign in {email}"))?;
    Ok(out.trim().to_string())
}

pub fn run() -> Result<()> {
    for tool in ["curl", "jq", "sh"] {
        if which(tool).is_none() {
            bail!("{tool} is needed and is not on PATH");
        }
    }
    let base = base_url(env_var("BASE_URL"), env_var("EDGE_PORT"), 8080);
    let rustfs = base_url(env_var("RUSTFS_URL"), env_var("RUSTFS_PORT"), 9000);
    let openai = base_url(
        env_var("MOCK_OPENAI_URL"),
        env_var("MOCK_OPENAI_PORT"),
        8091,
    );
    let email = env_var("AUTH_EMAIL").unwrap_or_else(|| "dev@example.com".into());
    let other_email = env_var("OTHER_EMAIL").unwrap_or_else(|| "someone-else@example.com".into());
    let timeout: u64 = env_var("TIMEOUT")
        .map_or(Ok(120), |t| t.parse())
        .context("TIMEOUT is no number of seconds")?;
    let id_header = auth_header(&email)?;
    let other_header = auth_header(&other_email)?;

    let tmp = TempDir::new("upload-e2e")?;
    let t = tmp.path();
    let rpc = Rpc {
        base: base.clone(),
        auth: id_header,
        tmp: t.to_path_buf(),
        n: std::cell::Cell::new(0),
    };
    let mut e = E2e { failed: false };

    // The file the coder makes: the same bytes, so the hash and the size are known here
    // without reading them back from the agent.
    let big = t.join("big.bin");
    fs::write(&big, vec![0xffu8; FILE_SIZE])?;
    let sha = sha256_of(&big)?;
    let size = size_of(&big);
    if size != FILE_SIZE as u64 {
        println!("FAIL the local copy of the file is {size} bytes, want {FILE_SIZE}");
        return Err(Exit(1).into());
    }
    println!("big.bin {sha} ({size} bytes)");
    let size_s = size.to_string();

    let s3head = t.join("s3head");
    let s3 = |key: &str| s3_head(&rustfs, key, &s3head);
    let s3_header =
        |name: &str| header_value(&fs::read_to_string(&s3head).unwrap_or_default(), name);

    if http_code(&["--max-time", "10", &format!("{rustfs}/health/ready")]) == "200" {
        e.ok(&format!("RustFS is ready ({rustfs})"));
    } else {
        e.bad(&format!("RustFS does not answer ready at {rustfs}: is this the stack of dev/compose.upload.yaml with COMPOSE_PROFILES=app,s3?"));
        return e.finish();
    }
    if s3("") == "200" {
        e.ok(&format!("the bucket {BUCKET} exists"));
    } else {
        e.bad(&format!("the bucket {BUCKET} is not there: run `docker compose -f compose.yaml -f dev/compose.upload.yaml run --rm rustfs-bucket` first"));
        return e.finish();
    }

    let (listed, agents, answer) = rpc.body("listAgents", "{}");
    if listed {
        let agents_file = t.join("agents.json");
        fs::write(&agents_file, &agents)?;
        if jq_true(&format!(r#"any(.[]; .id == "{AGENT}")"#), &agents_file) {
            e.ok(&format!("listAgents lists {AGENT}"));
        } else {
            let ids = jq_run(&["-c"], &[], "[.[].id]", &agents_file).unwrap_or_default();
            e.bad(&format!("listAgents does not list {AGENT} (agents: {}): is this the app profile of compose.yaml?", ids.trim()));
            return e.finish();
        }
    } else {
        e.bad(&format!(
            "listAgents: rpc: listAgents answered HTTP {} {} {agents}",
            answer.status,
            trimmed(&answer.err)
        ));
        return e.finish();
    }

    let code = Cmd::new("curl")
        .args([
            "-s",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            "--max-time",
            "30",
            "-X",
            "DELETE",
        ])
        .arg(format!("{openai}/__admin/requests"))
        .capture()
        .map(|(_, o, _)| o.trim().to_string())
        .unwrap_or_default();
    if code == "200" {
        e.ok(&format!("journal reset: {openai}"));
    } else {
        e.bad(&format!("journal reset: {openai} answered HTTP {code}"));
    }

    let thread = new_uuid()?;
    println!("thread {thread}");
    let run_frames = t.join("run.frames");
    let deadline = Instant::now() + Duration::from_secs(timeout);
    let input = run_input(&thread, &new_uuid()?, &new_uuid()?);
    let rc = rpc.frames_code(
        timeout,
        "runAgent",
        &text_args(&[("agentId", AGENT)]).replace('}', &format!(",\"body\":{input}}}")),
        &run_frames,
    );
    if rc != "200" {
        let frames = fs::read_to_string(&run_frames).unwrap_or_default();
        e.bad(&format!(
            "runAgent {AGENT} answered HTTP {rc}: {}",
            trimmed(&frames)
        ));
        return e.finish();
    }
    rpc.run_to_end(&thread, &run_frames, timeout);
    let events_of_run = t.join("run.events.json");
    let lines = Rpc::events_of(&run_frames);
    fs::write(&events_of_run, format!("[{}]", lines.join(",")))?;
    let outcome = jq_text(OUTCOME, &events_of_run).unwrap_or_default();
    let said = jq_text(SAID, &events_of_run).unwrap_or_default();

    let thread_args = text_args(&[("threadId", &thread)]);
    let state = loop {
        let (_, body, _) = rpc.body("getThread", &thread_args);
        let f = t.join("thread.json");
        fs::write(&f, body)?;
        let state = jq_text(".state // empty", &f).unwrap_or_default();
        if matches!(state.as_str(), "done" | "blocked" | "failed" | "cancelled")
            || Instant::now() >= deadline
        {
            break state;
        }
        std::thread::sleep(Duration::from_secs(2));
    };
    let events = t.join("events.json");
    let connect = rpc.scratch("connect");
    let connect_args = format!(r#"{{"threadId":{},"mode":"run"}}"#, json_str(&thread));
    let (ok, _) = rpc.frames(60, "connectThread", &connect_args, &connect);
    let lines = if ok {
        Rpc::events_of(&connect)
    } else {
        Vec::new()
    };
    fs::write(&events, format!("[{}]", lines.join(",")))?;
    println!(
        "the agent said: {}",
        if said.is_empty() { "<nothing>" } else { &said }
    );

    e.check(
        outcome == "success",
        "the run stream ended with RUN_FINISHED (success)",
        &format!(
            "the run stream ended with '{}', want RUN_FINISHED (success)",
            if outcome.is_empty() {
                "no terminal event"
            } else {
                &outcome
            }
        ),
    );
    if state == "done" {
        e.ok("the thread ended done (no gate, no pull request)");
    } else {
        e.bad(&format!(
            "the thread ended '{}' (after at most {timeout}s), want done",
            if state.is_empty() { "unknown" } else { &state }
        ));
        if let Some(out) = jq_run(&["-r"], &[], THREAD_PROBLEMS, &events) {
            for line in out.lines().take(20) {
                println!("{line}");
            }
        }
    }
    e.check(
        said.contains("big.bin"),
        "the answer names big.bin",
        &format!("the answer does not name big.bin: '{said}'"),
    );

    let export = t.join("export.json");
    let export_head = t.join("export.head");
    let status = rpc.file(
        &rpc.auth,
        60,
        "exportThread",
        &thread_args,
        &export,
        &export_head,
    );
    if status == "200" {
        e.ok("exportThread");
    } else {
        let head = fs::read_to_string(&export_head).unwrap_or_default();
        e.bad(&format!(
            "exportThread {thread}: rpc: exportThread gave no file: {status} {}",
            trimmed(&head)
        ));
        fs::write(&export, r#"{"events":[]}"#)?;
    }
    let errors =
        jq_run(&["-c"], &[], LOG_ERRORS, &export).map_or("?".into(), |s| s.trim().to_string());
    if errors == "[]" {
        e.ok("the log holds no error (an upload the bucket or the orchestrator refused would be one: \"the file could not be kept\")");
    } else {
        e.bad(&format!("the log holds errors: {errors}"));
    }

    // OFFERED: what the model was told. The journal is the coder's model mock's.
    let journal_raw = t.join("journal.raw");
    let _ = Cmd::new("curl")
        .args(["-s", "--max-time", "30", "-o"])
        .arg(&journal_raw)
        .arg(format!("{openai}/__admin/requests"))
        .capture();
    let journal = t.join("journal.json");
    let reqs = jq_run(&["-c"], &[], JOURNAL, &journal_raw).unwrap_or_else(|| "[]".into());
    fs::write(&journal, &reqs)?;
    let offered = jq_text(OFFERED, &journal).unwrap_or_default();
    e.check(
        format!(" {offered} ").contains(" share_file "),
        "the model was offered share_file",
        &format!(
            "the model was not offered share_file (tools: {})",
            if offered.is_empty() { "none" } else { &offered }
        ),
    );
    let result = jq_run(&["-r"], &[("id", "uc-call-3")], TOOL_RESULT, &journal)
        .map(|s| s.trim_end_matches('\n').to_string())
        .unwrap_or_default();
    e.check(
        result == SHARE_RESULT,
        &format!("share_file was answered \"{SHARE_RESULT}\": the coder held an upload id, not bytes"),
        &format!("the result of share_file (uc-call-3) is '{}', want '{SHARE_RESULT}' (is the card of the pinned adam image listing uploads/v1, and the orchestrator offering it? docs/api/uploads-v1/card-activation.md)", clip(&result, 300)),
    );

    // PUT: the bucket holds the object under the key the slot was signed for.
    let key = format!("threads/{thread}/{sha}");
    if s3(&key) == "200" {
        e.ok(&format!("RustFS holds {key}"));
        let len = s3_header("content-length");
        e.check(
            len == size_s,
            &format!("the object is {size} bytes"),
            &format!("the object's content-length is '{len}', want {size}"),
        );
        let ct = s3_header("content-type");
        e.check(
            ct == CONTENT_TYPE,
            "the object's content type is the declared application/octet-stream",
            &format!("the object's content type is '{ct}', want application/octet-stream"),
        );
    } else {
        let first = status_line(&fs::read_to_string(&s3head).unwrap_or_default());
        e.bad(&format!(
            "RustFS has no object {key} (HEAD {first}): the coder's PUT did not arrive"
        ));
    }

    // NAMED: the thread's one file, a reference.
    let frames_file = t.join("artifact.frames");
    let frames = jq_run(&["-c"], &[], ARTIFACT_FRAMES, &events).unwrap_or_else(|| "[]".into());
    fs::write(&frames_file, &frames)?;
    let count = jq_text("length", &frames_file).unwrap_or_default();
    if count == "1" {
        e.ok("the thread's frames hold exactly one file artifact (vymalo.artifact)");
    } else {
        let rows = jq_run(
            &["-c"],
            &[],
            r#"map([.name, .kind, .sha256 // .uri // "-"])"#,
            &frames_file,
        )
        .unwrap_or_default();
        e.bad(&format!(
            "the thread's frames hold {count} vymalo.artifact activities, want 1: {}",
            rows.trim()
        ));
    }
    let want = format!(
        "Big file|file|/api/threads/{thread}/artifacts/{sha}|{sha}|{size}|big.bin|{CONTENT_TYPE}"
    );
    let got = jq_text(FRAME_ROW, &frames_file).unwrap_or_default();
    e.check(
        got == want,
        &format!("the frame: name, kind file, href /api/threads/<thread>/artifacts/<sha256> with the same hash, {size} bytes, big.bin, application/octet-stream"),
        &format!("the frame's name|kind|href|sha256|size|filename|mimeType is '{got}', want '{want}'"),
    );
    let logged_file = t.join("logged.json");
    let logged = jq_run(&["-c"], &[], LOGGED, &export).unwrap_or_else(|| "[]".into());
    fs::write(&logged_file, &logged)?;
    let logged_row = jq_text(LOGGED_ROW, &logged_file).unwrap_or_default();
    let want_row = format!("Big file:{sha}:{size}:big.bin");
    if logged_row == want_row {
        e.ok("the log holds exactly one artifact event with a file: the same name, hash, size and file name");
    } else {
        let names = jq_run(
            &["-c"],
            &[],
            r#"map(.data.name + ":" + .data.file.sha256)"#,
            &logged_file,
        )
        .unwrap_or_default();
        e.bad(&format!(
            "the log's artifacts with a file: {}, want {want_row}",
            names.trim()
        ));
    }
    if jq_true(LOGGED_IS_REFERENCE, &logged_file) {
        e.ok("the artifact event of the log is a reference (name, type, sha256, size, file name), with no bytes, text or link");
    } else {
        let data = jq_run(&["-c"], &[], ".[0].data", &logged_file).unwrap_or_default();
        e.bad(&format!(
            "the artifact event of the log holds more than a reference: {}",
            clip(data.trim(), 400)
        ));
    }

    // SECRET: the URL of a slot is a secret for minutes (docs/api/uploads-v1/security.md);
    // nothing the thread keeps names it.
    for (label, path) in [("frames", &events), ("export", &export)] {
        let text = String::from_utf8_lossy(&fs::read(path).unwrap_or_default()).into_owned();
        match find_leak(&text) {
            Some(around) => e.bad(&format!(
                "the {label} hold a URL of the bucket, a signature or an uploadId: {around}"
            )),
            None => e.ok(&format!(
                "the {label} hold no URL of the bucket, no signature and no uploadId"
            )),
        }
    }

    // READ: the owner is served the bytes, anybody else gets a 404.
    let body = t.join("body");
    let head = t.join("head");
    let read_args = text_args(&[("threadId", &thread), ("sha256", &sha)]);
    let status = rpc.file(&rpc.auth, 60, "readArtifact", &read_args, &body, &head);
    if status == "200" {
        e.ok("readArtifact: 200");
        let (got_size, got_sha) = (size_of(&body), sha256_of(&body)?);
        if got_size == size && got_sha == sha {
            e.ok(&format!("readArtifact: the body is {size} bytes and its SHA-256 is the hash (the bytes went agent, bucket, orchestrator, person unchanged)"));
        } else {
            e.bad(&format!("readArtifact: the body is {got_size} bytes with SHA-256 {got_sha}, want {size} bytes and {sha}"));
        }
    } else {
        e.bad(&format!(
            "readArtifact: status {status}, want 200 ({})",
            trimmed(&fs::read_to_string(&head).unwrap_or_default())
        ));
    }
    let download_args = read_args.replace('}', ",\"download\":true}");
    let status = rpc.file(&rpc.auth, 60, "readArtifact", &download_args, &body, &head);
    let got_sha = sha256_of(&body)?;
    if status == "200" && got_sha == sha {
        let disposition = jq_text(".contentDisposition // empty", &head).unwrap_or_default();
        e.check(
            is_big_bin_attachment(&disposition),
            "readArtifact download: an attachment named big.bin, the same bytes",
            &format!("readArtifact download: the disposition is '{disposition}', want an attachment named big.bin"),
        );
    } else {
        e.bad(&format!(
            "readArtifact download: status {status} and body SHA-256 {got_sha}, want 200 and {sha}"
        ));
    }
    let status = rpc.file(
        &other_header,
        60,
        "readArtifact",
        &read_args,
        &t.join("other.body"),
        &head,
    );
    e.check(
        status == "404",
        &format!("another user ({other_email}) asking for the same file gets a not_found (404)"),
        &format!(
            "another user ({other_email}) asking for the same file got {status}, want 404 ({})",
            trimmed(&fs::read_to_string(&head).unwrap_or_default())
        ),
    );

    e.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_uuid_is_version_7_with_the_rfc_variant() {
        let id = uuid7(0x0123_4567_89ab, [0xff; 10]);
        assert_eq!(id, "01234567-89ab-7fff-bfff-ffffffffffff");
        let low = uuid7(0, [0; 10]);
        assert_eq!(low, "00000000-0000-7000-8000-000000000000");
    }

    #[test]
    fn a_fresh_uuid_has_the_shape_of_one() {
        let id = new_uuid().unwrap();
        let lens: Vec<usize> = id.split('-').map(str::len).collect();
        assert_eq!(lens, [8, 4, 4, 4, 12]);
        assert_eq!(id.as_bytes()[14], b'7');
        assert!(matches!(id.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
    }

    #[test]
    fn json_text_is_escaped() {
        assert_eq!(json_str(r#"a"b\c"#), r#""a\"b\\c""#);
        assert_eq!(json_str("l1\nl2\t\u{1}"), r#""l1\nl2\t\u0001""#);
        assert_eq!(text_args(&[("a", "x"), ("b", "y")]), r#"{"a":"x","b":"y"}"#);
    }

    #[test]
    fn the_run_input_is_one_user_message_that_jq_reads() {
        let tmp = TempDir::new("upload-e2e-test").unwrap();
        let f = tmp.path().join("run.json");
        fs::write(&f, run_input("t-1", "r-1", "m-1")).unwrap();
        let row = jq_text(
            r#"[.threadId, .runId, .messages[0].id, .messages[0].role, .messages[0].content] | join("|")"#,
            &f,
        )
        .unwrap();
        assert_eq!(row, format!("t-1|r-1|m-1|user|{PROMPT}"));
    }

    #[test]
    fn a_base_url_is_the_variable_then_the_port_then_the_default() {
        assert_eq!(
            base_url(Some("http://h:1/".into()), Some("9".into()), 8080),
            "http://h:1"
        );
        assert_eq!(base_url(None, Some("9".into()), 8080), "http://127.0.0.1:9");
        assert_eq!(
            base_url(Some(String::new()), None, 8080),
            "http://127.0.0.1:8080"
        );
    }

    #[test]
    fn headers_are_read_without_case_or_carriage_returns() {
        let head = "HTTP/1.1 200 OK\r\nContent-Length: 11534336\r\ncontent-type: application/octet-stream\r\n\r\n";
        assert_eq!(status_line(head), "HTTP/1.1 200 OK");
        assert_eq!(header_value(head, "content-length"), "11534336");
        assert_eq!(
            header_value(head, "Content-Type"),
            "application/octet-stream"
        );
        assert_eq!(header_value(head, "etag"), "");
    }

    #[test]
    fn a_sha_line_must_lead_with_64_hex_digits() {
        let digest = "a".repeat(64);
        assert_eq!(
            parse_sha_line(&format!("{digest}  big.bin\n")),
            Some(digest.clone())
        );
        assert_eq!(
            parse_sha_line(&format!("{}  x", digest.to_uppercase())),
            Some(digest)
        );
        assert_eq!(parse_sha_line("abc  x"), None);
        assert_eq!(parse_sha_line(""), None);
    }

    #[test]
    fn a_leak_is_a_signature_an_upload_id_or_the_bucket_address() {
        assert!(find_leak(r#"{"url":"http://x/?X-Amz-Signature=1"}"#).is_some());
        assert!(find_leak("the UploadId is 7").is_some());
        assert!(find_leak("PUT http://rustfs:9000/orch-test/k").is_some());
        assert!(find_leak("PUT http://10.0.0.7:9000/orch-test/k").is_some());
        assert!(find_leak("http://host.example:9000/").is_none());
        assert!(find_leak("version 1.2.3:9000").is_none());
        assert!(find_leak(r#"{"href":"/api/threads/t/artifacts/abc","size":11534336}"#).is_none());
    }

    #[test]
    fn a_leak_shows_what_is_around_it() {
        let text = format!("{}uploadId{}", "a".repeat(100), "b".repeat(100));
        let around = find_leak(&text).unwrap();
        assert_eq!(
            around,
            format!("{}uploadId{}", "a".repeat(40), "b".repeat(40))
        );
    }

    #[test]
    fn an_ipv4_must_have_four_numbers() {
        assert!(ends_with_ipv4("at 127.0.0.1"));
        assert!(ends_with_ipv4("x.1.2.3.4"));
        assert!(!ends_with_ipv4("1.2.3"));
        assert!(!ends_with_ipv4("1.2..4"));
        assert!(!ends_with_ipv4("host"));
    }

    #[test]
    fn a_download_is_an_attachment_named_big_bin() {
        assert!(is_big_bin_attachment(r#"attachment; filename="big.bin""#));
        assert!(!is_big_bin_attachment(r#"inline; filename="big.bin""#));
        assert!(!is_big_bin_attachment(
            r#"attachment; filename="other.bin""#
        ));
        assert!(!is_big_bin_attachment(""));
    }

    #[test]
    fn text_is_clipped_on_a_character_boundary() {
        assert_eq!(clip("héllo", 2), "h");
        assert_eq!(clip("abc", 10), "abc");
    }

    fn jq_on(json: &str, filter: &str) -> String {
        let tmp = TempDir::new("upload-e2e-test").unwrap();
        let f = tmp.path().join("in.json");
        fs::write(&f, json).unwrap();
        jq_text(filter, &f).unwrap()
    }

    #[test]
    fn the_outcome_is_the_last_terminal_event() {
        let ok = r#"[{"type":"RUN_STARTED"},{"type":"RUN_FINISHED"}]"#;
        assert_eq!(jq_on(ok, OUTCOME), "success");
        let err = r#"[{"type":"RUN_ERROR","code":"boom"}]"#;
        assert_eq!(jq_on(err, OUTCOME), "error: boom");
        assert_eq!(jq_on(r#"[{"type":"RUN_STARTED"}]"#, OUTCOME), "");
        let paused = r#"[{"type":"RUN_FINISHED","outcome":{"type":"interrupt"}}]"#;
        assert_eq!(jq_on(paused, OUTCOME), "interrupt");
    }

    #[test]
    fn the_answer_is_the_assistant_text_once_per_message() {
        let events = r#"[
          {"type":"TEXT_MESSAGE_START","role":"assistant","messageId":"a"},
          {"type":"TEXT_MESSAGE_CONTENT","messageId":"a","delta":"Shared "},
          {"type":"TEXT_MESSAGE_CONTENT","messageId":"a","delta":"big.bin"},
          {"type":"TEXT_MESSAGE_START","role":"user","messageId":"u"},
          {"type":"TEXT_MESSAGE_CONTENT","messageId":"u","delta":"ignored"}]"#;
        assert_eq!(jq_on(events, SAID), "Shared big.bin");
    }

    #[test]
    fn a_live_message_is_cut_at_its_offset() {
        let events = r#"[
          {"type":"TEXT_MESSAGE_START","role":"assistant","messageId":"a"},
          {"type":"TEXT_MESSAGE_CONTENT","messageId":"a","delta":"abcd"},
          {"type":"TEXT_MESSAGE_CONTENT","messageId":"a","delta":"CD","metadata":{"vymalo.live":{"offset":2}}}]"#;
        assert_eq!(jq_on(events, SAID), "abCD");
    }

    #[test]
    fn the_file_artifact_is_one_row_with_its_reference() {
        let events = r#"[
          {"type":"ACTIVITY_SNAPSHOT","activityType":"vymalo.artifact","messageId":"m","content":
            {"name":"Big file","kind":"file","href":"/h","sha256":"s","size":3,"filename":"big.bin","mimeType":"application/octet-stream"}},
          {"type":"ACTIVITY_SNAPSHOT","activityType":"vymalo.artifact","messageId":"m","content":{"name":"again"}},
          {"type":"ACTIVITY_SNAPSHOT","activityType":"vymalo.status","messageId":"x","content":{}}]"#;
        let frames = jq_on(events, &format!("[{ARTIFACT_FRAMES}] | .[0]"));
        assert_eq!(jq_on(&frames, "length"), "1");
        assert_eq!(
            jq_on(&frames, FRAME_ROW),
            "Big file|file|/h|s|3|big.bin|application/octet-stream"
        );
        assert_eq!(jq_on("[]", FRAME_ROW), "-|-|-|-|null|-|-");
    }

    #[test]
    fn the_log_artifact_must_be_a_reference() {
        let export = r#"{"events":[
          {"kind":"artifact","data":{"name":"Big file","file":{"sha256":"s","size":3,"filename":"big.bin"}}},
          {"kind":"artifact","data":{"name":"note"}},
          {"kind":"error","data":{"message":"x"}}]}"#;
        let logged = jq_on(export, LOGGED);
        let tmp = TempDir::new("upload-e2e-test").unwrap();
        let f = tmp.path().join("logged.json");
        fs::write(&f, &logged).unwrap();
        assert_eq!(jq_text(LOGGED_ROW, &f).unwrap(), "Big file:s:3:big.bin");
        assert!(jq_true(LOGGED_IS_REFERENCE, &f));
        fs::write(&f, r#"[{"data":{"text":"bytes","file":{}}}]"#).unwrap();
        assert!(!jq_true(LOGGED_IS_REFERENCE, &f));
        fs::write(
            &f,
            format!(r#"[{{"data":{{"pad":"{}"}}}}]"#, "x".repeat(700)),
        )
        .unwrap();
        assert!(!jq_true(LOGGED_IS_REFERENCE, &f));
        assert!(jq_on(export, LOG_ERRORS).contains("\"x\""));
    }

    #[test]
    fn the_result_of_a_tool_call_is_found_in_both_shapes() {
        let journal = r#"[
          {"body":{"messages":[{"role":"tool","tool_call_id":"uc-call-3","content":"chat shape"}]}},
          {"body":{"input":[{"type":"function_call_output","call_id":"uc-call-3","output":"responses shape"}]}}]"#;
        let tmp = TempDir::new("upload-e2e-test").unwrap();
        let f = tmp.path().join("j.json");
        fs::write(&f, journal).unwrap();
        let out = jq_run(&["-r"], &[("id", "uc-call-3")], TOOL_RESULT, &f).unwrap();
        assert_eq!(out.trim(), "responses shape");
        let none = jq_run(&["-r"], &[("id", "other")], TOOL_RESULT, &f).unwrap();
        assert_eq!(none.trim(), "");
    }

    #[test]
    fn the_model_is_offered_what_the_request_allows() {
        let plain = r#"[{"body":{"tools":[{"name":"run"},{"function":{"name":"share_file"}}]}}]"#;
        assert_eq!(jq_on(plain, OFFERED), "run share_file");
        let allowed = r#"[{"body":{"tool_choice":{"type":"allowed_tools","tools":[{"name":"share_file"}]},"tools":[{"name":"run"}]}}]"#;
        assert_eq!(jq_on(allowed, OFFERED), "share_file");
    }

    #[test]
    fn a_run_is_cut_at_its_last_resume_point_and_each_frame_is_kept_once() {
        let cut = r#"[{"kind":"event","id":1,"event":{"type":"RUN_STARTED","runId":"r"}},{"kind":"event","event":{"type":"X"}},{"kind":"event","id":2,"event":{"type":"Y"}},{"kind":"event","event":{"type":"Z"}}]"#;
        let tmp = TempDir::new("upload-e2e-test").unwrap();
        let f = tmp.path().join("run.json");
        fs::write(&f, cut).unwrap();
        jq_replace(TRUNCATE, &f);
        assert_eq!(jq_text("length", &f).unwrap(), "3");
        let joined = r#"[{"kind":"event","id":1,"event":{"type":"RUN_STARTED","runId":"r"}},{"kind":"event","id":2,"event":{"type":"Y"}},{"kind":"event","event":{"type":"RUN_STARTED","runId":"r"}},{"kind":"event","id":2,"event":{"type":"Y"}},{"kind":"event","id":3,"event":{"type":"RUN_FINISHED"}}]"#;
        fs::write(&f, joined).unwrap();
        jq_replace(COMPACT, &f);
        assert_eq!(
            jq_text("[.[].id // 0] | map(tostring) | join(\",\")", &f).unwrap(),
            "1,2,3"
        );
        assert!(jq_true(TERMINAL, &f));
        assert_eq!(jq_text(LAST_ID, &f).unwrap(), "3");
    }

    #[test]
    fn a_frame_array_holds_only_frames() {
        let tmp = TempDir::new("upload-e2e-test").unwrap();
        let f = tmp.path().join("f.json");
        fs::write(
            &f,
            r#"[{"kind":"event"},{"kind":"cursor"},{"kind":"keepalive"}]"#,
        )
        .unwrap();
        assert!(jq_true(FRAMES_OK, &f));
        fs::write(&f, r#"[{"code":"unauthenticated","message":"no"}]"#).unwrap();
        assert!(!jq_true(FRAMES_OK, &f));
    }

    #[test]
    fn a_file_stream_is_a_head_then_bytes() {
        let tmp = TempDir::new("upload-e2e-test").unwrap();
        let f = tmp.path().join("file.json");
        fs::write(&f, r#"[{"kind":"head","size":3},{"kind":"data","data":[255,0]},{"kind":"data","data":[7]}]"#).unwrap();
        assert_eq!(file_bytes(&f), Some(vec![255, 0, 7]));
        fs::write(
            &f,
            r#"[{"kind":"head","size":3},{"code":"internal","message":"cut"}]"#,
        )
        .unwrap();
        assert_eq!(file_bytes(&f), None);
        fs::write(&f, r#"[{"kind":"data","data":[1]}]"#).unwrap();
        assert_eq!(file_bytes(&f), None);
        fs::write(&f, r#"[{"code":"not_found","message":"no"}]"#).unwrap();
        let first = jq_run(&["-c"], &[], FILE_FIRST, &f).unwrap();
        assert!(first.contains("not_found"));
    }

    #[test]
    fn a_refusal_maps_to_the_status_of_its_code() {
        let tmp = TempDir::new("upload-e2e-test").unwrap();
        let f = tmp.path().join("e.json");
        for (code, want) in [
            ("not_found", "404"),
            ("permission_denied", "403"),
            ("unavailable", "503"),
            ("odd", "500"),
        ] {
            fs::write(&f, format!(r#"{{"code":"{code}"}}"#)).unwrap();
            assert_eq!(jq_text(ERROR_STATUS, &f).unwrap(), want);
        }
    }
}
