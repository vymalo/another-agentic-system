//! The split roles (ADR 0015): a control plane and two workers over one Postgres. The worker that
//! holds a delegation is killed with SIGKILL, and the other one finishes it.
//!
//! ```sh
//! ORCHESTRATOR_ROLE=control-plane docker compose --profile app --profile split up -d --build --wait
//! cargo xtask dev e2e split
//! ```
//!
//! The `orchestrator` service must be the control plane (`ORCHESTRATOR_ROLE=control-plane`, see
//! compose.yaml): as `all` it would deliver the task itself, and there would be no worker to kill.
//! The checks:
//! * GET /metrics answers on the control plane and on both workers, with the outbox gauge;
//! * a thread for the mock agent with the keyword `slow` (an 8 s answer, dev/README.md) reaches
//!   `working`, and its delegate row is held by orchestrator-worker-1 or -2 (`lease_owner`);
//! * that worker is killed mid-task, and the thread still ends `done` on the other one, which takes
//!   the row over when the 5 s lease lapses;
//! * the delegate row was claimed twice (attempts = 2) and ended `delivered`;
//! * the thread's frames hold exactly one run of the agent that ends RUN_FINISHED (success) and no
//!   RUN_ERROR: the task finished once, not once per worker;
//! * the control plane's /metrics then reports no due and no leased row;
//! * live text across the processes (ADR 0027): a thread with the keyword `stream` (six chunks over
//!   about 6 s) is held by the surviving worker, and a viewer of the control plane reads the reply
//!   grow: at least three live deltas before the log's message completes it, the deltas joined by
//!   offset are the final text, the message starts once, a viewer that reconnects mid-stream reads it
//!   once too, and the export holds one `agent_message` with that id and none that is not final.
//!
//! The killed worker is started again when the scenario ends, whatever the result; an interrupted run
//! leaves it down, as the script did.
//!
//! Variables (defaults match compose.yaml on one machine): `BASE_URL`, `EDGE_PORT` (8080),
//! `AUTH_EMAIL` (dev@example.com), `AGENT_ID` (mock-coder), `COMPOSE_PROFILES` (app,split, so that
//! `docker compose` can address the workers), `TIMEOUT` (120, the seconds to wait for each step),
//! `RPC_TIMEOUT` (60).

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::rpc::{Arg, Reply, Rpc, frames_code};
use super::scene::{events, give_up, person, show, show_or, state, verdict};
use super::{Env, Sheet, head, jq, jq_or, jqr, message_input, uuid};

const SECOND: Duration = Duration::from_secs(1);
const WORKERS: [&str; 2] = ["orchestrator-worker-1", "orchestrator-worker-2"];

/// The times of the waits `TIMEOUT` does not set.
#[derive(Clone, Copy)]
struct Waits {
    /// For a process to serve /metrics.
    metrics: u64,
    /// For the outbox to say what it should, and for the second thread to exist.
    settled: u64,
}

struct Config {
    rpc: Rpc,
    agent: String,
    timeout: u64,
    /// The command that is `docker`.
    docker: Vec<String>,
    root: PathBuf,
    profiles: String,
    waits: Waits,
}

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let waits = Waits {
        metrics: 60,
        settled: 30,
    };
    run_with(env, root, sheet, vec!["docker".into()], waits)
}

fn run_with(
    env: &Env,
    root: &Path,
    sheet: &mut Sheet,
    docker: Vec<String>,
    waits: Waits,
) -> Result<i32> {
    let config = Config {
        rpc: person(env, &env.or("AUTH_EMAIL", "dev@example.com"))?,
        agent: env.or("AGENT_ID", "mock-coder"),
        timeout: env.seconds("TIMEOUT", 120)?,
        docker,
        root: root.to_path_buf(),
        profiles: env.or("COMPOSE_PROFILES", "app,split"),
        waits,
    };
    let body = body(&config, sheet);
    verdict(sheet, body, "split e2e")
}

