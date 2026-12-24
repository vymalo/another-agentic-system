//! The chat API as a scenario speaks it: CrateStack RPC (ADR 0125), and the token
//! that signs it in. The names in backticks (`rpc_file`, `rpc_events`, ...) are those of the shell
//! helper this module replaced (issue #1120).

use std::process::{Child, Command, Stdio};

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use super::{Env, head, jq, jqr};
use crate::util::TempDir;

/// The header line a scenario sends, to be `email`: a token of the mock issuer (`mock-oidc`), or
/// what `AUTH_MODE` or `AUTH_BEARER` say.
///
/// The edge has oauth2-proxy in front of the API (ADR 0033), and the orchestrator is an OAuth2
/// resource server (`auth.mode: jwt`): a request is somebody only with a bearer token. The mock
/// gives one for a client_credentials request that names the user, an extension of that mock for
/// scripts. oauth2-proxy lets a token it can verify through, and the orchestrator validates it
/// again. A token lasts an hour.
///
/// The variables, all optional; the defaults match compose.yaml on one machine:
///
/// - `OIDC_URL` (`http://127.0.0.1:${MOCK_OIDC_PORT:-8099}`): the mock issuer.
/// - `OIDC_CLIENT_ID` (`dev-chat`), `OIDC_CLIENT_SECRET` (`dev-client-secret`, a dummy).
/// - `OIDC_AUDIENCE` (the client id): the `aud`; another one is refused by both.
/// - `OIDC_ROLES` (the user's own, of dev/mock-oidc/users.json): a comma list that replaces them in
///   this token. Set and empty is no role: the same person with a role taken away.
/// - `OIDC_AZP` (the client id): the client the token says it was issued to. `dev-signing` is the
///   signing client of `auth.signingClients`: its prompts must carry their envelope (ADR 0087).
/// - `AUTH_BEARER`: a token you already have; nothing is asked of the issuer.
/// - `AUTH_MODE` (`bearer`): `proxy-header` sends `X-Auth-Request-Email`, for an orchestrator
///   started by hand with `auth.mode: proxy_header`.
pub fn auth_header(env: &Env, email: &str) -> Result<String> {
    if env.or("AUTH_MODE", "bearer") == "proxy-header" {
        return Ok(format!("X-Auth-Request-Email: {email}"));
    }
    if let Some(token) = env.get("AUTH_BEARER") {
        return Ok(format!("Authorization: Bearer {token}"));
    }
    let default = format!("http://127.0.0.1:{}", env.or("MOCK_OIDC_PORT", "8099"));
    let oidc = env.url("OIDC_URL", &default);
    let mut curl = Command::new("curl");
    curl.args(["-fsS", "--max-time", "20", "-u"]).arg(format!(
        "{}:{}",
        env.or("OIDC_CLIENT_ID", "dev-chat"),
        env.or("OIDC_CLIENT_SECRET", "dev-client-secret")
    ));
    curl.args(["--data-urlencode", "grant_type=client_credentials"]);
    curl.args(["--data-urlencode", &format!("user={email}")]);
    if let Some(audience) = env.get("OIDC_AUDIENCE") {
        curl.args(["--data-urlencode", &format!("audience={audience}")]);
    }
    // Set and empty is "no role"; unset is the user's own roles.
    if let Some(roles) = env.set("OIDC_ROLES") {
        curl.args(["--data-urlencode", &format!("roles={roles}")]);
    }
    if let Some(azp) = env.get("OIDC_AZP") {
        curl.args(["--data-urlencode", &format!("azp={azp}")]);
    }
    let out = curl
        .arg(format!("{oidc}/token"))
        .output()
        .context("run curl")?;
    if !out.status.success() {
        bail!(
            "no token for {email} from {oidc}/token: {} (is the stack up: docker compose --profile app up -d --wait mock-oidc?)",
            String::from_utf8_lossy(&out.stderr).trim_end()
        );
    }
    let answer = String::from_utf8_lossy(&out.stdout);
    let token = jq(&["-r", ".access_token // empty"], &answer)?.1;
    if token.is_empty() {
        bail!(
            "{oidc}/token answered no access_token for {email}: {}",
            head(&answer, 200)
        );
    }
    Ok(format!("Authorization: Bearer {token}"))
}

