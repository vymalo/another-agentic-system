//! The coder asks three questions as one set (`questions/v1`): the run ends on an interrupt that
//! carries the set, an answer that breaks a rule is refused with its code and changes nothing, and a
//! good answer reaches the coder, whose next words quote it.
//!
//! The coder is the agent `adam` of the app profile on the scripted model `mock-openai`. A stream
//! that ends is not a run that ended (ADR 0082), so a run is reopened from the last id seen.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (dev@example.com),
//! `MOCK_OPENAI_URL` (http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}, the coder's model), `CODER_URL`
//! (http://127.0.0.1:${CODER_PORT:-8090}, only to read its card), `TIMEOUT` (120, the seconds to
//! wait for a run to end), `RPC_TIMEOUT`.
//!
//! Last, the agent `team-lead` (the script `[mock:option-code]` of dev/wiremock/model) asks a question whose
//! options have a `code`: the interrupt carries the set as it was asked for a client that reads `code`,
//! and one with the code in the question's `description` for a client that does not.
//!
//! It EMPTIES the request journal of `mock-openai` first.

use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::rpc::{Arg, Reply, Rpc, auth_header, error_code, events_of, frames_code};
use super::talk::{answered, or_none, outcome, said_live, why};
use super::{Env, Sheet, empty_journal, finished, head, jq, of, taken, uuid, wait_stopped};

const QUESTIONS: &str = "https://agents.vymalo.com/a2a/extensions/questions/v1";

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "questions e2e")
}

struct Stack {
    rpc: Rpc,
    openai: String,
    coder: String,
    timeout: u64,
    thread: String,
    agent: &'static str,
}

/// One run of the coder, read to its end.
struct Run {
    /// How the run stream ended: success, interrupt, `error: <code>`, or empty.
    outcome: String,
    /// The state the thread ended in; empty when it was never read.
    state: String,
    /// The words the coder spoke in this run.
    said: String,
    /// Every event of the thread so far, a JSON array.
    events: String,
    frames: String,
}

impl Stack {
    fn post(&self, input: &str) -> Result<(String, Reply)> {
        let reply = self.rpc.frames(
            "runAgent",
            &[Arg::Text("agentId", self.agent), Arg::Json("body", input)],
            Some(self.timeout),
        )?;
        Ok((frames_code(&reply), reply))
    }

