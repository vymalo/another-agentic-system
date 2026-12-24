//! The usage ledger of the people (ADR 0065, orchestrator/schema/chat.cstack `getMyUsage`): what a
//! person's agents spent in a UTC month is counted per task, priced with the table of
//! dev/orchestrator.yaml when it is read, and outlives the threads that made it.
//!
//! `cargo xtask dev e2e usage-ledger` needs the `app` profile, built (the mock issuer holds the users
//! below): `docker compose --profile app up -d --build --wait`.
//!
//! The agent is `mock-usage` (dev/agents.yaml, dev/wiremock/usage), the one of `dev e2e usage`: every
//! run reports three calls (`c1`, `c2` under a sub-agent step, `c1` again as a replay, `c3`) and, read
//! with `GetTask`, the totals of the task: glm-5.3 3600 in (1000 of them read from a cache), 200 out
//! (20 of them reasoning), glm-5.3-mini 600 in, 40 out, and a measured kubernetes `sandbox` of one
//! shape (250 millicores, 512 MiB, 12 commands, 81 234 ms). The ledger counts a task by its TOTALS, so
//! each run is one task of those numbers, whatever the calls said.
//!
//! The people are users of dev/mock-oidc/users.json that no other scenario uses:
//! `usage-ledger@example.com` runs the two threads and `usage-bystander@example.com` none. The ledger
//! is durable, so a month that is not empty to begin with (a second run on one database) SKIPS the
//! scenario with exit 77: `docker compose --profile app down -v` and up again, or another
//! `LEDGER_EMAIL`, runs it again.
//!
//! **A child round is counted once** (ADR 0072 decision 4, ADR 0065's amendment of 2026-11-18). A
//! third person, `usage-child@example.com`, starts one thread of `mock-sessions`
//! (dev/wiremock/sessions): the parent opens a session of its helper and ENDS while the helper still
//! works; the round, a task of its own in a child thread, reports its tokens after that. The parent's
//! totals already hold them, so the child's own report is logged and not counted. Only the DIFFERENCE
//! of the month is asserted, so this part runs on every run. By hand, from the mock:
//!
//! ```text
//! the parent's totals (get-task-parent.json)  glm-5.3 1000 in, 100 out, 1100; glm-5.3-mini 400 in, 50 out, 450
//! the child's totals  (get-task-round.json)   glm-5.3-mini 400 in, 50 out, 450: the SAME tokens
//! so the month grows by   tasks 1 (one row, the parent's task)
//!   glm-5.3       1000/100/1100, price 1000 * 0.40 + 100 * 1.60 = 560 millionths
//!   glm-5.3-mini  400/50/450, no price (counted twice it would be 800/100/900, and tasks 2)
//!   sandbox       nothing (the mock measures none); total.amount + 560 millionths
//! ```
//!
//! The prices are those of `usage` in dev/orchestrator.yaml (EUR; glm-5.3 input 0.40, cached input
//! 0.10, output 1.60 per million tokens; glm-5.3-mini has NO price on purpose; the sandbox 0.04 per
//! core-hour and 0.005 per GiB-hour). The expected amounts are computed by hand from them: change a
//! price there and change them here.
//!
//! ```text
//! two tasks, so per model the sum of the two TOTALS:
//!   glm-5.3       input 7200 (cached 2000), output 400 (reasoning 40), total 7600
//!     (7200 - 2000) * 0.40 + 2000 * 0.10 + 400 * 1.60 = 2920 millionths = "0.002920"
//!     (counted from the calls, with the replayed c1 twice, the price would be 3 millionths higher a task)
//!   glm-5.3-mini  input 1200, output 80, total 1280, "price": null, named in total.unpriced.models
//!   sandbox       250 millicores and 512 MiB: 24 commands, 162 468 ms
//!     0.045130 h * (0.25 core * 0.04 + 0.5 GiB * 0.005) = 564.125 millionths, rounded once: "0.000564"
//!   total.amount  the sum of the rounded lines: 2920 + 564 = 3484 millionths = "0.003484"
//! and "complete": false, because glm-5.3-mini has no price.
//! ```
//!
//! The checks:
//! * the child round, as above;
//! * getMyUsage, with no month and with the current UTC month named, answers 200 as JSON that is not
//!   cached, and is the whole expected answer; `clients` (ADR 0119) has the one line `unknown`;
//! * another person reads an empty month that is complete, priced with the same table;
//! * a month that is not `YYYY-MM` is 400, and no token is 401;
//! * one of the two threads is deleted, the purge of its files is awaited, and the answer is the same;
//! * the answer holds nothing of the threads: no word of the replies, the message or the title, and no
//!   thread id.
//!
//! It exits 0 when every check passed, 1 when one failed, 77 when it skips and nothing failed, and 2
//! when the stack is not the one it needs. A task is counted in the month of the latest event that
//! changed it, so a run that crosses the end of a UTC month fails with a message that says so.
//!
//! It does not touch the journals of the mocks. Variables (defaults match compose.yaml on one
//! machine): `BASE_URL`, `EDGE_PORT` (8080), `LEDGER_EMAIL`, `CHILD_EMAIL`, `BYSTANDER_EMAIL`,
//! `ORCH_SERVICE` (orchestrator, whose metrics tell that the purge is over; without docker compose the
//! scenario waits 5 s), `TIMEOUT` (120, the seconds to wait for a thread to stop), `RPC_TIMEOUT` (60).