/// One member of the arguments of a procedure.
#[derive(Clone, Copy)]
pub enum Arg<'a> {
    /// `name=text`
    Text(&'a str, &'a str),
    /// `name:=JSON`
    Json(&'a str, &'a str),
}

/// The JSON object of the arguments.
fn args_of(args: &[Arg]) -> Result<String> {
    let mut jq_args: Vec<String> = vec!["-cn".into()];
    let mut program = String::from("{}");
    for (i, arg) in args.iter().enumerate() {
        let (flag, name, value) = match arg {
            Arg::Text(name, value) => ("--arg", name, value),
            Arg::Json(name, value) => ("--argjson", name, value),
        };
        jq_args.extend([flag.to_string(), format!("v{i}"), (*value).to_string()]);
        program.push_str(&format!(" + {{{name}: $v{i}}}"));
    }
    jq_args.push(program);
    let jq_args: Vec<&str> = jq_args.iter().map(String::as_str).collect();
    let (ok, out) = jq(&jq_args, "")?;
    if !ok {
        bail!("jq could not write the arguments of a procedure");
    }
    Ok(out)
}

/// What a call answered.
pub struct Reply {
    /// The HTTP status; `000` when nothing answered.
    pub status: String,
    /// The body, an error one too.
    pub body: String,
    /// What `rpc` wrote on stderr: empty for a success.
    pub error: String,
}

impl Reply {
    pub fn ok(&self) -> bool {
        self.error.is_empty()
    }
}

#[derive(Clone)]
pub struct Rpc {
    base: String,
    /// `/rpc`, or `/public/rpc` for the procedures of public.cstack.
    prefix: &'static str,
    auth: String,
    /// More header lines (`-a LINE`).
    extra: Vec<String>,
    /// `--max-time` of a call that does not say its own (`RPC_TIMEOUT`).
    timeout: u64,
}

impl Rpc {
    pub fn new(env: &Env, base: &str, auth: String) -> Result<Self> {
        Ok(Self {
            base: base.strip_suffix('/').unwrap_or(base).to_string(),
            prefix: "/rpc",
            auth,
            extra: Vec::new(),
            timeout: env.seconds("RPC_TIMEOUT", 60)?,
        })
    }

    /// The same stack, asked as the person of `auth` (`-H LINE`); empty is nobody.
    pub fn sending(&self, auth: &str) -> Self {
        Self {
            auth: auth.to_string(),
            ..self.clone()
        }
    }

    /// The public schema of the same stack, asked by nobody (`-p`).
    pub fn public(&self) -> Self {
        Self {
            prefix: "/public/rpc",
            ..self.sending("")
        }
    }

    /// Whether it asks the public schema.
    pub fn is_public(&self) -> bool {
        self.prefix == "/public/rpc"
    }

    /// The header line it sends.
    pub fn auth(&self) -> &str {
        &self.auth
    }

    /// The same, with one more header line (`-a LINE`).
    pub fn also(&self, line: &str) -> Self {
        let mut more = self.clone();
        more.extra.push(line.to_string());
        more
    }

    /// The same, with `seconds` for a call that does not say its own (`-t SECONDS`).
    pub fn within(&self, seconds: u64) -> Self {
        Self {
            timeout: seconds,
            ..self.clone()
        }
    }

    /// The POST of one procedure, under way.
    fn start(&self, procedure: &str, args: &[Arg], seconds: u64) -> Result<Pending> {
        let args = args_of(args)?;
        let dir = TempDir::new("rpc")?;
        let request = dir.path().join("request");
        std::fs::write(&request, args)?;
        let child = Command::new("curl")
            .args(["-sS", "--max-time", &seconds.to_string(), "-o"])
            .arg(dir.path().join("answer"))
            .arg("-D")
            .arg(dir.path().join("headers"))
            .args(["-w", "%{http_code}", "-X", "POST"])
            .arg(format!(
                "{}{}/procedure.{procedure}",
                self.base, self.prefix
            ))
            .args(["-H", "content-type: application/json"])
            .args(["-H", "accept: application/json"])
            .args(["--data-binary", "@-"])
            // An empty line is a call with no sign-in.
            .args((!self.auth.is_empty()).then_some("-H"))
            .args((!self.auth.is_empty()).then_some(&self.auth))
            .args(self.extra.iter().flat_map(|line| ["-H", line]))
            .stdin(Stdio::from(std::fs::File::open(&request)?))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("run curl")?;
        Ok(Pending {
            child: Some(child),
            dir,
            procedure: procedure.to_string(),
        })
    }