    /// Runs `input` and waits for the run to end; `None` when the run was not accepted (said).
    fn stream(&self, sheet: &mut Sheet, input: &str, label: &str) -> Result<Option<Run>> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        let (code, reply) = self.post(input)?;
        if code != "200" {
            sheet.bad(&format!(
                "{label}: runAgent {} answered HTTP {code}: {} {}",
                self.agent,
                head(&reply.error, 300),
                head(&reply.body, 400)
            ));
            return Ok(None);
        }
        let frames = self
            .rpc
            .run_to_end(&self.thread, &reply.body, self.timeout)?;
        let events = events_of(&frames)?;
        let outcome = outcome(&events)?;
        let said = said_live(&events)?;
        let state = wait_stopped(&self.rpc, &self.thread, Duration::from_secs(2), deadline)?;
        let events = self.rpc.log_of(&self.thread)?;
        let shown = if said.is_empty() { "<nothing>" } else { &said };
        sheet.say(format!("{label}: the agent said: {shown}"));
        Ok(Some(Run {
            outcome,
            state,
            said,
            events,
            frames,
        }))
    }

    /// The RunAgentInput of a run with one new user message.
    fn input_message(&self, text: &str) -> Result<String> {
        let (run, message) = (uuid()?, uuid()?);
        of(
            "",
            &[
                "-nc",
                "--arg",
                "thread",
                &self.thread,
                "--arg",
                "run",
                &run,
                "--arg",
                "msg",
                &message,
                "--arg",
                "text",
                text,
                r#"{
      threadId: $thread, runId: $run, state: {}, tools: [], context: [],
      messages: [{id: $msg, role: "user", content: $text}]}"#,
            ],
        )
    }

    /// The RunAgentInput of a run that answers an interrupt.
    fn resume_input(&self, interrupt: &str, answer: &str) -> Result<String> {
        let run = uuid()?;
        of(
            "",
            &[
                "-nc",
                "--arg",
                "thread",
                &self.thread,
                "--arg",
                "run",
                &run,
                "--arg",
                "int",
                interrupt,
                "--argjson",
                "answer",
                answer,
                r#"{
      threadId: $thread, runId: $run, state: {}, tools: [], context: [], messages: [],
      resume: [{interruptId: $int, status: "resolved", payload: $answer}]}"#,
            ],
        )
    }

    fn state(&self) -> Result<String> {
        let reply = self
            .rpc
            .call("getThread", &[Arg::Text("threadId", &self.thread)])?;
        of(&reply.body, &["-r", ".state // empty"])
    }

    /// The requests the coder's model mock got for mock-coder, oldest first.
    fn requests(&self) -> Result<String> {
        answered(&self.openai, "mock-coder")
    }

    fn card(&self, sheet: &mut Sheet) -> Result<()> {
        let dir = crate::util::TempDir::new("card")?;
        let card = dir.path().join("card.json");
        let url = format!("{}/.well-known/agent-card.json", self.coder);
        let out = Command::new("curl")
            .args(["-s", "-o"])
            .arg(&card)
            .args(["-w", "%{http_code}", "--max-time", "30", &url])
            .output()
            .context("run curl")?;
        let code = String::from_utf8_lossy(&out.stdout);
        if code != "200" {
            let code = if code.is_empty() { "none" } else { &code };
            sheet.bad(&format!(
                "the coder's card: GET {url} answered HTTP {code} (is the coder's port published? CODER_URL names it)"
            ));
            return Ok(());
        }
        let body = std::fs::read_to_string(&card).unwrap_or_default();
        let (lists, _) = jq(
            &[
                "-e",
                "--arg",
                "u",
                QUESTIONS,
                ".capabilities.extensions[]? | select(.uri == $u)",
            ],
            &body,
        )?;
        sheet.check(
            lists,
            &format!("the coder's card lists {QUESTIONS}"),
            &format!(
                "the coder's card does not list {QUESTIONS} (is the image pinned in compose.yaml adam-rs v0.24.0 or later?)"
            ),
        );
        Ok(())
    }
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let base = env.url("BASE_URL", &edge);
    let email = env.or("AUTH_EMAIL", "dev@example.com");
    let openai = format!("http://127.0.0.1:{}", env.or("MOCK_OPENAI_PORT", "8091"));
    let coder = format!("http://127.0.0.1:{}", env.or("CODER_PORT", "8090"));
    let header = auth_header(env, &email)?;
    let stack = Stack {
        rpc: Rpc::new(env, &base, header)?,
        openai: env.url("MOCK_OPENAI_URL", &openai),
        coder: env.url("CODER_URL", &coder),
        timeout: env.seconds("TIMEOUT", 120)?,
        thread: uuid()?,
        agent: "adam",
    };
    sheet.say(format!("thread {}", stack.thread));
    stack.card(sheet)?;
    empty_journal(sheet, &stack.openai)?;

    let Some(asked) = first_run(&stack, sheet)? else {
        return Ok(());
    };
    broken_answer(&stack, sheet, &asked)?;
    if !the_answers(&stack, sheet, &asked)? {
        return Ok(());
    }
    let requests = stack.requests()?;
    let errors = taken(
        &requests,
        &["-r", "[.[] | select(.status != 200)] | length"],
    )?;
    sheet.check(
        errors == "0",
        "the coder's model answered every request without an error",
        &format!("the coder's model answered {errors} requests with an error"),
    );
    option_code(stack, sheet)?;
    sheet.say("");
    Ok(())
}

/// An option's `code` reaches the clients that read it and the ones that do not, in one interrupt.
fn option_code(stack: Stack, sheet: &mut Sheet) -> Result<()> {
    let stack = Stack {
        thread: uuid()?,
        agent: "team-lead",
        ..stack
    };
    sheet.say("");
    sheet.say(format!(
        "run 4: [mock:option-code], the agent team-lead, thread {}",
        stack.thread
    ));
    let input = stack.input_message("[mock:option-code] make the download survive")?;
    let Some(run) = stack.stream(sheet, &input, "run 4")? else {
        return Ok(());
    };
    let (_, interrupt) = jq(
        &[
            "-sc",
            r#"[.[] | select(.type == "RUN_FINISHED")] | last | .outcome.interrupts[0] // {}"#,
        ],
        &events_of(&run.frames)?,
    )?;
    let mut holds = |what: &str, filter: &str| -> Result<()> {
        let (ok, _) = jq(&["-e", filter], &interrupt)?;
        sheet.check(
            ok,
            &format!("run 4: {what}"),
            &format!("run 4: not so: {what}: {}", head(&interrupt, 900)),
        );
        Ok(())
    };
    holds(
        "vymalo.questionsWithCode is the set as it was asked, with the code of both options",
        r#".metadata["vymalo.questionsWithCode"].questions[0] | .description == "Both stop the crash." and (.options | map(.code)) == ["retry(3, || fetch(url))", "fetch(url)?;"]"#,
    )?;
    holds(
        "vymalo.questions has no code, and shows both in the question's description",
        r#".metadata["vymalo.questions"].questions[0] | (.options | all(has("code") | not)) and (.description | startswith("Both stop the crash.") and contains("retry(3, || fetch(url))") and contains("fetch(url)?;"))"#,
    )
}