impl Config {
    /// `docker compose <args>` in the repository, with the workers' profile.
    fn compose(&self, args: &[&str]) -> Result<Output> {
        Command::new(&self.docker[0])
            .args(&self.docker[1..])
            .arg("compose")
            .args(args)
            .current_dir(&self.root)
            .env("COMPOSE_PROFILES", &self.profiles)
            .stdin(Stdio::null())
            .output()
            .context("run docker compose")
    }

    /// The /metrics text of a service, read from inside the compose network, and what went wrong.
    fn metrics(&self, service: &str) -> Result<(String, String)> {
        let url = format!("http://{service}:8080/metrics");
        let out = self.compose(&["exec", "-T", "edge", "wget", "-qO-", &url])?;
        Ok((text(&out.stdout), text(&out.stderr)))
    }

    /// The value of `orch_outbox_rows{state="..."}` on the control plane, empty if unreadable.
    fn gauge(&self, state: &str) -> Result<String> {
        let sample = format!("orch_outbox_rows{{state=\"{state}\"}} ");
        let (metrics, _) = self.metrics("orchestrator")?;
        let values: Vec<&str> = metrics
            .lines()
            .filter_map(|l| l.strip_prefix(&sample))
            .collect();
        Ok(values.join("\n"))
    }

    /// One unaligned, tuples-only result, and what went wrong.
    fn sql(&self, query: &str) -> Result<(String, String)> {
        let out = self.compose(&[
            "exec", "-T", "postgres", "psql", "-U", "postgres", "-d", "orch", "-Atc", query,
        ])?;
        Ok((text(&out.stdout), text(&out.stderr)))
    }

    /// Asks for the thread's state every second until it is one of `wanted`, or `TIMEOUT`.
    fn reaches(&self, thread: &str, wanted: &[&str]) -> Result<String> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        loop {
            let now = state(&self.rpc, thread)?;
            if wanted.contains(&now.as_str()) || Instant::now() >= deadline {
                return Ok(now);
            }
            std::thread::sleep(SECOND);
        }
    }

    /// `connectThread` as a viewer: its events, an empty list when it failed.
    fn viewer(&self, thread: &str, more: &[Arg], seconds: u64) -> Result<String> {
        let mut args = vec![Arg::Text("threadId", thread), Arg::Text("mode", "run")];
        args.extend_from_slice(more);
        let reply = self.rpc.frames("connectThread", &args, Some(seconds))?;
        if reply.ok() {
            events(&reply.body)
        } else {
            Ok("[]".into())
        }
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_end_matches('\n')
        .to_string()
}

fn or<'a>(text: &'a str, nothing: &'a str) -> &'a str {
    if text.is_empty() { nothing } else { text }
}

/// Starts the killed worker again when the scenario ends.
struct Killed<'a> {
    config: &'a Config,
    worker: String,
}

impl Drop for Killed<'_> {
    fn drop(&mut self) {
        println!("starting {} again", self.worker);
        let up = self
            .config
            .compose(&["up", "-d", "--no-build", "--wait", &self.worker]);
        if !up.is_ok_and(|o| o.status.success()) {
            println!("could not start {} again", self.worker);
        }
    }
}

fn body(config: &Config, sheet: &mut Sheet) -> Result<()> {
    every_process_serves_metrics(config, sheet)?;

    // The keyword `slow` makes the mock agent answer over 8 s, so the task is still running when its
    // worker dies. The run's stream outlives the kill, so it is read from the background.
    let thread = uuid()?;
    sheet.say(format!("thread {thread}"));
    let input = message_input(&thread, "a slow task for the split roles", "{}")?;
    let mut run = Some(config.rpc.start_frames(
        "runAgent",
        &[
            Arg::Text("agentId", &config.agent),
            Arg::Json("body", &input),
        ],
        config.timeout * 3,
    )?);
    let now = config.reaches(
        &thread,
        &["working", "done", "failed", "blocked", "cancelled"],
    )?;
    if now != "working" {
        let over = match run.as_mut() {
            Some(pending) => !pending.running()?,
            None => false,
        };
        let answered: Option<Reply> = if over {
            run.take().map(|p| p.frames()).transpose()?
        } else {
            None
        };
        let (code, error, frames) = answered.map_or_else(Default::default, |reply| {
            (frames_code(&reply), reply.error, reply.body)
        });
        let what = format!(
            "the thread is '{}', want working (a worker must be delivering; done already means the task was not slow; run answered HTTP {code}: {} {})",
            or(&now, "unknown"),
            head(&error, 300),
            head(&frames, 300)
        );
        return give_up(sheet, &what);
    }
    sheet.ok("the thread is working");

    let killed = kill_its_worker(config, sheet, &thread)?;
    the_other_worker(config, sheet, &thread, &killed.worker)?;
    the_queue(config, sheet)?;
    drop(run);
    live_text(config, sheet)
}