    /// The POST of one procedure: the status, the body as it came, and what curl said.
    fn post(
        &self,
        procedure: &str,
        args: &[Arg],
        seconds: u64,
    ) -> Result<(String, String, String)> {
        self.start(procedure, args, seconds)?.wait()
    }

    /// `rpc_frames ... &`: a stream left running. Dropping it stops the call.
    pub fn start_frames(&self, procedure: &str, args: &[Arg], seconds: u64) -> Result<Pending> {
        self.start(procedure, args, seconds)
    }

    /// The export of a thread, or `otherwise` when there is none (`export_json ... || echo`).
    pub fn export_or(&self, thread: &str, otherwise: &str) -> Result<String> {
        let reply = self.export(thread)?;
        Ok(if reply.ok() {
            reply.body
        } else {
            otherwise.to_string()
        })
    }

    /// The events of a thread's log, as an array: `rpc_events connectThread mode=run | jq -s`,
    /// empty when the call failed.
    pub fn log_of(&self, thread: &str) -> Result<String> {
        let frames = self.frames(
            "connectThread",
            &[Arg::Text("threadId", thread), Arg::Text("mode", "run")],
            None,
        )?;
        let lines = if frames.ok() {
            events_of(&frames.body)?
        } else {
            String::new()
        };
        let (ok, events) = jq(&["-s", "."], &lines)?;
        Ok(if ok { events } else { "[]".into() })
    }

    fn failed(procedure: &str, status: &str, said: &str) -> String {
        format!(
            "rpc: {procedure} answered HTTP {status} {}",
            head(said, 300).trim_end()
        )
    }

    /// `rpc PROC ARGS`: a success is any 2xx, and its body has no `null` member.
    pub fn call(&self, procedure: &str, args: &[Arg]) -> Result<Reply> {
        Ok(self.call_with_headers(procedure, args, false)?.0)
    }

    /// [`Rpc::call`] and the response headers; `nulls` keeps the `null` members (`RPC_KEEP_NULLS`).
    pub fn call_with_headers(
        &self,
        procedure: &str,
        args: &[Arg],
        nulls: bool,
    ) -> Result<(Reply, String)> {
        let answer = self.start(procedure, args, self.timeout)?.answer()?;
        let (status, mut body, said) = (answer.status, answer.body, answer.said);
        let mut error = String::new();
        let success = status.len() == 3 && status.starts_with('2');
        if success && !nulls {
            let (ok, sparse) = jq(
                &[
                    "-c",
                    r#"walk(if type == "object" then with_entries(select(.value != null)) else . end)"#,
                ],
                &body,
            )?;
            if ok {
                body = sparse;
            }
        } else if !success {
            error = Self::failed(procedure, &status, &said);
        }
        let reply = Reply {
            status,
            body: body.trim_end_matches('\n').to_string(),
            error,
        };
        Ok((reply, answer.headers))
    }

    /// `rpc_frames -t SECONDS PROC ARGS`: the frames of a stream, a success when the status is 200
    /// and every item is a frame.
    pub fn frames(&self, procedure: &str, args: &[Arg], seconds: Option<u64>) -> Result<Reply> {
        Ok(self.frames_with_headers(procedure, args, seconds)?.0)
    }

    /// [`Rpc::frames`] and the response headers.
    pub fn frames_with_headers(
        &self,
        procedure: &str,
        args: &[Arg],
        seconds: Option<u64>,
    ) -> Result<(Reply, String)> {
        let answer = self
            .start(procedure, args, seconds.unwrap_or(self.timeout))?
            .answer()?;
        let reply = frames_reply(procedure, (answer.status, answer.body, answer.said))?;
        Ok((reply, answer.headers))
    }

