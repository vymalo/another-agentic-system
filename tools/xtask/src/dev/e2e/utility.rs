//! What the scenarios of the orchestrator's own model calls (ADR 0005, 0035) share: a run signed as
//! the person's client, the waits on a thread and on the model's journal, and that journal's reset.
//! The calls carry the person's signed prompt and none is made for a thread whose latest message has
//! none (ADR 0123): the runs are sent as the signing client, with the envelope of
//! dev/prompt-envelope.py.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::rpc::{Arg, Reply, Rpc, auth_header, frames_code};
use super::{Env, Sheet, fetch, head, jq, jq_or, reset_journal, uuid, wait_stopped};

const EVERY: Duration = Duration::from_secs(1);

/// The person's envelope of one message and, second, its binding (dev/prompt-envelope.py).
pub(super) fn envelope(
    root: &Path,
    agent: &str,
    thread: &str,
    message: &str,
    text: &str,
) -> Result<(String, String)> {
    let out = Command::new("python3")
        .arg("-I")
        .arg(root.join("dev/prompt-envelope.py"))
        .args([agent, thread, message, text])
        .output()
        .context("run python3")?;
    eprint!("{}", String::from_utf8_lossy(&out.stderr));
    let printed = String::from_utf8_lossy(&out.stdout);
    let mut lines = printed.lines();
    Ok((
        lines.next().unwrap_or_default().to_string(),
        lines.next().unwrap_or_default().to_string(),
    ))
}

/// One run (a message) of `agent` on `thread`, to its end, signed as the person's client
/// (ADR 0123): `signed` calls as that client, and dev/prompt-envelope.py signs the text.
pub(super) fn signed_message(
    signed: &Rpc,
    root: &Path,
    agent: &str,
    thread: &str,
    text: &str,
    seconds: u64,
) -> Result<(String, Reply)> {
    let message = uuid()?;
    let input = jq(
        &[
            "-n",
            "--arg",
            "thread",
            thread,
            "--arg",
            "run",
            &uuid()?,
            "--arg",
            "msg",
            &message,
            "--arg",
            "text",
            text,
            r#"{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}"#,
        ],
        "",
    )?
    .1;
    let (envelope, _) = envelope(root, agent, thread, &message, text)?;
    let reply = signed.frames(
        "runAgent",
        &[
            Arg::Text("agentId", agent),
            Arg::Json("body", &input),
            Arg::Text("promptUserSignature", &envelope),
        ],
        Some(seconds),
    )?;
    Ok((frames_code(&reply), reply))
}

/// The stack as these scenarios see it.
pub(super) struct Stack<'a> {
    /// The person, as the web.
    pub rpc: Rpc,
    /// The person, as the signing client.
    signed: Rpc,
    root: &'a Path,
    /// `mock-model`.
    pub model: String,
    pub email: String,
    pub timeout: u64,
    /// The unit of the pauses before a count that must not have grown is read.
    pub settle: Duration,
}

