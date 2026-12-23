//! The suggestions utility task (ADR 0035, amended 2026-11-28; ANR-1407, ANR-1409): after a job's
//! final answer the orchestrator has a model write the next things the person could say, they reach
//! the screen as a `vymalo.suggestions` card and the log as one `thread_suggested`, and they never
//! send anything.
//!
//! `cargo xtask dev e2e suggestions` needs the `app` profile. The model is `mock-suggestions` on the
//! WireMock `mock-model` (dev/wiremock/model/mappings/suggestions.json): it answers three lines, and it
//! answers nothing in time (a 15 s delay against the endpoint's 10 s timeout) for a conversation that
//! holds `[mock:suggestions-slow]`. The task is configured in dev/orchestrator.yaml
//! (`tasks.suggestions`); with that section absent nobody is asked and no row is written, which is
//! proved by `with_no_suggestions_task_nobody_is_asked_and_no_row_is_written` in
//! crates/app/tests/suggestions.rs rather than here.
//!
//! It speaks what the web speaks (docs/api/agui.md): one runAgent per message, the thread from
//! getThread, the log from exportThread and a fork from forkThread. The checks:
//! * "hi": the thread ends `done`, then one `thread_suggested` appears for that job with three
//!   suggestions, each at most 80 characters, attributed to the orchestrator; the AG-UI stream's card
//!   is `vymalo.suggestions` with the same three; `mock-model` was asked once for `mock-suggestions`,
//!   with the conversation in a fence as data and the language line last;
//! * the suggestions are not the person's words: none of the three is the text that was sent;
//! * `[mock:suggestions-slow] hi`: the model never answers in time, the thread still ends `done`, and
//!   it has no `thread_suggested` and no `error`: a slow model costs nothing;
//! * a fork of the first thread: its own job asks again.
//!
//! The orchestrator's own model calls carry the person's signed prompt and make none for a thread
//! whose latest message has none (ADR 0123): the runs are sent as the signing client
//! (`auth.signingClients`), the same person, with the envelope of dev/prompt-envelope.py (python3).
//!
//! It EMPTIES the request journal of `mock-model` first. Variables: `BASE_URL`, `EDGE_PORT` (8080),
//! `AUTH_EMAIL` (dev@example.com), `MOCK_MODEL_URL`, `MOCK_MODEL_PORT` (8094), `TIMEOUT` (120, the
//! seconds to wait for a thread to stop), `RPC_TIMEOUT` (60).

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::rpc::{Arg, Reply, Rpc, auth_header, frames_code};
use super::{Env, Sheet, empty_journal, fetch, finished, head, jq, jq_or, jqr, uuid, wait_stopped};

const EVERY: Duration = Duration::from_secs(1);

struct Config<'a> {
    /// The person, as the web.
    rpc: Rpc,
    /// The person, as the signing client.
    signed: Rpc,
    root: &'a Path,
    model: String,
    timeout: u64,
}

impl<'a> Config<'a> {
    fn of(env: &Env, root: &'a Path) -> Result<Self> {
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
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }

    /// One run (a message) on `thread`, to its end, signed as the person's client (ADR 0123).
    fn say(&self, thread: &str, text: &str) -> Result<(String, Reply)> {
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
        let out = Command::new("python3")
            .arg("-I")
            .arg(self.root.join("dev/prompt-envelope.py"))
            .args(["chat", thread, &message, text])
            .output()
            .context("run python3")?;
        eprint!("{}", String::from_utf8_lossy(&out.stderr));
        let envelope = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or_default()
            .to_string();
        let reply = self.signed.frames(
            "runAgent",
            &[
                Arg::Text("agentId", "chat"),
                Arg::Json("body", &input),
                Arg::Text("promptUserSignature", &envelope),
            ],
            Some(self.timeout),
        )?;
        Ok((frames_code(&reply), reply))
    }