use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::docker::Docker;
use super::rpc::{Arg, Reply, Rpc, auth_header};
use super::scene::{edge, header, show};
use super::{
    Env, Sheet, Stop, finished, head, jq, jq_or, jqr, listed_agents, require_tools, run_message,
    uuid, wait_state,
};

const SECOND: Duration = Duration::from_secs(1);

struct Config {
    ledger: Rpc,
    child: Rpc,
    bystander: Rpc,
    ledger_email: String,
    child_email: String,
    service: String,
    timeout: u64,
    docker: Docker,
    /// How long the title and the description of a thread may take.
    settle: Duration,
}

impl Config {
    fn of(env: &Env, docker: Docker, settle: Duration) -> Result<Self> {
        let ledger_email = env.or("LEDGER_EMAIL", "usage-ledger@example.com");
        let child_email = env.or("CHILD_EMAIL", "usage-child@example.com");
        let bystander_email = env.or("BYSTANDER_EMAIL", "usage-bystander@example.com");
        let base = edge(env);
        let signed = |email: &str| match auth_header(env, email) {
            Ok(auth) => Rpc::new(env, &base, auth),
            Err(why) => {
                eprintln!("{why:#}");
                eprintln!(
                    "no token for {ledger_email}, {bystander_email} or {child_email}: the mock issuer must be built with them (dev/mock-oidc/users.json): docker compose --profile app up -d --build mock-oidc"
                );
                Err(Stop(2).into())
            }
        };
        Ok(Self {
            ledger: signed(&ledger_email)?,
            bystander: signed(&bystander_email)?,
            child: signed(&child_email)?,
            service: env.or("ORCH_SERVICE", "orchestrator"),
            timeout: env.seconds("TIMEOUT", 120)?,
            ledger_email,
            child_email,
            docker,
            settle,
        })
    }

    /// The orchestrator's `thread_purges_pending`, or `none`, read from inside the stack.
    fn purges_pending(&self) -> Result<String> {
        if !self.docker.found() {
            return Ok("none".into());
        }
        let url = format!("http://{}:8080/metrics", self.service);
        let metrics = self
            .docker
            .said(&["compose", "exec", "-T", "edge", "wget", "-qO-", &url])?;
        let pending = metrics
            .lines()
            .find_map(|l| l.strip_prefix("thread_purges_pending "));
        Ok(pending.unwrap_or("none").trim().to_string())
    }
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    run_with(
        env,
        sheet,
        Docker::of(vec!["docker".into()]),
        Duration::from_secs(15),
    )
}

fn run_with(env: &Env, sheet: &mut Sheet, docker: Docker, settle: Duration) -> Result<i32> {
    let body = body(env, sheet, docker, settle);
    finished(sheet, body, "usage ledger e2e")
}