/// `up --wait` returns once the containers run, which is before a process has migrated and bound its
/// port (these services have no healthcheck: the image has no shell), so each one gets some time.
fn every_process_serves_metrics(config: &Config, sheet: &mut Sheet) -> Result<()> {
    for service in ["orchestrator", WORKERS[0], WORKERS[1]] {
        let deadline = Instant::now() + Duration::from_secs(config.waits.metrics);
        loop {
            let (metrics, error) = config.metrics(service)?;
            if metrics
                .lines()
                .any(|l| l == "# TYPE orch_outbox_rows gauge")
            {
                sheet.ok(&format!("{service} serves /metrics"));
                break;
            }
            if Instant::now() >= deadline {
                sheet.bad(&format!(
                    "{service} does not serve /metrics: {} {}",
                    head(&error, 300),
                    head(&metrics, 200)
                ));
                break;
            }
            std::thread::sleep(SECOND * 2);
        }
    }
    if sheet.failed {
        sheet.say("is the split profile up? docker compose --profile app --profile split ps");
        return Err(super::scene::Judged.into());
    }
    Ok(())
}

fn kill_its_worker<'a>(config: &'a Config, sheet: &mut Sheet, thread: &str) -> Result<Killed<'a>> {
    let (owner, error) = config.sql(&format!(
        "SELECT lease_owner FROM outbox WHERE thread_id = '{thread}' AND kind = 'delegate' AND status = 'inflight'"
    ))?;
    if !WORKERS.contains(&owner.as_str()) {
        let what = format!(
            "the delegation is held by '{}' ({}), want orchestrator-worker-1 or -2: was the stack started with ORCHESTRATOR_ROLE=control-plane?",
            or(&owner, "nobody"),
            head(&error, 200)
        );
        return give_up(sheet, &what);
    }
    sheet.ok(&format!("the delegation is held by {owner}"));
    let killed = Killed {
        config,
        worker: owner.clone(),
    };
    let out = config.compose(&["kill", "-s", "SIGKILL", &owner])?;
    if !out.status.success() {
        let what = format!("cannot kill {owner}: {}", head(&text(&out.stderr), 300));
        return give_up(sheet, &what);
    }
    sheet.ok(&format!("{owner} killed with SIGKILL"));
    Ok(killed)
}

fn the_other_worker(config: &Config, sheet: &mut Sheet, thread: &str, owner: &str) -> Result<()> {
    let ended = config.reaches(thread, &["done", "failed", "blocked", "cancelled"])?;
    let frames = config.rpc.log_of(thread)?;
    if ended == "done" {
        sheet.ok(&format!("the thread ended done after {owner} died"));
    } else {
        sheet.bad(&format!(
            "the thread did not end done (state: '{}' after at most {}s)",
            or(&ended, "unknown"),
            config.timeout
        ));
        let lines = jqr(
            r#".[] | "     \(.type) \(.snapshot.thread.state // .content.status // .outcome.type // .message // "")""#,
            &frames,
        )?;
        for line in lines.lines().take(20) {
            sheet.say(line);
        }
    }

    // The thread is done as soon as the last update is committed; the row is closed a moment later.
    let deadline = Instant::now() + Duration::from_secs(config.waits.settled);
    let row = loop {
        let (row, _) = config.sql(&format!(
            "SELECT concat(attempts, '/', status) FROM outbox WHERE thread_id = '{thread}' AND kind = 'delegate'"
        ))?;
        if row.ends_with("/delivered") || Instant::now() >= deadline {
            break row;
        }
        std::thread::sleep(SECOND);
    };
    sheet.check(
        row == "2/delivered",
        "the delegate row was claimed twice and ended delivered",
        &format!(
            "the delegate row is '{}' (attempts/status), want 2/delivered",
            or(&row, "missing")
        ),
    );
    the_events(sheet, &frames)
}