    /// The thread's state once it stops moving, empty when it was never read.
    fn state(&self, thread: &str) -> Result<String> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        wait_stopped(&self.rpc, thread, EVERY, deadline)
    }

    /// The thread_suggested events, one JSON object each.
    fn suggestions_of(&self, thread: &str) -> Result<Vec<String>> {
        let export = self.rpc.export(thread)?;
        let (_, lines) = jq(
            &[
                "-c",
                r#"[.events[] | select(.kind == "thread_suggested") | {job: .data.job, suggestions: .data.suggestions, by: .actor.name}] | .[]"#,
            ],
            &export.body,
        )?;
        Ok(lines.lines().map(String::from).collect())
    }

    /// Whether the thread got `want` thread_suggested events within `TIMEOUT`.
    fn wait_suggestions(&self, thread: &str, want: usize) -> Result<bool> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        loop {
            if self.suggestions_of(thread)?.len() >= want {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(EVERY);
        }
    }

    /// What mock-suggestions was asked, one JSON body each, oldest first.
    fn asked(&self) -> Result<Vec<String>> {
        let journal = fetch(&format!("{}/__admin/requests", self.model))?;
        let (_, lines) = jq(
            &[
                "-c",
                r#".requests | sort_by(.request.loggedDate) | .[].request.body | fromjson? | select(.model == "mock-suggestions")"#,
            ],
            &journal,
        )?;
        Ok(lines.lines().map(String::from).collect())
    }

    /// The vymalo.suggestions card's content from the thread's replay, as JSON, or empty. The
    /// suggestions come after the job's final answer, so they ride a producer-initiated run of their
    /// own: the replay of the thread is where a screen sees them.
    fn card_of(&self, thread: &str) -> Result<String> {
        let replay = self.rpc.log_of(thread)?;
        let (_, card) = jq(
            &[
                "-c",
                r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.suggestions") | .content] | last // empty"#,
            ],
            &replay,
        )?;
        Ok(card)
    }
}

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    finished(sheet, body, "suggestions e2e")
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env, root)?;
    if !empty_journal(sheet, &config.model)? {
        return Ok(());
    }
    let Some(thread) = a_final_answer(&config, sheet)? else {
        return Ok(());
    };
    if !a_slow_model(&config, sheet)? {
        return Ok(());
    }
    a_fork(&config, sheet, &thread)
}

fn ended(state: &str) -> &str {
    if state.is_empty() { "unknown" } else { state }
}

/// A job's final answer gets three suggestions; the thread, `None` when the run was not accepted.
fn a_final_answer(config: &Config, sheet: &mut Sheet) -> Result<Option<String>> {
    let thread = uuid()?;
    sheet.say(format!("thread {thread} (hi)"));
    let (status, reply) = config.say(&thread, "hi")?;
    if status != "200" {
        sheet.bad(&format!(
            "runAgent chat answered HTTP {status}: {}",
            head(&reply.error, 300)
        ));
        return Ok(None);
    }
    let state = config.state(&thread)?;
    sheet.check(
        state == "done",
        "hi: the thread ended done (the chat answered)",
        &format!("hi: the thread ended '{}', want done", ended(&state)),
    );
    let got = config.wait_suggestions(&thread, 1)?;
    sheet.check(
        got,
        "hi: the log has one thread_suggested",
        &format!(
            "hi: no thread_suggested within {}s (is tasks.suggestions in dev/orchestrator.yaml and mock-suggestions in the model?)",
            config.timeout
        ),
    );
    let one = config
        .suggestions_of(&thread)?
        .into_iter()
        .next()
        .unwrap_or_default();
    the_three(sheet, &one)?;
    the_card(config, sheet, &thread, &one)?;
    the_question(config, sheet)?;
    Ok(Some(thread))
}

fn the_three(sheet: &mut Sheet, one: &str) -> Result<()> {
    let count = jq_or(".suggestions | length", one, "?")?;
    sheet.check(
        count == "3",
        "hi: it holds three suggestions",
        &format!("hi: it holds '{count}' suggestions, want 3"),
    );
    let longest = jq_or("[.suggestions[] | length] | max", one, "?")?;
    sheet.check(
        longest.parse::<i64>().is_ok_and(|n| n <= 80),
        &format!("hi: each suggestion is at most 80 characters (longest {longest})"),
        &format!("hi: the longest suggestion is {longest} characters, want at most 80"),
    );
    let by = jq_or(".by", one, "?")?;
    sheet.check(
        by == "orchestrator",
        "hi: attributed to the orchestrator",
        &format!("hi: attributed to '{by}', want orchestrator"),
    );
    // Never the person's words: none of the three is what was sent.
    let (ok, same) = jq(
        &[
            "-r",
            "--arg",
            "text",
            "hi",
            "[.suggestions[] | select(. == $text)] | length",
        ],
        one,
    )?;
    sheet.check(
        ok && same == "0",
        "hi: none of the suggestions is the person's words",
        "hi: a suggestion repeats the person's words",
    );
    Ok(())
}

/// The screen's card carries the same three.
fn the_card(config: &Config, sheet: &mut Sheet, thread: &str, one: &str) -> Result<()> {
    let card = config.card_of(thread)?;
    if card.is_empty() {
        sheet.bad("hi: the run's stream has no vymalo.suggestions card");
        return Ok(());
    }
    let carded = |input: &str| -> Result<String> {
        let (ok, out) = jq(&["-c", ".suggestions"], input)?;
        Ok(if ok { out } else { "?".into() })
    };
    let (carded, logged) = (carded(&card)?, carded(one)?);
    sheet.check(
        carded == logged,
        "hi: the AG-UI card carries the same three suggestions",
        &format!("hi: the card says {carded}, the log {logged}"),
    );
    Ok(())
}