/// The interrupt to answer.
struct Asked {
    interrupt: String,
    ask: String,
}

/// RUN 1: three questions at once, as one set. `None` when there is nothing to answer.
fn first_run(stack: &Stack, sheet: &mut Sheet) -> Result<Option<Asked>> {
    sheet.say("");
    sheet.say("run 1: [mock:choices]");
    let input = stack.input_message("[mock:choices] set up the project")?;
    let Some(run) = stack.stream(sheet, &input, "run 1")? else {
        return Ok(None);
    };
    sheet.check(
        run.outcome == "interrupt",
        "run 1: the run stream ended with RUN_FINISHED (interrupt): the coder waits for the person",
        &format!(
            "run 1: the run stream ended with '{}', want RUN_FINISHED (interrupt)",
            or_none(&run.outcome, "no terminal event")
        ),
    );
    if run.state == "blocked" {
        sheet.ok("run 1: the thread ended blocked (the coder asked)");
    } else {
        sheet.bad(&format!(
            "run 1: the thread ended '{}' (after at most {}s), want blocked",
            or_none(&run.state, "unknown"),
            stack.timeout
        ));
        why(sheet, &run.events)?;
    }
    let (ok, interrupt) = jq(
        &[
            "-sc",
            r#"[.[] | select(.type == "RUN_FINISHED")] | last | .outcome.interrupts[0] // {}"#,
        ],
        &events_of(&run.frames)?,
    )?;
    let interrupt = if ok { interrupt } else { "{}".into() };
    let id = taken(&interrupt, &["-r", ".id // empty"])?;
    let ask = taken(
        &interrupt,
        &["-r", r#".metadata["vymalo.questions"].askId // empty"#],
    )?;
    let holds = |filter: &str| -> Result<bool> { Ok(jq(&["-e", filter], &interrupt)?.0) };
    sheet.check(
        holds(
            r#".metadata["vymalo.questions"] | (.questions | map(.id)) == ["db", "auth", "deploy"] and (.questions | all(.kind == "single"))"#,
        )?,
        "run 1: the interrupt carries one set of three single-choice questions: db, auth, deploy",
        &format!(
            "run 1: the interrupt does not carry the set: {}",
            head(&interrupt, 500)
        ),
    );
    sheet.check(
        holds(r#".responseSchema | type == "object" and (.required != ["text"])"#)?,
        "run 1: the interrupt has a response schema generated from the set",
        &format!(
            "run 1: the interrupt's responseSchema is missing or the old {{text}} one: {}",
            head(&interrupt, 500)
        ),
    );
    if id.is_empty() || ask.is_empty() {
        sheet.bad("run 1: no interrupt id or askId to answer");
        return Ok(None);
    }
    Ok(Some(Asked { interrupt: id, ask }))
}

/// RUN 2: an answer that breaks a rule.
fn broken_answer(stack: &Stack, sheet: &mut Sheet, asked: &Asked) -> Result<()> {
    sheet.say("");
    sheet.say("run 2: an answer with a question missing");
    let answer = of(
        "",
        &[
            "-nc",
            "--arg",
            "a",
            &asked.ask,
            r#"{askId: $a, answers: [{id: "db", choices: ["pg"]}]}"#,
        ],
    )?;
    let (code, reply) = stack.post(&stack.resume_input(&asked.interrupt, &answer)?)?;
    // A run refused before its stream opens is `refused`; the status is in the error, and the
    // contract's code leads the message of the refusal.
    sheet.check(
        code == "refused" && reply.error.contains("HTTP 422"),
        "run 2: the answer is refused with 422",
        &format!(
            "run 2: the answer was answered '{code}', want refused with HTTP 422: {} {}",
            head(&reply.error, 300),
            head(&reply.body, 300)
        ),
    );
    let refusal = error_code(&reply.body)?;
    sheet.check(
        refusal == "missing_required",
        "run 2: the code is missing_required",
        &format!(
            "run 2: the code is '{}', want missing_required: {}",
            or_none(&refusal, "none"),
            head(&reply.body, 300)
        ),
    );
    let now = stack.state()?;
    sheet.check(
        now == "blocked",
        "run 2: nothing was written, the thread still waits",
        &format!(
            "run 2: the thread is '{}', want blocked",
            or_none(&now, "unknown")
        ),
    );
    Ok(())
}

/// RUN 3: the answers. False when the run was not accepted.
fn the_answers(stack: &Stack, sheet: &mut Sheet, asked: &Asked) -> Result<bool> {
    sheet.say("");
    sheet.say("run 3: the answers db=pg, auth=keycloak, deploy=compose");
    let answer = of(
        "",
        &[
            "-nc",
            "--arg",
            "a",
            &asked.ask,
            r#"{askId: $a, answers: [
  {id: "db", choices: ["pg"]}, {id: "auth", choices: ["keycloak"]}, {id: "deploy", choices: ["compose"]}]}"#,
        ],
    )?;
    let input = stack.resume_input(&asked.interrupt, &answer)?;
    let Some(run) = stack.stream(sheet, &input, "run 3")? else {
        return Ok(false);
    };
    sheet.check(
        matches!(run.outcome.as_str(), "interrupt" | "success"),
        &format!(
            "run 3: the run stream ended with RUN_FINISHED ({})",
            run.outcome
        ),
        &format!(
            "run 3: the run stream ended with '{}', want RUN_FINISHED",
            or_none(&run.outcome, "no terminal event")
        ),
    );
    if matches!(run.state.as_str(), "blocked" | "done") {
        sheet.ok(&format!(
            "run 3: the thread ended {}, not failed",
            run.state
        ));
    } else {
        sheet.bad(&format!(
            "run 3: the thread ended '{}' (after at most {}s), want blocked or done",
            or_none(&run.state, "unknown"),
            stack.timeout
        ));
        why(sheet, &run.events)?;
    }
    for word in ["Postgres", "Keycloak", "Compose"] {
        sheet.check(
            run.said.contains(word),
            &format!("run 3: the coder's next words quote {word}"),
            &format!("run 3: the coder's next words do not quote {word}"),
        );
    }
    let export = stack.rpc.export(&stack.thread)?;
    if export.ok() {
        log(sheet, &export.body, &asked.ask)?;
    } else {
        sheet.bad(&format!(
            "run 3: exportThread {}: {} {}",
            stack.thread,
            head(&export.error, 300),
            head(&export.body, 300)
        ));
    }
    Ok(true)
}

