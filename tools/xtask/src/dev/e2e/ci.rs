//! The CI gate (ADR 0017, ADR 0018): a gated job waits for a CI report, a red report sends the agent
//! back, a green one for the new commit finishes the job. It plays CI with what
//! `cargo xtask dev ci-webhook` sends, so it exercises the whole path: signature, inbox, watch, gate.
//!
//! It needs `mock-coder-ci` (dev/agents.yaml: the WireMock coder under `gate: {require: [ci]}` and
//! `ci.required: [ci/build]`: only a report named ci/build counts), the webhook surface
//! (ORCH_SURFACES=agui,webhook-generic and WEBHOOK_GENERIC_SECRETS in compose.yaml), and a Caddyfile
//! that passes /webhooks/* on without an identity. It does not need the `app` profile's coder.
//!
//! In one run (a run is one runAgent, streamed until it ends):
//!
//! 1. a report with a wrong signature, and one with a stale timestamp, are 401 (nothing is stored);
//! 2. the job waits: the mock says `red-once`, pushes commit 1111111 and completes, and the thread is
//!    `verifying` with the gate `ci` and the sha of that commit;
//! 3. a red report for that commit sends the agent back: attempt 2 (a new A2A task in the same
//!    context), which pushes commit 2222222 and completes; the thread is `verifying` again;
//! 4. a report for the OLD commit is a card and changes nothing, and neither does a `skipped` report
//!    of a check the gate does not name (`docs`): no first report decides;
//! 5. a green report for the new commit ends the job: `done`, attempt 2 of 3, and the run ends
//!    RUN_FINISHED success;
//! 6. the same report again (same timestamp and body, whatever the delivery id) is accepted twice
//!    (202) and counted once;
//! 7. the chat shows a `vymalo.ci` card for every report, each with an id of its own.
//!
//! Variables (all optional): `CI_E2E_FORCE` (1: run even when this database has run it before),
//! `BASE_URL` (http://127.0.0.1:8080), `AGENT_ID` (mock-coder-ci), `AUTH_EMAIL` (dev@example.com),
//! `TIMEOUT` (90, the seconds any one wait may take), `RPC_TIMEOUT` (60), and those of the token and
//! of `ci-webhook` (`WEBHOOK_SECRET`).
//!
//! The mock pushes the same two commits every time, and a commit is watched by the first job that
//! pushed it, so the scenario passes once per database: start from a fresh stack
//! (`docker compose down -v`) to run it again. (Real agents push new commits; ADR 0016, open question
//! 30.) A second run is recognised at the start and SKIPPED (exit status 77, with the command that
//! resets the stack) instead of failing on a report that goes to the first job; `CI_E2E_FORCE=1` runs
//! anyway.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;

use super::rpc::{Arg, Pending, Rpc, auth_header, events_of};
use super::{Env, Sheet, Stop, code, jq, jqr, uuid};
use crate::dev::ci_webhook;

/// What the mock's `red-once` script reports (dev/wiremock/agent): the commit of attempt 1 and of
/// attempt 2, in the repository `ci-webhook` reports on by default.
const FIRST: &str = "1111111111111111111111111111111111111111";
const SECOND: &str = "2222222222222222222222222222222222222222";

/// How often a wait looks again: five times a second.
const POLL: Duration = Duration::from_millis(200);

struct Config<'a> {
    env: &'a Env,
    base: String,
    rpc: Rpc,
    agent: String,
    timeout: u64,
}

impl<'a> Config<'a> {
    fn of(env: &'a Env) -> Result<Self> {
        let base = env.or("BASE_URL", "http://127.0.0.1:8080");
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        Ok(Self {
            env,
            rpc: Rpc::new(env, &base, auth)?,
            base,
            agent: env.or("AGENT_ID", "mock-coder-ci"),
            timeout: env.seconds("TIMEOUT", 90)?,
        })
    }

    /// Plays CI against the same base URL: `HTTP <status>` of the delivery, empty when it was not
    /// sent (the reason is on stderr).
    fn ci(&self, args: &[&str]) -> String {
        let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        let env = |name: &str| match name {
            "BASE_URL" => Some(self.base.clone()),
            _ => self.env.set(name),
        };
        match ci_webhook::status_line(&args, &env) {
            Ok(line) => line.split(' ').take(2).collect::<Vec<_>>().join(" "),
            Err(e) => {
                eprintln!("error: {e:#}");
                String::new()
            }
        }
    }

