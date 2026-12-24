//! The person's own list of threads (ADR 0042): pin, order, archive and eject over the API. What a
//! person does to their list is a change of the thread's row and no event of its log: nothing of it
//! reaches a fork, the export's events or the people a thread is shared with, and it needs ownership
//! and `thread.read`, not `thread.write`.
//!
//! `cargo xtask dev e2e rail` needs the `app` profile. The agent is `mock-coder` of dev/agents.yaml;
//! what it says does not matter: the threads are only there to be arranged. The script speaks what
//! the web speaks (orchestrator/schema/chat.cstack): `listThreads` with `order=rail` and `archived`,
//! `arrangeThread`, `forkThread` for a thread to nest, and the thread and its export. The list may
//! hold other threads of the same user: every check looks at the order of this scenario's threads
//! among themselves. It leaves nothing pinned.
//!
//! The checks:
//! * three threads of one person: a new one is on top of the list in the person's own order
//!   (`order=rail`), the default order (`recent`) is the one the list always had;
//! * pin: 200 and `pinned: true`; the pinned come first in the person's order, the default order
//!   does not move; the same request again is 200 and the same thread;
//! * order: `{place: "top"}`, `before` and `after`; a bad anchor is 422 `bad_anchor`; an unknown
//!   member, no member and a place that is not one are 400;
//! * archive: left out by default, listed with `archived=only` and `include`, back where it was;
//! * eject: a fork is nested under its parent, neither pinned nor placed (422 `nested_row`), and
//!   `{nested: false}` ejects it; `{nested: true}` is 422;
//! * none of it is in the log, and another person's request is a 404 that changes nothing.
//!
//! Variables: `BASE_URL`, `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com), `OTHER_EMAIL`
//! (admin@example.com), `AGENT_ID` (mock-coder), `TIMEOUT` (90), `RPC_TIMEOUT` (60).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, error_code};
use super::{
    Env, Sheet, Stop, finished, jq, jqr, require_agents, require_tools, run_message, uuid, wait,
};

const EVERY: Duration = Duration::from_millis(200);

struct Config {
    rpc: Rpc,
    other: Rpc,
    /// The same person, with 30 s for a call: what the unpinning at the end uses.
    hurried: Rpc,
    agent: String,
    timeout: u64,
}

impl Config {
    fn of(env: &Env) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        let other = auth_header(env, &env.or("OTHER_EMAIL", "admin@example.com"))?;
        Ok(Self {
            rpc: Rpc::new(env, &base, auth.clone())?,
            other: Rpc::new(env, &base, other)?,
            hurried: Rpc::new(&env.with("RPC_TIMEOUT", "30"), &base, auth)?,
            agent: env.or("AGENT_ID", "mock-coder"),
            timeout: env.seconds("TIMEOUT", 90)?,
        })
    }

    fn arrange(&self, thread: &str, body: &str) -> Result<Reply> {
        self.rpc.call(
            "arrangeThread",
            &[Arg::Text("threadId", thread), Arg::Json("body", body)],
        )
    }

    fn arranged(&self, thread: &str, body: &str) -> Result<String> {
        Ok(self.arrange(thread, body)?.status)
    }

    /// `jq -r <program>` over what getThread answered.
    fn thread(&self, thread: &str, program: &str) -> Result<String> {
        let reply = self
            .rpc
            .call("getThread", &[Arg::Text("threadId", thread)])?;
        jqr(program, &reply.body)
    }

    /// The ids among `mine` (a JSON array), in the order of listThreads with `args`, comma
    /// separated. Every page is read, up to fifty: on a reused database another scenario's threads
    /// push ours past the hundredth row, and the assertion is about the order.
    fn order_of(&self, mine: &str, args: &[(&str, &str)]) -> Result<String> {
        let query = args
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ");
        let mut found: Vec<String> = Vec::new();
        let mut before = String::new();
        for _ in 0..50 {
            let mut call = vec![Arg::Json("limit", "100")];
            call.extend(args.iter().map(|(k, v)| Arg::Text(k, v)));
            if !before.is_empty() {
                call.push(Arg::Text("before", &before));
            }
            let page = self.rpc.call("listThreads", &call)?;
            if !page.ok() {
                break;
            }
            let ids = jq(
                &[
                    "-r",
                    "--argjson",
                    "ours",
                    mine,
                    r#"[.[].id | select(. as $i | $ours | index($i))] | join(",")"#,
                ],
                &page.body,
            )?
            .1;
            if !ids.is_empty() {
                found.push(ids);
            }
            // `limit` counts the rows of `recent` and the threads of the list's own level with
            // `rail` (a page never splits a block). With `rail` the cursor must be one of those: a
            // nested thread has no page after it, and the last row of a page may be nested.
            let units = jq(
                &[
                    "-r",
                    "--arg",
                    "q",
                    &query,
                    r#"if ($q | contains("order=rail")) then ([.[] | select(.nestedUnder == null)] | length) else length end"#,
                ],
                &page.body,
            )?
            .1;
            if units.parse::<u64>().map_or(true, |n| n < 100) {
                break;
            }
            before = jq(
                &[
                    "-r",
                    "--arg",
                    "q",
                    &query,
                    r#"if ($q | contains("order=rail")) then ([.[] | select(.nestedUnder == null)] | last | .id) // ""
      else .[-1].id end"#,
                ],
                &page.body,
            )?
            .1;
            if before.is_empty() {
                break;
            }
        }
        Ok(found.join(","))
    }
}