/// The model was asked once, with the conversation as data and the language line last.
fn the_question(config: &Config, sheet: &mut Sheet) -> Result<()> {
    let n = config
        .asked()?
        .iter()
        .filter(|q| q.contains("user: hi"))
        .count();
    sheet.check(
        n == 1,
        "hi: mock-suggestions was asked once for this conversation",
        &format!("hi: mock-suggestions was asked {n} times for this conversation, want 1"),
    );
    let first = config.asked()?.into_iter().next().unwrap_or_default();
    let prompt = jqr(r#"[.instructions, .input] | join("\n---\n")"#, &first)?;
    sheet.check(
        prompt.contains("user: hi"),
        "hi: the conversation is in the prompt as data",
        "hi: the prompt does not hold 'user: hi'",
    );
    sheet.check(
        prompt.to_ascii_lowercase().contains("language"),
        "hi: the prompt names the language",
        "hi: the prompt names no language",
    );
    Ok(())
}

/// A model that never answers costs nothing. `false` when the run was not accepted.
fn a_slow_model(config: &Config, sheet: &mut Sheet) -> Result<bool> {
    let thread = uuid()?;
    sheet.say(format!("thread {thread} ([mock:suggestions-slow] hi)"));
    let (status, _) = config.say(&thread, "[mock:suggestions-slow] hi")?;
    if status != "200" {
        sheet.bad(&format!("slow: runAgent chat answered HTTP {status}"));
        return Ok(false);
    }
    let state = config.state(&thread)?;
    sheet.check(
        state == "done",
        "slow: the thread still ended done",
        &format!("slow: the thread ended '{}', want done", ended(&state)),
    );
    sheet.check(
        config.suggestions_of(&thread)?.is_empty(),
        "slow: no thread_suggested (the model was too slow)",
        "slow: the log holds a thread_suggested although the model timed out",
    );
    let export = config.rpc.export(&thread)?;
    let errors = jq_or(
        r#"[.events[] | select(.kind == "error")] | length"#,
        &export.body,
        "?",
    )?;
    sheet.check(
        errors == "0",
        "slow: and no error in its log",
        &format!("slow: the log holds {errors} error event(s)"),
    );
    Ok(true)
}

/// A fork inherits none. It copies the parent's log verbatim, the parent's thread_suggested
/// included; what the contract promises is that the fork's OWN jobs ask again, so the count grows by
/// exactly one when its job ends.
fn a_fork(config: &Config, sheet: &mut Sheet, thread: &str) -> Result<()> {
    let reply = config.rpc.call(
        "forkThread",
        &[
            Arg::Text("threadId", thread),
            Arg::Json("body", r#"{"after": 1}"#),
        ],
    )?;
    let forked = jqr(".id // empty", &reply.body)?;
    if forked.is_empty() {
        sheet.bad(&format!("fork: forkThread {thread} answered no id"));
        return Ok(());
    }
    let before = config.suggestions_of(&forked)?.len();
    let (status, _) = config.say(&forked, "hi again")?;
    if status != "200" {
        sheet.bad(&format!("fork: runAgent chat answered HTTP {status}"));
        return Ok(());
    }
    let state = config.state(&forked)?;
    sheet.check(
        state == "done",
        "fork: its own message ended done",
        &format!("fork: ended '{}', want done", ended(&state)),
    );
    let asked = config.wait_suggestions(&forked, before + 1)?;
    sheet.check(
        asked,
        &format!(
            "fork: its own job asked again ({before} from the parent's log, one more of its own)"
        ),
        &format!(
            "fork: no thread_suggested of its own within {}s (had {before})",
            config.timeout
        ),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn env(base: &str) -> Env {
        Env::of(&[
            ("BASE_URL", base),
            ("MOCK_MODEL_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("runAgent") {
                "[]"
            } else if path.ends_with("getThread") {
                r#"{"state":"failed"}"#
            } else {
                "{}"
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &root(), &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l == "FAIL hi: the thread ended 'failed', want done")
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("suggestions e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        // The waits alone: the journal reset before them has the fixed 30 s of its curl.
        let base = silent()?;
        let root = root();
        let config = Config::of(&env(&base), &root)?;
        let started = Instant::now();
        assert_eq!(config.state("t")?, "");
        assert!(!config.wait_suggestions("t", 1)?);
        assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
        Ok(())
    }
}