fn body(env: &Env, sheet: &mut Sheet, docker: Docker, settle: Duration) -> Result<()> {
    require_tools(&["curl", "jq"])?;
    let config = Config::of(env, docker, settle)?;
    let month = utc_month()?;
    the_stack(&config, sheet)?;
    the_child_round(&config, sheet, &month)?;
    an_empty_month(&config, sheet, &month)?;

    sheet.say("== two threads of mock-usage, each run to its end");
    let nonce = uuid()?;
    let threads = [uuid()?, uuid()?];
    for thread in &threads {
        let text = format!("summarize the notes ({nonce})");
        a_run(&config, sheet, &config.ledger, "mock-usage", thread, &text)?;
        settled(&config, &config.ledger, thread)?;
    }

    sheet.say(format!("== getMyUsage as {}", config.ledger_email));
    let before = the_month(&config, sheet, "default month", None, &month)?;
    let label = format!("month={month}");
    let named = the_month(&config, sheet, &label, Some(&month), &month)?;
    sheet.expect(
        "the default and the named month are one answer",
        &sorted(&before)?,
        &sorted(&named)?,
    );
    the_others(&config, sheet, &month, &jqr(".prices", &before)?)?;
    let after = after_a_delete(&config, sheet, &month, &threads)?;
    sheet.expect(
        "the answer after the delete is the answer before it, byte for byte once sorted",
        &sorted(&after)?,
        &sorted(&before)?,
    );
    no_leak(sheet, &format!("{before}\n{after}"), &nonce, &threads);

    let end = utc_month()?;
    if end != month {
        sheet.bad(&format!("the run crossed the end of the UTC month ({month}, then {end}): the tasks that finished after midnight are counted in {end} (ADR 0065, build item 2) and the checks above compare a month that moved; run it again"));
    }
    Ok(())
}