    /// `jq -r` over the thread of the resource API.
    fn thread_of(&self, thread: &str, program: &str) -> Result<String> {
        let reply = self
            .rpc
            .call("getThread", &[Arg::Text("threadId", thread)])?;
        if !reply.ok() {
            eprintln!("{}", reply.error);
        }
        jqr(program, &reply.body)
    }

    /// Polls the thread until `program` over getThread gives `want`: `TIMEOUT * 5` looks. A stack
    /// that does not answer would take as many calls of `RPC_TIMEOUT` each, so the wait then ends
    /// once `TIMEOUT` seconds have passed.
    fn wait_for(
        &self,
        sheet: &mut Sheet,
        thread: &str,
        name: &str,
        program: &str,
        want: &str,
    ) -> Result<()> {
        let started = Instant::now();
        let limit = self.timeout.saturating_mul(5);
        let mut looks = 0;
        loop {
            let reply = self
                .rpc
                .call("getThread", &[Arg::Text("threadId", thread)])?;
            let got = jqr(program, &reply.body)?;
            if got == want {
                sheet.ok(name);
                return Ok(());
            }
            looks += 1;
            let silent =
                reply.status == "000" && started.elapsed() >= Duration::from_secs(self.timeout);
            if looks >= limit || silent {
                sheet.bad(&format!(
                    "{name}: expected '{want}', still '{got}' after {}s",
                    self.timeout
                ));
                eprintln!(
                    "      (a stack that has run this script before watches these commits for the earlier job: docker compose down -v)"
                );
                return Err(Stop(1).into());
            }
            std::thread::sleep(POLL);
        }
    }
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    if body.is_ok() && !sheet.failed {
        sheet.say("all checks passed");
    }
    code(body, sheet)
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env)?;

    sheet.say("== the agent is there, gated on ci");
    let listed = config.rpc.call("listAgents", &[])?;
    if !listed.ok() {
        eprintln!("{}", listed.error);
    }
    let (_, lists) = jq(
        &[
            "-r",
            "--arg",
            "id",
            &config.agent,
            "[.[].id] | index($id) != null",
        ],
        &listed.body,
    )?;
    sheet.expect(
        &format!("listAgents lists {}", config.agent),
        &lists,
        "true",
    );

    has_not_run(&config, sheet)?;

    sheet.say("== a delivery that is not signed by the secret is refused");
    sheet.expect(
        "a wrong secret is 401",
        &config.ci(&[
            "--sha",
            FIRST,
            "--secret",
            "not-the-secret",
            "--expect",
            "401",
        ]),
        "HTTP 401",
    );
    let stale = (SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() - 3600).to_string();
    sheet.expect(
        "a stale timestamp is 401",
        &config.ci(&["--sha", FIRST, "--timestamp", &stale, "--expect", "401"]),
        "HTTP 401",
    );

    sheet.say("== the job waits for CI");
    let thread = uuid()?;
    // The run stays open while the job is queued, working or verifying, so it is left running.
    let mut run = start_run(&config, &thread)?;
    config.wait_for(
        sheet,
        &thread,
        "attempt 1 pushed a commit and the thread is verifying",
        r#"[.state, .job.sha[0:7]] | join(" ")"#,
        "verifying 1111111",
    )?;
    sheet.expect(
        "the gate is ci, attempt 1 of 3",
        &config.thread_of(
            &thread,
            r#"[(.job.gate | join("+")), .job.attempt, .job.maxAttempts] | join(" ")"#,
        )?,
        "ci 1 3",
    );

    the_reports(&config, sheet, &thread)?;

    // The run ends when the job does.
    let limit = config.timeout.saturating_mul(5);
    let mut looks = 0;
    while run.running()? {
        looks += 1;
        if looks >= limit {
            break;
        }
        std::thread::sleep(POLL);
    }
    if run.running()? {
        sheet.bad("the run did not end after the job was done");
    } else {
        let (_, frames, _) = run.wait()?;
        let (_, outcome) = jq(
            &[
                "-rs",
                r#"[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last | if . == null then "none" elif .type == "RUN_ERROR" then "error \(.code)" else "finished \(.outcome.type // "success")" end"#,
            ],
            &events_of(&frames)?,
        )?;
        sheet.expect(
            "the run ended RUN_FINISHED (success)",
            &outcome,
            "finished success",
        );
    }

    the_cards(&config, sheet, &thread)
}