    /// `rpc_run_to_end`: read the run of `thread` that `frames` (what the runAgent answered) began
    /// to its end, reopening it as a stream that ends must be, for at most `seconds`. Stops when
    /// the run said RUN_FINISHED or RUN_ERROR, when there is no resume point, when a reopen is
    /// refused, or after three reopens that brought no event. Gives the run's frames, each once
    /// after a reopen.
    pub fn run_to_end(&self, thread: &str, frames: &str, seconds: u64) -> Result<String> {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        let mut frames = frames.to_string();
        let mut quiet = 0;
        let mut again = false;
        while !jq(
            &[
                "-e",
                r#"type == "array" and any(.[]; type == "object" and .kind == "event" and (.event.type | IN("RUN_FINISHED", "RUN_ERROR")))"#,
            ],
            &frames,
        )?
        .0
        {
            if Instant::now() >= deadline {
                break;
            }
            let cursor = jqr(
                r#"[.[]? | select(type == "object" and .id != null) | .id] | last // empty"#,
                &frames,
            )?;
            if cursor.is_empty() {
                break;
            }
            let reopened = self.frames(
                "connectThread",
                &[
                    Arg::Text("threadId", thread),
                    Arg::Text("mode", "run"),
                    Arg::Json("lastEventId", &cursor),
                ],
                Some(seconds),
            )?;
            if !reopened.ok() {
                break;
            }
            again = true;
            let events = event_count(&reopened.body)?;
            // What the cut stream wrote after its last resume point is said again by the reopen.
            let (ok, joined) = jq(
                &[
                    "-c",
                    "-s",
                    r#"(.[0] | . as $f | ([range(0; length) | select($f[.].id != null)] | last) as $k
                        | if $k == null then [] else $f[0:($k + 1)] end) + .[1]"#,
                ],
                &format!("{frames}\n{}", reopened.body),
            )?;
            if ok {
                frames = joined;
            }
            if events == 0 {
                quiet += 1;
                if quiet >= 3 {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
            } else {
                quiet = 0;
            }
        }
        if again {
            let (ok, compacted) = jq(&["-c", COMPACT], &frames)?;
            if ok {
                frames = compacted;
            }
        }
        Ok(frames)
    }

    /// `rpc_http PROC ARGS`: the status alone.
    pub fn status(&self, procedure: &str, args: &[Arg]) -> Result<String> {
        Ok(self.post(procedure, args, self.timeout)?.0)
    }

    /// `export_json THREAD`: the export of a thread. A success is the document; a failure is what
    /// the script would have read on stdout (the first item of the answer) with `error` saying why.
    pub fn export(&self, thread: &str) -> Result<Reply> {
        Ok(self.export_coded(thread)?.1)
    }

    /// [`Rpc::export`], with the status `rpc_file` printed: 200, or the one the old route would
    /// have answered for the refusal (`broken` for a file that is not whole).
    pub fn export_coded(&self, thread: &str) -> Result<(String, Reply)> {
        let file = self.file("exportThread", &[Arg::Text("threadId", thread)])?;
        let reply = if file.code == "200" {
            Reply {
                status: "200".into(),
                body: String::from_utf8_lossy(&file.bytes).into_owned(),
                error: String::new(),
            }
        } else {
            Reply {
                status: file.status,
                error: format!(
                    "rpc: exportThread threadId={thread} gave no file: {} {}",
                    file.code,
                    head(&file.head, 300)
                ),
                body: file.head,
            }
        };
        Ok((file.code, reply))
    }