impl<'a> Stack<'a> {
    pub fn of(env: &Env, root: &'a Path) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let email = env.or("AUTH_EMAIL", "dev@example.com");
        let auth = auth_header(env, &email)?;
        let signing = auth_header(&env.with("OIDC_AZP", "dev-signing"), &email)?;
        let model = format!("http://127.0.0.1:{}", env.or("MOCK_MODEL_PORT", "8094"));
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            signed: Rpc::new(env, &base, signing)?,
            root,
            model: env.url("MOCK_MODEL_URL", &model),
            email,
            timeout: env.seconds("TIMEOUT", 120)?,
            settle: Duration::from_secs(1),
        })
    }

    /// A message to the chat agent.
    pub fn say(&self, thread: &str, text: &str) -> Result<(String, Reply)> {
        signed_message(&self.signed, self.root, "chat", thread, text, self.timeout)
    }

    pub fn deadline(&self) -> Instant {
        Instant::now() + Duration::from_secs(self.timeout)
    }

    /// The thread's state once it stops moving, empty when it was never read.
    pub fn state(&self, thread: &str) -> Result<String> {
        wait_stopped(&self.rpc, thread, EVERY, self.deadline())
    }

    /// The member `name` of the thread, empty when it has none or the thread is not read.
    pub fn member(&self, thread: &str, name: &str) -> Result<String> {
        let reply = self
            .rpc
            .call("getThread", &[Arg::Text("threadId", thread)])?;
        jq_or(&format!(".{name} // empty"), &reply.body, "")
    }

    /// Whether the thread's member `name` is `want` within `TIMEOUT`.
    pub fn wait_member(&self, thread: &str, name: &str, want: &str) -> Result<bool> {
        let deadline = self.deadline();
        loop {
            if self.member(thread, name)? == want {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(EVERY);
        }
    }

    /// What `program` makes of the model's journal, one JSON document a line.
    pub fn requests(&self, program: &str) -> Result<Vec<String>> {
        let journal = fetch(&format!("{}/__admin/requests", self.model))?;
        let (_, lines) = jq(&["-c", program], &journal)?;
        Ok(lines.lines().map(String::from).collect())
    }

    /// The requests that hold `marker`.
    pub fn holding(&self, program: &str, marker: &str) -> Result<Vec<String>> {
        let mut requests = self.requests(program)?;
        requests.retain(|r| r.contains(marker));
        Ok(requests)
    }

    /// Whether `want` requests hold `marker` within `TIMEOUT`.
    pub fn wait_holding(&self, program: &str, marker: &str, want: usize) -> Result<bool> {
        let deadline = self.deadline();
        loop {
            if self.holding(program, marker)?.len() >= want {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(EVERY);
        }
    }

    /// What `program` (with `$id`, the thread) makes of the thread list (listThreads).
    pub fn sidebar(&self, thread: &str, program: &str) -> Result<String> {
        let reply = self.rpc.call("listThreads", &[])?;
        Ok(jq(&["-r", "--arg", "id", thread, program], &reply.body)?.1)
    }

    /// Empties the model's journal and resets its scenarios; false (with its FAIL line) when it
    /// cannot.
    pub fn reset(&self, sheet: &mut Sheet) -> Result<bool> {
        let code = reset_journal(&self.model)?;
        if code != "200" {
            sheet.bad(&format!(
                "journal reset: {} answered HTTP {code}",
                self.model
            ));
            return Ok(false);
        }
        sheet.ok(&format!("journal reset: {}", self.model));
        let code = reset_scenarios(&self.model)?;
        if code != "200" {
            sheet.bad(&format!(
                "scenarios reset: {} answered HTTP {code}",
                self.model
            ));
            return Ok(false);
        }
        sheet.ok(&format!("scenarios reset: {}", self.model));
        Ok(true)
    }

    pub fn unmatched(&self, sheet: &mut Sheet) -> Result<()> {
        let journal = fetch(&format!("{}/__admin/requests/unmatched", self.model))?;
        let unmatched = jq_or(".requests | length", &journal, "?")?;
        sheet.check(
            unmatched == "0",
            "mock-model matched every request",
            &format!(
                "mock-model saw {unmatched} unmatched requests (see {}/__admin/requests/unmatched)",
                self.model
            ),
        );
        Ok(())
    }

    /// `say`, and its FAIL line when it was not answered 200 (with why, if `why`): false then.
    pub fn sent(&self, sheet: &mut Sheet, thread: &str, text: &str, why: bool) -> Result<bool> {
        let (code, reply) = self.say(thread, text)?;
        if code == "200" {
            return Ok(true);
        }
        let mut line = format!(
            "runAgent chat answered HTTP {}",
            if code.is_empty() { "none" } else { &code }
        );
        if why {
            line = format!("{line}: {}", head(&reply.error, 300).trim_end_matches('\n'));
        }
        sheet.bad(&line);
        Ok(false)
    }

    /// Says `text` on a new thread and checks it ends done. None (with its FAIL line) when the run
    /// was not answered.
    pub fn a_thread(
        &self,
        sheet: &mut Sheet,
        label: &str,
        header: &str,
        text: &str,
    ) -> Result<Option<String>> {
        let thread = uuid()?;
        sheet.say(format!("thread {thread} ({header})"));
        if !self.sent(sheet, &thread, text, false)? {
            return Ok(None);
        }
        let state = self.state(&thread)?;
        sheet.check(
            state == "done",
            &format!("{label}: the thread ended done"),
            &format!("{label}: the thread ended '{}', want done", unknown(&state)),
        );
        Ok(Some(thread))
    }
}

/// A state as a FAIL line says it.
pub(super) fn unknown(state: &str) -> &str {
    if state.is_empty() { "unknown" } else { state }
}

/// `POST /__admin/scenarios/reset`: the status, `000` when nothing answered.
fn reset_scenarios(model: &str) -> Result<String> {
    let out = Command::new("curl")
        .args(["-s", "-o", "/dev/null", "-w", "%{http_code}"])
        .args(["--max-time", "30", "-X", "POST"])
        .arg(format!("{model}/__admin/scenarios/reset"))
        .output()
        .context("run curl")?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