/// The frames are cut into runs at each RUN_STARTED, and the agent's work is the run that carries its
/// text. Everything else is a producer-initiated run of its own, which the projection opens for any
/// event that arrives while none is open (projector.rs `ensure_run`): the title and the rename, the
/// suggestions card (ADR 0035), and, since the row was claimed twice, the redelivery's late
/// `agent_status`. What the check exists for is a second answer, which is a second run with text.
const AGENT_RUNS: &str = r#"def runs: reduce .[] as $f ([]; if $f.type == "RUN_STARTED" then . + [[$f]] elif length == 0 then . else .[length - 1] += [$f] end);
  def answers: any(.[]; .type == "TEXT_MESSAGE_START");
  [runs[] | select(answers)]"#;

fn the_events(sheet: &mut Sheet, frames: &str) -> Result<()> {
    let done = jq_or(
        &format!(
            r#"{AGENT_RUNS} | [.[] | select(.[-1].type == "RUN_FINISHED" and (.[-1].outcome.type // "success") == "success")] | length"#
        ),
        frames,
        "?",
    )?;
    let total = jq_or(&format!("{AGENT_RUNS} | length"), frames, "?")?;
    let count = |kind: &str| {
        show_or(
            frames,
            &[Arg::Text("t", kind)],
            "[.[] | select(.type == $t)] | length",
            "?",
        )
    };
    let errors = count("RUN_ERROR")?;
    let kinds = jq(&["-c", "[.[] | .type]"], frames)?.1;
    sheet.check(
        done == "1" && total == "1" && errors == "0",
        "exactly one run of the agent, ended RUN_FINISHED (success), and no RUN_ERROR",
        &format!("{done} of {total} runs of the agent ended RUN_FINISHED (success) and {errors} RUN_ERROR frames, want exactly 1 of 1 and 0 ({kinds})"),
    );
    // The late status run is excused above; the agent answering twice is not.
    let texts = count("TEXT_MESSAGE_START")?;
    sheet.check(
        texts == "2",
        "the agent's two text messages (its answer and the delegate's) arrived once each",
        &format!("{texts} text messages in the stream, want 2 (the agent's answer and the delegate's reply)"),
    );
    Ok(())
}

/// The queue is empty again.
fn the_queue(config: &Config, sheet: &mut Sheet) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(config.waits.settled);
    let (due, leased) = loop {
        let rows = (config.gauge("due")?, config.gauge("leased")?);
        if (rows.0 == "0" && rows.1 == "0") || Instant::now() >= deadline {
            break rows;
        }
        std::thread::sleep(SECOND);
    };
    sheet.check(
        due == "0" && leased == "0",
        "the control plane's /metrics reports no due and no leased row",
        &format!(
            "the control plane's /metrics reports due='{}' leased='{}', want 0 and 0",
            or(&due, "?"),
            or(&leased, "?")
        ),
    );
    Ok(())
}

const WHOLE_REPLY: &str = "Streaming a reply, word by word, so the chat can show it grow.";

/// The reply as a client puts it together: a live delta continues from its offset (UTF-16 code units
/// on the wire; the mock's text is ASCII, so jq's string positions).
const JOINED: &str = r#"reduce (.[] | select(.type == "TEXT_MESSAGE_CONTENT" and .messageId == $id)) as $c ("";
  (if $c.metadata["vymalo.live"].offset != null then .[0:$c.metadata["vymalo.live"].offset] else . end) + $c.delta)"#;