const RAIL: &[(&str, &str)] = &[("order", "rail")];

/// What must not be left pinned: unpinned when this is dropped, however the scenario ends, for the
/// next run and the other scenarios, which share this user's list.
struct Pinned<'a> {
    rpc: &'a Rpc,
    thread: &'a str,
}

impl Drop for Pinned<'_> {
    fn drop(&mut self) {
        // Best effort: there is nothing to say when it fails.
        let _ = self.rpc.call(
            "arrangeThread",
            &[
                Arg::Text("threadId", self.thread),
                Arg::Json("body", r#"{"pinned":false}"#),
            ],
        );
    }
}

/// A time-ordered id (UUIDv7), as the web makes a thread's: the time of `ms`, the rest random.
fn uuid_at(ms: u128) -> Result<String> {
    let random = uuid()?.replace('-', "");
    let hex = format!("{ms:012x}");
    let part = |s: &str, from: usize, to: usize| s.get(from..to).unwrap_or_default().to_string();
    Ok(format!(
        "{}-{}-7{}-{}-{}",
        part(&hex, 0, 8),
        part(&hex, 8, 12),
        part(&random, 13, 16),
        part(&random, 16, 20),
        part(&random, 20, 32)
    ))
}

/// `{place: {<side>: id}}`.
fn place(side: &str, id: &str) -> Result<String> {
    Ok(jq(
        &[
            "-n",
            "--arg",
            "id",
            id,
            &format!("{{place: {{{side}: $id}}}}"),
        ],
        "",
    )?
    .1)
}

pub(super) fn invalid(status: &str) -> &str {
    match status {
        "400" | "406" | "422" => "invalid",
        other => other,
    }
}

/// A JSON array of the ids.
fn array(ids: &[&str]) -> String {
    let ids: Vec<String> = ids.iter().map(|id| format!("\"{id}\"")).collect();
    format!("[{}]", ids.join(","))
}

struct Threads {
    t1: String,
    t2: String,
    t3: String,
    fork: String,
}

impl Threads {
    fn new() -> Result<Self> {
        // The default order is the newest id first. The clock is read once: a clock that steps
        // back between two readings would put a later id before an earlier one.
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        Ok(Self {
            t1: uuid_at(now + 1)?,
            t2: uuid_at(now + 2)?,
            t3: uuid_at(now + 3)?,
            fork: uuid()?,
        })
    }

    fn mine(&self) -> String {
        array(&[&self.t1, &self.t2, &self.t3])
    }
}

/// What the log of the first thread said before it was arranged.
struct Before {
    last_seq: String,
    updated_at: String,
    events: String,
}

const EVENTS: &str = "[.events[] | [.seq, .kind]]";

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "rail e2e")
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env)?;
    require_tools(&["curl", "jq"])?;
    require_agents(&config.rpc, &[&config.agent])?;
    let t = Threads::new()?;

    let before = three_threads(&config, sheet, &t)?;
    let _pinned = Pinned {
        rpc: &config.hurried,
        thread: &t.t1,
    };
    a_pin(&config, sheet, &t)?;
    an_order(&config, sheet, &t)?;
    an_archive(&config, sheet, &t)?;
    an_eject(&config, sheet, &t)?;
    not_in_the_log(&config, sheet, &t, &before)
}