    /// `rpc_file`: a file procedure, a stream of `FileFrame` items.
    pub fn file(&self, procedure: &str, args: &[Arg]) -> Result<File> {
        let (status, body, _) = self.post(procedure, args, self.timeout)?;
        let (ok, first) = jq(
            &[
                "-c",
                r#"if type == "array" then (.[0] // {}) else . end | del(.data)"#,
            ],
            &body,
        )?;
        let first = if ok && !first.is_empty() {
            first
        } else {
            "{}".into()
        };
        let kind = jq(&["-r", r#".kind // "error""#], &first)?.1;
        let mut code = status.clone();
        let mut bytes = Vec::new();
        if status.starts_with('2') && kind == "head" {
            code = "broken".into();
            if let Some(whole) = bytes_of(&body)? {
                let size = jq(&["-r", ".size // empty"], &first)?.1;
                if size.is_empty() || size == whole.len().to_string() {
                    code = "200".into();
                }
                bytes = whole;
            }
        } else if status.starts_with('2') && kind == "redirect" {
            code = "302".into();
        } else if status.starts_with('2') {
            // A 200 whose first item is no head: the refusal before the file opened.
            code = jq(
                &[
                    "-r",
                    r#"{unauthenticated: 401, permission_denied: 403, forbidden: 403, not_found: 404, conflict: 409, aborted: 409,
         failed_precondition: 412, resource_exhausted: 429, too_many_requests: 429, unavailable: 503, invalid_argument: 400,
         bad_request: 400}[.code // ""] // 500"#,
                ],
                &first,
            )?
            .1;
        }
        Ok(File {
            status,
            code,
            bytes,
            head: first,
        })
    }
}

/// What a file procedure answered.
pub struct File {
    /// The HTTP status; `000` when nothing answered.
    status: String,
    /// The status the old route would have answered: `200` for a whole file, `302` for a redirect,
    /// that of the refusal, or `broken`.
    pub code: String,
    /// The bytes that came; empty when no file did.
    pub bytes: Vec<u8>,
    /// The first item, without its `data`: the `head`, the `redirect` or the error.
    pub head: String,
}

/// Each frame once: one whose `id` is already there is dropped, and so is the preamble of a reopen
/// (`RUN_STARTED` or `SUBAGENT_STARTED` of a run that is open).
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

/// What a `@stream` procedure answered, judged as `rpc_frames` does.
fn frames_reply(procedure: &str, answer: (String, String, String)) -> Result<Reply> {
    let (status, body, said) = answer;
    let mut error = String::new();
    if status != "200" {
        error = Rpc::failed(procedure, &status, &said);
    } else {
        let frames = jq(
            &[
                "-e",
                r#"type == "array" and all(.[]; type == "object" and (.kind | IN("event", "cursor", "keepalive")))"#,
            ],
            &body,
        )?;
        if !frames.0 {
            error = format!(
                "rpc: {procedure} was refused before its stream opened: {}",
                head(&body, 300)
            );
        }
    }
    Ok(Reply {
        status,
        body,
        error,
    })
}

/// How many events a reopened stream brought. A count that cannot be read is 0, as the script's
/// `|| echo 0` had it: it counts towards the reopens that brought nothing.
fn event_count(frames: &str) -> Result<u64> {
    let (ok, count) = jq(
        &["-r", r#"[.[] | select(.kind == "event")] | length"#],
        frames,
    )?;
    Ok(if ok { count.parse().unwrap_or(0) } else { 0 })
}

/// The bytes of the `data` items of an answer that is a head and data only.
fn bytes_of(body: &str) -> Result<Option<Vec<u8>>> {
    let whole = jq(
        &[
            "-e",
            r#"type == "array" and .[0].kind == "head" and all(.[]; type == "object" and (.kind | IN("head", "data")))"#,
        ],
        body,
    )?;
    if !whole.0 {
        return Ok(None);
    }
    let (_, numbers) = jq(
        &["-r", r#".[] | select(.kind == "data") | (.data // [])[]"#],
        body,
    )?;
    let bytes: std::result::Result<Vec<u8>, _> = numbers.lines().map(str::parse).collect();
    Ok(bytes.ok())
}

/// A call under way. Dropping it stops the curl it started.
pub struct Pending {
    child: Option<Child>,
    dir: TempDir,
    procedure: String,
}

impl Pending {
    pub fn running(&mut self) -> Result<bool> {
        match &mut self.child {
            Some(child) => Ok(child.try_wait().context("wait for curl")?.is_none()),
            None => Ok(false),
        }
    }

    /// The end of a stream left running by [`Rpc::start_frames`], judged as [`Rpc::frames`] does.
    pub fn frames(self) -> Result<Reply> {
        let procedure = self.procedure.clone();
        frames_reply(&procedure, self.wait()?)
    }

    /// The status (`000` when nothing answered), the body as it came, and what curl said.
    pub fn wait(self) -> Result<(String, String, String)> {
        let answer = self.answer()?;
        Ok((answer.status, answer.body, answer.said))
    }

    fn answer(mut self) -> Result<Answer> {
        let child = self.child.take().context("the call was waited for")?;
        let out = child
            .wait_with_output()
            .with_context(|| format!("wait for the curl of {}", self.procedure))?;
        let mut status = String::from_utf8_lossy(&out.stdout).into_owned();
        if status.is_empty() {
            status = "000".into();
        }
        let kept = |name: &str| {
            let bytes = std::fs::read(self.dir.path().join(name)).unwrap_or_default();
            String::from_utf8_lossy(&bytes).into_owned()
        };
        Ok(Answer {
            status,
            body: kept("answer"),
            headers: kept("headers"),
            said: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

/// What came back for one POST.
struct Answer {
    status: String,
    body: String,
    headers: String,
    /// What curl said on stderr.
    said: String,
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            // Already gone is fine.
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The events of an array of frames, one JSON per line (`rpc_events_of`).
pub fn events_of(frames: &str) -> Result<String> {
    Ok(jq(
        &[
            "-c",
            r#".[]? | select(type == "object" and .kind == "event") | .event"#,
        ],
        frames,
    )?
    .1)
}

/// The message of the error in a body, empty when it has none (`rpc_error_message`).
pub fn error_message(body: &str) -> Result<String> {
    Ok(jq(
        &[
            "-r",
            r#"(if type == "array" then (map(select(type == "object" and (has("kind") | not))) | first // {}) else . end)
    | (.error // .) | .message // empty"#,
        ],
        body,
    )?
    .1)
}

/// The old Problem's `code` of an error body, empty when it has none (`rpc_error_code`):
/// `details.code` of a 401 or a 403, the word that leads the message of any other.
pub fn error_code(body: &str) -> Result<String> {
    Ok(jq(
        &[
            "-r",
            r#"(if type == "array" then (map(select(type == "object" and (has("kind") | not))) | first // {}) else . end)
    | (.error // .) | (.details.code // ((.message // "") | capture("^(?<c>[a-z0-9_]+): ").c)) // empty"#,
        ],
        body,
    )?
    .1)
}

/// The detail of an error body: its message without the `<code>: ` that leads it
/// (`rpc_error_detail`).
pub fn error_detail(body: &str) -> Result<String> {
    let strip = |line: &str| match line.split_once(": ") {
        Some((code, rest))
            if code
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') =>
        {
            rest.to_string()
        }
        _ => line.to_string(),
    };
    let message = error_message(body)?;
    Ok(message.lines().map(strip).collect::<Vec<_>>().join("\n"))
}

/// `rpc_frames_code`: `200` when the stream opened, `refused` when the call was refused, and the
/// HTTP status for anything else.
pub fn frames_code(reply: &Reply) -> String {
    let refused = reply.status == "200" || (reply.status.starts_with('4') && reply.status != "401");
    if reply.ok() {
        "200".into()
    } else if refused {
        "refused".into()
    } else {
        reply.status.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_that_cannot_be_read_is_no_event() -> Result<()> {
        for unreadable in ["", "not json", "3"] {
            assert_eq!(event_count(unreadable)?, 0, "{unreadable}");
        }
        assert_eq!(event_count(r#"[{"kind":"event"},{"kind":"cursor"}]"#)?, 1);
        Ok(())
    }

    #[test]
    fn the_arguments_are_one_object() -> Result<()> {
        let args = args_of(&[Arg::Text("threadId", "a b"), Arg::Json("limit", "100")])?;
        assert_eq!(args, r#"{"threadId":"a b","limit":100}"#);
        Ok(())
    }

    #[test]
    fn a_refused_stream_and_an_unreachable_stack_are_told_apart() {
        let reply = |status: &str, error: &str| Reply {
            status: status.into(),
            body: String::new(),
            error: error.into(),
        };
        assert_eq!(frames_code(&reply("200", "")), "200");
        assert_eq!(frames_code(&reply("200", "item")), "refused");
        assert_eq!(frames_code(&reply("404", "no")), "refused");
        assert_eq!(frames_code(&reply("401", "no")), "401");
        assert_eq!(frames_code(&reply("000", "no")), "000");
    }

    #[test]
    fn the_header_of_the_variables_needs_no_issuer() -> Result<()> {
        let proxy = Env::of(&[("AUTH_MODE", "proxy-header")]);
        assert_eq!(auth_header(&proxy, "a@b")?, "X-Auth-Request-Email: a@b");
        let given = Env::of(&[("AUTH_BEARER", "t")]);
        assert_eq!(auth_header(&given, "a@b")?, "Authorization: Bearer t");
        Ok(())
    }
}