/// The keyword `stream` makes the mock agent send a reply as six chunks over about 6 s. The worker
/// that holds the agent's stream publishes each piece on Postgres (`NOTIFY orch_live`, ADR 0027); the
/// control plane, another process, shows the words growing on a viewer's connect stream.
fn live_text(config: &Config, sheet: &mut Sheet) -> Result<()> {
    let thread = uuid()?;
    sheet.say(format!("thread {thread} (live text)"));
    let input = message_input(&thread, "stream a reply across the processes", "{}")?;
    let _run = config.rpc.start_frames(
        "runAgent",
        &[
            Arg::Text("agentId", &config.agent),
            Arg::Json("body", &input),
        ],
        config.timeout * 2,
    )?;
    // The viewer connects as soon as the thread exists, which is before the reply starts.
    let deadline = Instant::now() + Duration::from_secs(config.waits.settled);
    while !config
        .rpc
        .call("getThread", &[Arg::Text("threadId", &thread)])?
        .ok()
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(200));
    }
    // A second viewer reconnects mid-stream with the id of a log event it holds (2: the agent's
    // `working`): it is told the text so far by the sender's refresh, then the log's message.
    let (live, late) = std::thread::scope(|scope| -> Result<(String, String)> {
        let late = scope.spawn(|| {
            std::thread::sleep(SECOND * 2);
            config.viewer(&thread, &[Arg::Json("lastEventId", "2")], config.timeout)
        });
        let live = config.viewer(&thread, &[], config.timeout)?;
        let late = late
            .join()
            .map_err(|_| anyhow::anyhow!("the second viewer panicked"))??;
        Ok((live, late))
    })?;
    let reply = jqr(
        r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .metadata["vymalo.live"] != null) | .messageId] | first // empty"#,
        &live,
    )?;
    sheet.check(
        !reply.is_empty(),
        &format!("the control plane's connect stream opened a live message ({reply})"),
        &format!(
            "no live message on the control plane's connect stream ({})",
            head(&jq(&["-c", "[.[] | .type]"], &live)?.1, 300)
        ),
    );
    let id = [Arg::Text("id", &reply)];
    let grown = show_or(
        &live,
        &id,
        r#"[.[] | select(.type == "TEXT_MESSAGE_CONTENT" and .messageId == $id and .metadata["vymalo.live"] != null and (.metadata["vymalo.live"].final | not))] | length"#,
        "0",
    )?;
    sheet.check(
        grown.parse::<u64>().unwrap_or(0) >= 3,
        &format!("the reply grew: {grown} live deltas before the log's message completed it"),
        &format!("{grown} live deltas for the reply, want at least 3"),
    );
    let read = show(&live, &id, JOINED)?;
    sheet.check(
        read == WHOLE_REPLY,
        "the deltas joined by offset are the final text",
        &format!("the viewer reads '{read}', want '{WHOLE_REPLY}'"),
    );
    let of_kind = |frames: &str, kind: &str| {
        show_or(
            frames,
            &[Arg::Text("id", &reply), Arg::Text("t", kind)],
            "[.[] | select(.type == $t and .messageId == $id)] | length",
            "?",
        )
    };
    let starts = of_kind(&live, "TEXT_MESSAGE_START")?;
    let ends = of_kind(&live, "TEXT_MESSAGE_END")?;
    sheet.check(
        starts == "1" && ends == "1",
        "the reply starts once and ends once on the connect stream",
        &format!("the reply starts {starts} time(s) and ends {ends} time(s), want once each"),
    );
    let late_starts = of_kind(&late, "TEXT_MESSAGE_START")?;
    let late_text = show(&late, &id, JOINED)?;
    sheet.check(
        late_starts == "1" && late_text == WHOLE_REPLY,
        "a viewer that reconnected mid-stream (Last-Event-ID: 2) reads the reply once, whole",
        &format!("the reconnected viewer starts the reply {late_starts} time(s) and reads '{late_text}', want once and '{WHOLE_REPLY}'"),
    );
    // The export is the log: one final message, no partial.
    let export = config.rpc.export(&thread)?;
    if export.ok() {
        let finals = show(
            &export.body,
            &id,
            r#"[.events[] | select(.kind == "agent_message" and .data.messageId == $id and .data.final == true)] | length"#,
        )?;
        let partials = jqr(
            r#"[.events[] | select(.kind == "agent_message" and .data.final == false)] | length"#,
            &export.body,
        )?;
        sheet.check(
            finals == "1" && partials == "0",
            "the export holds one agent_message with the reply's id and none that is not final",
            &format!("the export holds {finals} final agent_message(s) with that id and {partials} partial one(s), want 1 and 0"),
        );
    } else {
        sheet.bad(&format!(
            "cannot export the thread: {}",
            head(&export.error, 300)
        ));
    }
    let replay = config.rpc.log_of(&thread)?;
    let replay_live = jq_or(
        r#"[.[] | select(.metadata["vymalo.live"] != null)] | length"#,
        &replay,
        "?",
    )?;
    let replay_starts = of_kind(&replay, "TEXT_MESSAGE_START")?;
    sheet.check(
        replay_live == "0" && replay_starts == "1",
        "a connection opened after the reply is in the log reads the plain message, with no live frame",
        &format!("the replay holds {replay_live} live frame(s) and starts the reply {replay_starts} time(s), want 0 and 1"),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;

    /// A `docker` that serves the gauge and says `owner` holds the row; it logs its arguments.
    fn docker(owner: &str, log: &Path) -> Vec<String> {
        let script = format!(
            r##"echo "$*" >> {}
case "$*" in
  *wget*) echo '# TYPE orch_outbox_rows gauge'; echo 'orch_outbox_rows{{state="due"}} 0'; echo 'orch_outbox_rows{{state="leased"}} 1' ;;
  *lease_owner*) echo {owner} ;;
  *concat*) echo 1/delivered ;;