fn log(sheet: &mut Sheet, export: &str, ask: &str) -> Result<()> {
    let asked = taken(
        export,
        &[
            "-r",
            r#"[.events[] | select(.kind == "questions_asked")] | length"#,
        ],
    )?;
    let answered = taken(
        export,
        &[
            "-c",
            r#"[.events[] | select(.kind == "questions_answered") | .data] | first // {}"#,
        ],
    )?;
    sheet.check(
        asked == "1",
        "run 3: the log holds one questions_asked",
        &format!("run 3: the log holds {asked} questions_asked, want one"),
    );
    let (ok, _) = jq(
        &[
            "-e",
            "--arg",
            "a",
            ask,
            r#".askId == $a and .outcome == "answered" and (.answers.answers | length) == 3"#,
        ],
        &answered,
    )?;
    sheet.check(
        ok,
        "run 3: the log holds questions_answered (outcome answered, three entries)",
        &format!("run 3: questions_answered is {answered}"),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("MOCK_OPENAI_URL", base),
            ("CODER_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run(&env, sheet)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| (200, "{}".to_string()))?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL the coder's card does not list")),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("questions e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        // The card and the journal answer (curl gives them 30 s of their own); the API does not.
        let other = answering(|_, _| (200, "{}".to_string()))?;
        let env = Env::of(&[
            ("BASE_URL", &silent()?),
            ("MOCK_OPENAI_URL", &other),
            ("CODER_URL", &other),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        let mut sheet = Sheet::new();
        let started = Instant::now();
        assert_eq!(run(&env, &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL run 1: runAgent adam answered HTTP 000")),
            "{:?}",
            sheet.lines
        );
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }
}