/// A second run of this database is skipped: its commits are watched by the first job.
fn has_not_run(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== this database has not run the script before");
    let threads = config
        .rpc
        .call("listThreads", &[Arg::Json("limit", "100")])?;
    if !threads.ok() {
        eprintln!("{}", threads.error);
    }
    let (ok, used) = jq(
        &[
            "-r",
            "--arg",
            "agent",
            &config.agent,
            "--arg",
            "a",
            FIRST,
            "--arg",
            "b",
            SECOND,
            r#"[.[] | select(.target.agentId == $agent and (.job.sha == $a or .job.sha == $b))] | length"#,
        ],
        &threads.body,
    )?;
    let used = if !ok || used.is_empty() {
        "0".into()
    } else {
        used
    };
    if used != "0" && config.env.get("CI_E2E_FORCE").as_deref() != Some("1") {
        eprintln!(
            "SKIP  a thread of {} in this database already pushed one of the two commits this script reports on, and a commit belongs to the first job that pushed it.",
            config.agent
        );
        eprintln!(
            "      Reset the stack to run it again: docker compose --profile app down -v && docker compose --profile app up -d --build --wait"
        );
        eprintln!("      (CI_E2E_FORCE=1 runs it anyway; expect the first wait to time out.)");
        return Err(Stop(77).into());
    }
    sheet.ok("no earlier thread pushed those commits");
    Ok(())
}

/// `runAgent` on `thread`, left running for `TIMEOUT * 4` seconds at most.
fn start_run(config: &Config, thread: &str) -> Result<Pending> {
    let (run, message) = (uuid()?, uuid()?);
    let input = jq(
        &[
            "-n",
            "--arg",
            "thread",
            thread,
            "--arg",
            "run",
            &run,
            "--arg",
            "msg",
            &message,
            r#"{
  threadId: $thread, runId: $run, state: {}, tools: [], context: [],
  messages: [{id: $msg, role: "user", content: "red-once fix the login"}], forwardedProps: {}}"#,
        ],
        "",
    )?
    .1;
    config.rpc.start_frames(
        "runAgent",
        &[
            Arg::Text("agentId", &config.agent),
            Arg::Json("body", &input),
        ],
        config.timeout.saturating_mul(4),
    )
}