/// The current UTC month, `YYYY-MM`.
fn utc_month() -> Result<String> {
    let out = Command::new("date")
        .args(["-u", "+%Y-%m"])
        .output()
        .context("run date")?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn sorted(json: &str) -> Result<String> {
    Ok(jq(&["-cS", "."], json)?.1)
}

/// getMyUsage as `person`, with the `null` members the answer has, and its headers.
fn usage(person: &Rpc, month: Option<&str>) -> Result<(Reply, String)> {
    let args: Vec<Arg> = month.map(|m| Arg::Text("month", m)).into_iter().collect();
    person.call_with_headers("getMyUsage", &args, true)
}

fn the_stack(config: &Config, sheet: &mut Sheet) -> Result<()> {
    let agents = listed_agents(&config.ledger)?;
    for agent in ["mock-usage", "mock-sessions"] {
        if !agents.split(' ').any(|a| a == agent) {
            let listed = if agents.is_empty() { "none" } else { &agents };
            eprintln!(
                "the agent '{agent}' is not listed by listAgents (it lists: {listed}): is this the app profile of compose.yaml, with dev/agents.yaml?"
            );
            return Err(Stop(2).into());
        }
        sheet.ok(&format!("listAgents lists {agent}"));
    }
    let (reply, _) = usage(&config.ledger, None)?;
    if reply.status != "200" {
        eprintln!(
            "getMyUsage answered {} (not 200): is the orchestrator a build with the usage ledger, ADR 0065? {}",
            reply.status,
            head(&reply.body, 200)
        );
        return Err(Stop(2).into());
    }
    let currency = jqr(".currency", &reply.body)?;
    if currency != "EUR" {
        eprintln!(
            "the orchestrator has no price table (getMyUsage says currency '{currency}'): the `usage` block of dev/orchestrator.yaml is read at start, so restart it: docker compose --profile app up -d --force-recreate orchestrator"
        );
        return Err(Stop(2).into());
    }
    Ok(())
}

/// One run on a new thread, which ends done.
fn a_run(
    config: &Config,
    sheet: &mut Sheet,
    person: &Rpc,
    agent: &str,
    thread: &str,
    text: &str,
) -> Result<()> {
    let (code, _) = run_message(person, agent, thread, text, "{}", config.timeout)?;
    sheet.expect(
        &format!("runAgent {agent} answers 200 ({thread})"),
        &code,
        "200",
    );
    let name = if agent == "mock-sessions" {
        "the parent thread ends done".to_string()
    } else {
        format!("the thread {thread} ends done")
    };
    let state = wait_state(person, thread, SECOND * 2, config.timeout)?;
    sheet.expect(&name, &state, "done");
    Ok(())
}

/// The stack's title and description models write after the job (events of their own): waits for both,
/// so that a delete does not race a late reply. A stack without them goes on.
fn settled(config: &Config, person: &Rpc, thread: &str) -> Result<()> {
    let deadline = Instant::now() + config.settle;
    loop {
        let written = jqr(
            r#"[.events[] | select(.kind == "thread_titled" or .kind == "thread_described") | .kind] | unique | length"#,
            &person.export(thread)?.body,
        )?;
        if written == "2" || Instant::now() >= deadline {
            return Ok(());
        }
        std::thread::sleep(SECOND);
    }
}

/// A difference of the month, so it is before the skip and runs on a database an earlier run used.
fn the_child_round(config: &Config, sheet: &mut Sheet, month: &str) -> Result<()> {
    sheet.say(format!(
        "== a child round that outlives its parent's task is counted once in the month of {}",
        config.child_email
    ));
    let person = &config.child;
    let before = the_child_month(config, sheet, month)?;
    let parent = uuid()?;
    let text = format!("plan the migration ({})", uuid()?);
    a_run(config, sheet, person, "mock-sessions", &parent, &text)?;
    settled(config, person, &parent)?;
    // The helper works on after the parent ended: the month is read only once its round has closed the
    // session and ended the child, so that a second count, were there one, is in the ledger by then.
    let deadline = Instant::now() + Duration::from_secs(config.timeout);
    let export = loop {
        let export = person.export_or(&parent, r#"{"events":[]}"#)?;
        let closed = jq_or(
            r#"[.events[] | select(.kind == "child_session_closed")] | length"#,
            &export,
            "0",
        )?;
        if closed.parse::<u64>().unwrap_or(0) >= 1 || Instant::now() >= deadline {
            break export;
        }
        std::thread::sleep(SECOND);
    };
    sheet.expect(
        "the round outlived the parent's task: the parent's own completed comes before the round's report and the close",
        &jqr(
            r#"[.events[] | select(.kind == "child_session_reported" or .kind == "child_session_closed" or (.kind == "agent_status" and .data.status == "completed"))
     | if .kind == "agent_status" then "completed" else .kind end] | join(",")"#,
            &export,
        )?,
        "completed,child_session_reported,child_session_closed",
    );
    let child = jqr(
        r#"[.events[] | select(.kind == "child_session_opened") | .data.thread] | first // """#,
        &export,
    )?;
    if child.is_empty() {
        sheet.bad("the parent names no child thread");
    } else {
        let state = wait_state(person, &child, SECOND * 2, config.timeout)?;
        sheet.expect("the child thread ends done", &state, "done");
        sheet.expect(
            "the child's report did arrive: its log holds the round's own totals, the helper's tokens again",
            &jqr(
                r#"[.events[] | select(.kind == "model_usage_total") | .data.totals[] | "\(.model):\(.inputTokens)/\(.outputTokens)/\(.totalTokens)"] | join(" ")"#,
                &person.export_or(&child, r#"{"events":[]}"#)?,
            )?,
            "glm-5.3-mini:400/50/450",
        );
    }
    let after = the_child_month(config, sheet, month)?;
    the_difference(sheet, &before, &after)
}

/// The child user's month; the scenario stops when the answer is not a month.
fn the_child_month(config: &Config, sheet: &mut Sheet, month: &str) -> Result<String> {
    let (reply, _) = usage(&config.child, Some(month))?;
    if reply.status != "200" {
        sheet.bad(&format!(
            "getMyUsage as {} answered {}",
            config.child_email, reply.status
        ));
        return Err(Stop(1).into());
    }
    Ok(reply.body)
}

fn the_difference(sheet: &mut Sheet, before: &str, after: &str) -> Result<()> {
    // `program` of the month after less `program` of the month before.
    let delta = |program: &str| {
        show(
            "null",
            &[Arg::Json("a", after), Arg::Json("b", before)],
            &format!("($a | {program}) - ($b | {program})"),
        )
    };
    let tokens = |model: &str| -> Result<String> {
        let grown: Vec<String> = ["inputTokens", "outputTokens", "totalTokens"]
            .iter()
            .map(|count| {
                delta(&format!(
                    r#"([.models[] | select(.model == "{model}") | .{count}] | add // 0)"#
                ))
            })
            .collect::<Result<_>>()?;
        Ok(grown.join("/"))
    };
    let millionths = |price: &str| {
        delta(&format!(
            "([{price} | select(. != null) | tonumber * 1000000 | round] | add // 0)"
        ))
    };
    let tasks = delta(".tasks")?;
    let (large, small) = (tokens("glm-5.3")?, tokens("glm-5.3-mini")?);
    sheet.expect(
        "child round: the month grew by one task, the parent's: one row, none for the child's",
        &tasks,
        "1",
    );
    sheet.expect(
        "child round: glm-5.3 grew by the parent's own call, 1000/100/1100",
        &large,
        "1000/100/1100",
    );
    sheet.expect(
        "child round: glm-5.3-mini grew by the helper's tokens ONCE, 400/50/450 (twice would be 800/100/900)",
        &small,
        "400/50/450",
    );
    let others = delta(
        r#"([.models[] | select(.model != "glm-5.3" and .model != "glm-5.3-mini") | .totalTokens] | add // 0)"#,
    )?;
    let commands = delta("([.sandbox[] | .commands] | add // 0)")?;
    sheet.expect(
        "child round: no other model grew, and no sandbox line",
        &format!("{others} {commands}"),
        "0 0",
    );
    let priced = millionths(r#".models[] | select(.model == "glm-5.3") | .price"#)?;
    let total = millionths(".total.amount")?;
    sheet.expect(
        "child round: glm-5.3 is priced 560 millionths more, and total.amount 560 millionths more",
        &format!("{priced} {total}"),
        "560 560",
    );
    sheet.say(format!(
        "     the difference: tasks {tasks}, glm-5.3 {large}, glm-5.3-mini {small}"
    ));
    Ok(())
}

fn an_empty_month(config: &Config, sheet: &mut Sheet, month: &str) -> Result<()> {
    let tasks = jqr(".tasks", &usage(&config.ledger, None)?.0.body)?;
    let email = &config.ledger_email;
    if tasks == "0" {
        sheet.ok(&format!(
            "the month of {email} is empty to begin with ({month})"
        ));
        return Ok(());
    }
    // A failure of the child round is not hidden by the skip.
    if sheet.failed {
        return super::scene::stop(1, "usage ledger e2e FAILED");
    }
    sheet.say(format!(
        "SKIP  {email} already has {tasks} task(s) in {month}: an earlier run on this database"
    ));
    sheet.say("      the scenario counts exactly its own two tasks; recreate the stack (docker compose --profile app down -v, then up) or set LEDGER_EMAIL");
    Err(Stop(77).into())
}

/// The whole answer. Amounts are strings with six decimals; `prices` is masked (its value is checked
/// on its own). See the arithmetic in the module's description.
const EXPECTED: &str = r#"{
  "month": $m,
  "currency": "EUR",
  "prices": "PRICES",
  "tasks": 2,
  "models": [
    {"provider": "openai", "model": "glm-5.3", "inputTokens": 7200, "outputTokens": 400, "totalTokens": 7600,
     "reasoningTokens": 40, "cachedInputTokens": 2000, "price": "0.002920"},
    {"provider": "openai", "model": "glm-5.3-mini", "inputTokens": 1200, "outputTokens": 80, "totalTokens": 1280, "price": null}
  ],
  "sandbox": [
    {"environment": "kubernetes", "cpuMillis": 250, "memoryBytes": 536870912, "commands": 24, "milliseconds": 162468, "price": "0.000564"}
  ],
  "unmeasured": [],
  "clients": [
    {"client": "unknown", "tasks": 2, "inputTokens": 8400, "outputTokens": 480, "totalTokens": 8880,
     "reasoningTokens": 40, "cachedInputTokens": 2000}
  ],
  "total": {
    "amount": "0.003484", "currency": "EUR", "complete": false,
    "unpriced": {"models": [{"provider": "openai", "model": "glm-5.3-mini"}], "sandbox": 0, "unmeasured": 0}
  }
}"#;

/// getMyUsage as the ledger user, naming `asked` or no month, is the whole expected answer.
fn the_month(
    config: &Config,
    sheet: &mut Sheet,
    label: &str,
    asked: Option<&str>,
    month: &str,
) -> Result<String> {
    let (reply, headers) = usage(&config.ledger, asked)?;
    let body = reply.body;
    let mut expect = |name: &str, got: &str, want: &str| {
        sheet.expect(&format!("{label}: {name}"), got, want);
    };
    expect("200", &reply.status, "200");
    // Every answer of the signed-in schema is `Cache-Control: private, no-store`.
    let kind = header(&headers, "content-type");
    let kind = if kind.starts_with("application/json") {
        "json"
    } else {
        kind
    };
    expect(
        "JSON, and not cached",
        &format!("{kind} {}", header(&headers, "cache-control")),
        "json private, no-store",
    );
    expect(
        "the prices id is sha256: and sixteen hex digits",
        &jqr(r#".prices | test("^sha256:[0-9a-f]{16}$")"#, &body)?,
        "true",
    );
    let (got, want) = (compared(&body)?, expected(month)?);
    if got == want {
        sheet.ok(&format!("{label}: the whole answer is the expected one (per model the sum of the two totals, priced, the sandbox priced, the total incomplete)"));
    } else {
        sheet.bad(&format!("{label}: the answer is not the expected one"));
        for line in differing(&want, &got) {
            sheet.say(format!("     {line}"));
        }
    }
    let mut expect = |name: &str, got: &str, want: &str| {
        sheet.expect(&format!("{label}: {name}"), got, want);
    };
    expect("tasks", &jqr(".tasks", &body)?, "2");
    expect(
        "complete is false and names glm-5.3-mini",
        &jqr(
            r#"[.total.complete, (.total.unpriced.models | map(.model) | join(","))] | join(" ")"#,
            &body,
        )?,
        "false glm-5.3-mini",
    );
    expect(
        "glm-5.3-mini has price null, not a price of zero",
        &jqr(
            r#"[.models[] | select(.model == "glm-5.3-mini") | .price] | map(tostring) | join(",")"#,
            &body,
        )?,
        "null",
    );
    expect(
        "total.amount is the sum of the priced lines",
        &jqr(
            "[.models[], .sandbox[] | .price | select(. != null) | tonumber * 1000000 | round] | add | tostring",
            &body,
        )?,
        "3484",
    );
    Ok(body)
}

fn expected(month: &str) -> Result<String> {
    Ok(jq(&["-nS", "--arg", "m", month, EXPECTED], "")?.1)
}

/// The answer writes every absent optional as `null`; the expected one keeps only the `null` that
/// means something, a model with no price.
fn compared(body: &str) -> Result<String> {
    let (read, got) = jq(
        &[
            "-S",
            r#".prices = "PRICES" | walk(if type == "object" then with_entries(select(.value != null or .key == "price")) else . end)"#,
        ],
        body,
    )?;
    Ok(if read { got } else { "null".into() })
}

/// The lines only one of the two has, as `diff` marks them.
fn differing(want: &str, got: &str) -> Vec<String> {
    let only = |mark: &str, of: &str, than: &str| -> Vec<String> {
        of.lines()
            .filter(|line| !than.lines().any(|other| other == *line))
            .map(|line| format!("{mark} {line}"))
            .collect()
    };
    [only("<", want, got), only(">", got, want)].concat()
}

fn the_others(config: &Config, sheet: &mut Sheet, month: &str, prices: &str) -> Result<()> {
    sheet.say("== another person has nothing, and cannot ask for the first one's");
    let (reply, _) = usage(&config.bystander, None)?;
    sheet.expect("the bystander: 200", &reply.status, "200");
    // getMyUsage takes `month` and nothing else: nobody can ask for another person's usage.
    let empty = jq(
        &[
            "-cnS",
            "--arg",
            "m",
            month,
            "--arg",
            "p",
            prices,
            r#"{month: $m, currency: "EUR", prices: $p, tasks: 0, models: [], sandbox: [], unmeasured: [], clients: [],
     total: {amount: "0.000000", currency: "EUR", complete: true, unpriced: {models: [], sandbox: 0, unmeasured: 0}}}"#,
        ],
        "",
    )?
    .1;
    sheet.expect(
        "the bystander: an empty month that is complete, in the same currency and priced with the same table",
        &sorted(&reply.body)?,
        &empty,
    );

    sheet.say("== a month that is not one, and no token");
    for wrong in ["2026-13", "2026-00", "garbage", "2026-1", ""] {
        let (reply, _) = usage(&config.ledger, Some(wrong))?;
        sheet.expect(&format!("month={wrong} is 400"), &reply.status, "400");
    }
    let (reply, _) = usage(&config.ledger.sending(""), None)?;
    sheet.expect("no token is 401", &reply.status, "401");
    Ok(())
}

/// The ledger outlives the thread: the default month after the delete of the first one.
fn after_a_delete(
    config: &Config,
    sheet: &mut Sheet,
    month: &str,
    threads: &[String; 2],
) -> Result<String> {
    sheet.say("== one thread is deleted; the ledger keeps what it made");
    let [first, second] = threads;
    let status = |procedure: &str, thread: &str| {
        config
            .ledger
            .status(procedure, &[Arg::Text("threadId", thread)])
    };
    sheet.expect(
        &format!("the thread {first} still reads before"),
        &status("getThread", first)?,
        "200",
    );
    sheet.expect(
        "deleteThread is 200 (204 on the route)",
        &status("deleteThread", first)?,
        "200",
    );
    sheet.expect("the thread is a 404", &status("getThread", first)?, "404");
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut pending = config.purges_pending()?;
    if pending == "none" {
        std::thread::sleep(SECOND * 5);
        sheet.ok("the purge was not asked about (no docker compose here): waited 5 s");
    } else {
        while pending != "0" && Instant::now() < deadline {
            std::thread::sleep(SECOND);
            pending = config.purges_pending()?;
        }
        sheet.expect(
            "nothing is left to purge (thread_purges_pending)",
            &pending,
            "0",
        );
    }
    sheet.expect(
        "the other thread is untouched",
        &status("getThread", second)?,
        "200",
    );
    let after = the_month(
        config,
        sheet,
        "after the delete, default month",
        None,
        month,
    )?;
    let label = format!("after the delete, month={month}");
    the_month(config, sheet, &label, Some(month), month)?;
    Ok(after)
}

fn no_leak(sheet: &mut Sheet, answers: &str, nonce: &str, threads: &[String; 2]) {
    sheet.say("== the answer holds nothing of the threads");
    let answers = answers.to_lowercase();
    let words = [
        "Summary: three calls",
        "Reading the notes",
        "summarize the notes",
        nonce,
        "Mock thread",
        &threads[0],
        &threads[1],
        "task-",
    ];
    let mut leaked = false;
    for word in words {
        if answers.contains(&word.to_lowercase()) {
            sheet.bad(&format!("the answer holds '{word}'"));
            leaked = true;
        }
    }
    if !leaked {
        sheet.ok("no word of the replies, of the message, of the title, no thread id and no task id in the answers");
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run_with(&env, sheet, Docker::of(vec!["true".into()]), Duration::ZERO)
    }

    /// A stack that lists the agents and answers getMyUsage with `usage`, and `{}` to the rest.
    fn stack(usage: &'static str) -> Result<String> {
        answering(move |_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"mock-usage"},{"id":"mock-sessions"}]"#
            } else if path.ends_with("getMyUsage") {
                usage
            } else {
                "{}"
            };
            (200, body.into())
        })
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = stack(
            r#"{"currency":"EUR","tasks":0,"models":[],"sandbox":[],"total":{"amount":"0"}}"#,
        )?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        let bad = sheet.lines.iter().any(|l| l.contains("answer is not the"));
        assert!(bad, "{:?}", sheet.lines);
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_ends_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
        Ok(())
    }

    #[test]
    fn a_month_that_is_not_empty_does_not_hide_a_failed_child_round() -> Result<()> {
        let config = |base: &str| {
            let env = Env::of(&[("BASE_URL", base), ("AUTH_BEARER", "t")]);
            Config::of(&env, Docker::of(vec!["true".into()]), Duration::ZERO)
        };
        let base = stack(r#"{"tasks":2}"#)?;
        let mut sheet = Sheet::new();
        let skipped = an_empty_month(&config(&base)?, &mut sheet, "2026-11");
        assert_eq!(super::super::code(skipped, &sheet)?, 77);
        sheet.bad("the child round");
        let failed = an_empty_month(&config(&base)?, &mut sheet, "2026-11");
        assert_eq!(super::super::code(failed, &sheet)?, 1);
        Ok(())
    }

    #[test]
    fn the_expected_month_is_compared_without_its_empty_members() -> Result<()> {
        let mut answer = expected("2026-11")?;
        answer = jq(
            &[r#".prices = "sha256:1" | .models[1].reasoningTokens = null"#],
            &answer,
        )?
        .1;
        assert_eq!(compared(&answer)?, expected("2026-11")?);
        assert_eq!(compared("no json")?, "null");
        assert_eq!(differing("a\nb", "a\nc"), ["< b", "> c"]);
        Ok(())
    }
}