esac"##,
            log.display()
        );
        ["sh", "-c", &script, "docker"].map(String::from).to_vec()
    }

    fn scenario(base: &str, docker: Vec<String>, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        let waits = Waits {
            metrics: 0,
            settled: 0,
        };
        run_with(&env, Path::new("/"), sheet, docker, waits)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero_and_the_worker_is_started_again() -> Result<()> {
        let dir = crate::util::TempDir::new("split")?;
        let log = dir.path().join("log");
        let base = answering(|_, _| (200, r#"{"state":"working"}"#.into()))?;
        let mut sheet = Sheet::new();
        let docker = docker("orchestrator-worker-2", &log);
        assert_eq!(scenario(&base, docker, &mut sheet)?, 1);
        let said = |line: &str| sheet.lines.iter().any(|l| l.contains(line));
        assert!(said("orchestrator-worker-2 killed"), "{:?}", sheet.lines);
        assert!(said("did not end done (state: 'working'"));
        assert!(said("the delegate row is '1/delivered'"));
        assert!(said("leased='1'"));
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("split e2e FAILED")
        );
        let calls = std::fs::read_to_string(&log)?;
        let up = "compose up -d --no-build --wait orchestrator-worker-2";
        assert_eq!(calls.lines().last(), Some(up));
        Ok(())
    }

    #[test]
    fn a_row_no_worker_holds_kills_nothing() -> Result<()> {
        let dir = crate::util::TempDir::new("split")?;
        let log = dir.path().join("log");
        let base = answering(|_, _| (200, r#"{"state":"working"}"#.into()))?;
        let mut sheet = Sheet::new();
        assert_eq!(
            scenario(&base, docker("orchestrator", &log), &mut sheet)?,
            1
        );
        assert!(!std::fs::read_to_string(&log)?.contains("kill"));
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        let mut sheet = Sheet::new();
        let docker = docker("", Path::new("/dev/null"));
        assert_eq!(scenario(&silent()?, docker, &mut sheet)?, 1);
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
        Ok(())
    }
}