/// The reports, from the red one to the green one.
fn the_reports(config: &Config, sheet: &mut Sheet, thread: &str) -> Result<()> {
    let attempt_and_state = r#"[.state, .job.attempt] | join(" ")"#;
    sheet.say("== a red report sends the agent back");
    // The rework prompt quotes the report's summary as a finding, and the mock chooses its answer by
    // the keywords in the prompt: the summary keeps `red-once` so the mock's second attempt pushes
    // 2222222.
    sheet.expect(
        "the report is accepted",
        &config.ci(&[
            "--sha",
            FIRST,
            "--conclusion",
            "failure",
            "--branch",
            "agent/red-once",
            "--summary",
            "red-once: tests::login fails: expected 200, got 500",
        ]),
        "HTTP 202",
    );
    config.wait_for(
        sheet,
        thread,
        "attempt 2 pushed commit 2222222 and the thread is verifying again",
        r#"[.state, .job.attempt, .job.sha[0:7]] | join(" ")"#,
        "verifying 2 2222222",
    )?;

    sheet.say("== a report about the old commit changes nothing");
    sheet.expect(
        "the report is accepted",
        &config.ci(&["--sha", FIRST, "--conclusion", "success"]),
        "HTTP 202",
    );
    std::thread::sleep(Duration::from_secs(2));
    sheet.expect(
        "the thread is still verifying",
        &config.thread_of(thread, attempt_and_state)?,
        "verifying 2",
    );

    sheet.say("== a check the gate does not name cannot decide, even for the new commit");
    sheet.expect(
        "the report is accepted",
        &config.ci(&["--sha", SECOND, "--name", "docs", "--conclusion", "skipped"]),
        "HTTP 202",
    );
    std::thread::sleep(Duration::from_secs(2));
    sheet.expect(
        "the thread is still verifying",
        &config.thread_of(thread, attempt_and_state)?,
        "verifying 2",
    );

    sheet.say("== a green report for the new commit ends the job");
    // The delivery id is not signed, so it is not what makes a report one report: the same timestamp
    // and body are, whatever the id says.
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)?
        .as_secs()
        .to_string();
    let green = [
        "--sha",
        SECOND,
        "--conclusion",
        "success",
        "--branch",
        "agent/red-once",
        "--timestamp",
        &at,
        "--url",
        "https://ci.example.com/runs/2",
        "--summary",
        "212 tests passed",
    ];
    sheet.expect("the report is accepted", &config.ci(&green), "HTTP 202");
    let delivery = uuid()?;
    let mut again = green.to_vec();
    again.extend(["--delivery", &delivery]);
    sheet.expect(
        "the same report again, under another delivery id, is accepted too",
        &config.ci(&again),
        "HTTP 202",
    );
    config.wait_for(
        sheet,
        thread,
        "the thread is done at attempt 2 of 3",
        r#"[.state, .job.attempt, .job.maxAttempts] | join(" ")"#,
        "done 2 3",
    )
}

fn the_cards(config: &Config, sheet: &mut Sheet, thread: &str) -> Result<()> {
    sheet.say("== the chat shows every report as a card");
    let events = config.rpc.log_of(thread)?;
    sheet.expect(
        "the vymalo.ci cards, in order: red, the old commit's report, the unnamed check, green",
        &jqr(r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.ci") | "\(.content.shortSha)=\(.content.conclusion)"] | join(",")"#, &events)?,
        "1111111=failure,1111111=success,2222222=skipped,2222222=success",
    );
    sheet.expect(
        "every report has a card of its own: the later report of 1111111 did not replace the red one",
        &jqr(r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.ci") | .messageId] | unique | length"#, &events)?,
        "4",
    );
    sheet.expect(
        "no card replaces another",
        &jqr(r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.ci") | .replace] | unique | join(",")"#, &events)?,
        "false",
    );
    sheet.expect(
        "the card carries the link and the summary",
        &jqr(r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.ci" and .content.shortSha == "2222222" and .content.name == "ci/build")][0].content | [.passed, .url, .summary] | join(" ")"#, &events)?,
        "true https://ci.example.com/runs/2 212 tests passed",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;

    fn env(base: &str) -> Env {
        Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        // No agent is listed and the thread never verifies.
        let base = answering(|_, path| {
            let body = if path.ends_with("getThread") {
                r#"{"state":"queued"}"#
            } else {
                "[]"
            };
            (
                if path.starts_with("/webhooks/") {
                    202
                } else {
                    200
                },
                body.to_string(),
            )
        })?;
        let mut sheet = Sheet::wide();
        assert_eq!(run(&env(&base), &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.starts_with("FAIL  listAgents lists mock-coder-ci"))
        );
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l.contains("still 'queued ' after 1s"))
        );
        Ok(())
    }

    #[test]
    fn a_database_that_ran_it_is_skipped() -> Result<()> {
        let base = answering(|_, _| {
            let used = format!(
                r#"[{{"id":"mock-coder-ci","target":{{"agentId":"mock-coder-ci"}},"job":{{"sha":"{FIRST}"}}}}]"#
            );
            (200, used)
        })?;
        assert_eq!(run(&env(&base), &mut Sheet::wide())?, 77);
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        // The waits alone: the deliveries before them have the fixed limit of `ci-webhook`.
        let silent = silent()?;
        let env = env(&silent);
        let config = Config::of(&env)?;
        let started = Instant::now();
        let waited = config.wait_for(&mut Sheet::wide(), "t", "waits", ".state", "done");
        assert!(waited.is_err());
        assert!(started.elapsed().as_secs() < 4, "{:?}", started.elapsed());
        Ok(())
    }
}