fn three_threads(config: &Config, sheet: &mut Sheet, t: &Threads) -> Result<Before> {
    sheet.say("== three threads: a new one is on top");
    for thread in [&t.t1, &t.t2, &t.t3] {
        let short: String = uuid()?.chars().take(8).collect();
        let (code, _) = run_message(
            &config.rpc,
            &config.agent,
            thread,
            &format!("Rail e2e {short}"),
            "{}",
            config.timeout,
        )?;
        sheet.expect(&format!("thread {thread} is accepted"), &code, "200");
        let done = wait::for_state(
            &config.rpc,
            thread,
            "done",
            EVERY,
            config.timeout.saturating_mul(5),
            Duration::from_secs(config.timeout),
        )?;
        sheet.check(done, "it ends done", "it never reached done");
    }
    let mine = t.mine();
    let newest = format!("{},{},{}", t.t3, t.t2, t.t1);
    sheet.expect(
        "the list in the person's own order has the newest on top",
        &config.order_of(&mine, RAIL)?,
        &newest,
    );
    sheet.expect(
        "the default order is the one the list always had",
        &config.order_of(&mine, &[])?,
        &newest,
    );
    let export = config.rpc.export(&t.t1)?.body;
    let thread = |program: &str| -> Result<String> {
        let reply = config
            .rpc
            .call("getThread", &[Arg::Text("threadId", &t.t1)])?;
        read(&["-r", program], &reply.body)
    };
    Ok(Before {
        last_seq: thread(".lastSeq")?,
        updated_at: thread(".updatedAt")?,
        events: read(&["-c", EVENTS], &export)?,
    })
}

/// What is compared with later: with no answer to read it from, the scenario ends with jq's exit
/// code.
fn read(args: &[&str], input: &str) -> Result<String> {
    let (ok, out) = jq(args, input)?;
    if ok { Ok(out) } else { Err(Stop(5).into()) }
}

fn a_pin(config: &Config, sheet: &mut Sheet, t: &Threads) -> Result<()> {
    sheet.say("== pin: on top of the pinned, and the pinned come first");
    let (t1, mine) = (t.t1.as_str(), t.mine());
    let reply = config.arrange(t1, r#"{"pinned":true}"#)?;
    sheet.expect("pinning is 200", &reply.status, "200");
    sheet.expect(
        "the thread says it is pinned",
        &jq(
            &[
                "-r",
                "--arg",
                "id",
                t1,
                r#"[.id == $id, .pinned] | join(" ")"#,
            ],
            &reply.body,
        )?
        .1,
        "true true",
    );
    let pinned = jq(&["-S", "."], &reply.body)?.1;
    sheet.expect(
        "the pinned thread is first, the others keep their order",
        &config.order_of(&mine, RAIL)?,
        &format!("{t1},{},{}", t.t3, t.t2),
    );
    sheet.expect(
        "the default order does not move",
        &config.order_of(&mine, &[])?,
        &format!("{},{},{t1}", t.t3, t.t2),
    );
    let listed = config
        .rpc
        .call("listThreads", &[Arg::Json("limit", "100")])?;
    sheet.expect(
        "the list says which thread is pinned",
        &jq(
            &[
                "-r",
                "--arg",
                "id",
                t1,
                ".[] | select(.id == $id) | .pinned",
            ],
            &listed.body,
        )?
        .1,
        "true",
    );
    sheet.expect("getThread says it", &config.thread(t1, ".pinned")?, "true");
    let again = config.arrange(t1, r#"{"pinned":true}"#)?;
    sheet.expect("the same request again is 200", &again.status, "200");
    sheet.expect(
        "and the same thread, nothing written",
        &jq(&["-S", "."], &again.body)?.1,
        &pinned,
    );
    Ok(())
}

fn an_order(config: &Config, sheet: &mut Sheet, t: &Threads) -> Result<()> {
    sheet.say("== order: on top, before and after another");
    let (t1, t2, t3, mine) = (t.t1.as_str(), t.t2.as_str(), t.t3.as_str(), t.mine());
    sheet.expect(
        "{place: top} is 200",
        &config.arranged(t2, r#"{"place":"top"}"#)?,
        "200",
    );
    sheet.expect(
        "t2 is on top of the rest, under the pinned",
        &config.order_of(&mine, RAIL)?,
        &format!("{t1},{t2},{t3}"),
    );
    sheet.expect(
        "{place: {before}} is 200",
        &config.arranged(t3, &place("before", t2)?)?,
        "200",
    );
    sheet.expect(
        "t3 is before t2",
        &config.order_of(&mine, RAIL)?,
        &format!("{t1},{t3},{t2}"),
    );
    sheet.expect(
        "{place: {after}} is 200",
        &config.arranged(t3, &place("after", t2)?)?,
        "200",
    );
    sheet.expect(
        "t3 is after t2",
        &config.order_of(&mine, RAIL)?,
        &format!("{t1},{t2},{t3}"),
    );
    let nobody = config.arrange(t2, &place("before", &uuid()?)?)?;
    sheet.expect("an anchor that is nobody's is 422", &nobody.status, "422");
    sheet.expect("it is bad_anchor", &error_code(&nobody.body)?, "bad_anchor");
    sheet.expect(
        "a thread is no anchor for itself (422)",
        &config.arranged(t2, &place("after", t2)?)?,
        "422",
    );
    // The schema types the body: a member it does not name is dropped before the handler sees it,
    // so an unknown member alone is no member at all, which the handler refuses with 400; a `place`
    // that is not one the schema may refuse before the handler does (400, 406 or 422).
    for (name, body) in [
        ("an unknown member is 400", r#"{"colour":"red"}"#),
        ("no member is 400", "{}"),
        ("a place that is not one is 400", r#"{"place":"middle"}"#),
    ] {
        sheet.expect(name, invalid(&config.arranged(t2, body)?), "invalid");
    }
    sheet.expect(
        "the order is what it was",
        &config.order_of(&mine, RAIL)?,
        &format!("{t1},{t2},{t3}"),
    );
    Ok(())
}

fn an_archive(config: &Config, sheet: &mut Sheet, t: &Threads) -> Result<()> {
    sheet.say("== archive: out of the list by default, back where it was");
    let (t1, t2, t3, mine) = (t.t1.as_str(), t.t2.as_str(), t.t3.as_str(), t.mine());
    let reply = config.arrange(t3, r#"{"archived":true}"#)?;
    sheet.expect("archiving is 200", &reply.status, "200");
    sheet.expect(
        "the thread says it is archived",
        &jqr(".archived", &reply.body)?,
        "true",
    );
    sheet.expect(
        "it is left out of the list",
        &config.order_of(&mine, RAIL)?,
        &format!("{t1},{t2}"),
    );
    sheet.expect(
        "and of the default order",
        &config.order_of(&mine, &[])?,
        &format!("{t2},{t1}"),
    );
    sheet.expect(
        "archived=only lists it",
        &config.order_of(&mine, &[("order", "rail"), ("archived", "only")])?,
        t3,
    );
    sheet.expect(
        "archived=include lists all three, the archived last",
        &config.order_of(&mine, &[("order", "rail"), ("archived", "include")])?,
        &format!("{t1},{t2},{t3}"),
    );
    let reply = config.arrange(t3, r#"{"archived":false}"#)?;
    sheet.expect("unarchiving is 200", &reply.status, "200");
    // An absent member is `null` in an answer of RPC (or false), so "no more" is a thread that is
    // not archived.
    sheet.expect(
        "it says no more",
        &jqr("(.archived // false)", &reply.body)?,
        "false",
    );
    sheet.expect(
        "it is back where it was",
        &config.order_of(&mine, RAIL)?,
        &format!("{t1},{t2},{t3}"),
    );
    Ok(())
}

fn an_eject(config: &Config, sheet: &mut Sheet, t: &Threads) -> Result<()> {
    sheet.say("== eject: a fork is nested under its parent, and leaves it when the person says");
    let (t1, t2, t3, fork) = (t.t1.as_str(), t.t2.as_str(), t.t3.as_str(), t.fork.as_str());
    let body = jq(&["-n", "--arg", "id", fork, "{after: 1, id: $id}"], "")?.1;
    let reply = config.rpc.call(
        "forkThread",
        &[Arg::Text("threadId", t2), Arg::Json("body", &body)],
    )?;
    // The route answered 201: a success of a procedure is 200.
    sheet.expect("the fork is created", &reply.status, "200");
    sheet.expect(
        "it is nested under its parent and says where it was forked from",
        &jqr(
            r#"[.nestedUnder, .forkedFrom.threadId] | join(" ")"#,
            &reply.body,
        )?,
        &format!("{t2} {t2}"),
    );
    let mine = array(&[t1, t2, t3, fork]);
    sheet.expect(
        "the block of t2 holds the fork, right after it",
        &config.order_of(&mine, RAIL)?,
        &format!("{t1},{t2},{fork},{t3}"),
    );
    let pinned = config.arrange(fork, r#"{"pinned":true}"#)?;
    sheet.expect("a nested thread is not pinned (422)", &pinned.status, "422");
    sheet.expect("it is nested_row", &error_code(&pinned.body)?, "nested_row");
    sheet.expect(
        "nor placed (422)",
        &config.arranged(fork, r#"{"place":"top"}"#)?,
        "422",
    );
    sheet.expect(
        "nesting by a request is not supported (422)",
        &config.arranged(t3, r#"{"nested":true}"#)?,
        "422",
    );
    let ejected = config.arrange(fork, r#"{"nested":false}"#)?;
    sheet.expect("ejecting is 200", &ejected.status, "200");
    sheet.expect(
        "it is nested under nobody now and still says where it was forked from",
        &jq(
            &[
                "-r",
                "--arg",
                "p",
                t2,
                r#"[(.nestedUnder == null), .forkedFrom.threadId == $p] | join(" ")"#,
            ],
            &ejected.body,
        )?
        .1,
        "true true",
    );
    sheet.expect(
        "it follows the block it left",
        &config.order_of(&mine, RAIL)?,
        &format!("{t1},{t2},{fork},{t3}"),
    );
    let moved = config.arranged(t2, &place("after", t3)?)?;
    sheet.expect(
        "and moves alone: t2 after t3 no longer carries it",
        &format!("{moved} {}", config.order_of(&mine, RAIL)?),
        &format!("200 {t1},{fork},{t3},{t2}"),
    );
    let nothing = config.arranged(t2, r#"{"nested":false}"#)?;
    sheet.expect(
        "ejecting a thread that is nobody's child is 200 and changes nothing",
        &format!("{nothing} {}", config.order_of(&mine, RAIL)?),
        &format!("200 {t1},{fork},{t3},{t2}"),
    );
    Ok(())
}

fn not_in_the_log(config: &Config, sheet: &mut Sheet, t: &Threads, before: &Before) -> Result<()> {
    sheet.say("== none of it is in the log, and nobody else can do it");
    let t1 = t.t1.as_str();
    let export = config.rpc.export(t1)?.body;
    sheet.expect(
        "the events of the pinned thread are what they were",
        &jq(&["-c", EVENTS], &export)?.1,
        &before.events,
    );
    sheet.expect(
        "its lastSeq is what it was",
        &config.thread(t1, ".lastSeq")?,
        &before.last_seq,
    );
    sheet.expect(
        "and its updatedAt",
        &config.thread(t1, ".updatedAt")?,
        &before.updated_at,
    );
    sheet.expect(
        "the export says what the owner did to their list",
        &jqr(".thread.pinned", &export)?,
        "true",
    );
    sheet.expect(
        "another person's request (the administrator's) is a 404",
        &config.other.status(
            "arrangeThread",
            &[
                Arg::Text("threadId", t1),
                Arg::Json("body", r#"{"pinned":false}"#),
            ],
        )?,
        "404",
    );
    sheet.expect(
        "and changed nothing",
        &config.thread(t1, ".pinned")?,
        "true",
    );
    sheet.expect(
        "a thread that is not there is a 404",
        &config.arranged(&uuid()?, r#"{"pinned":true}"#)?,
        "404",
    );
    for (name, member, value) in [
        ("an order that is neither is 400", "order", "sideways"),
        (
            "an archived filter that is none is 400",
            "archived",
            "maybe",
        ),
    ] {
        let status = config
            .rpc
            .status("listThreads", &[Arg::Text(member, value)])?;
        sheet.expect(name, invalid(&status), "invalid");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;

    fn env(base: &str) -> Env {
        Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    fn stack(export: &'static str) -> Result<String> {
        answering(move |_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"mock-coder"}]"#
            } else if path.ends_with("exportThread") {
                export
            } else {
                "{}"
            };
            (200, body.to_string())
        })
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        // `{"events":[]}` as the frames of a file: a head, then its bytes.
        let base = stack(
            r#"[{"kind":"head"},{"kind":"data","data":[123,34,101,118,101,110,116,115,34,58,91,93,125]}]"#,
        )?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &mut sheet)?, 1);
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("rail e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_thread_with_no_export_ends_the_scenario() -> Result<()> {
        assert_eq!(run(&env(&stack("{}")?), &mut Sheet::new())?, 5);
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(run(&env(&silent()?), &mut Sheet::new())?, 2);
        assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
        Ok(())
    }

    #[test]
    fn the_ids_sort_by_their_time() -> Result<()> {
        let (early, late) = (uuid_at(1_700_000_000_001)?, uuid_at(1_700_000_000_002)?);
        assert!(early < late);
        assert_eq!(early.len(), 36);
        assert_eq!(early.chars().nth(14), Some('7'));
        Ok(())
    }
}
