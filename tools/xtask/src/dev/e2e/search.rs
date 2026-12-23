//! Searching a person's own threads (ADR 0068, docs/api/thread-search-v1.md): `searchThreads` finds
//! threads by the words of their titles, descriptions and messages, and only the caller's own.
//!
//! The agents are `mock-coder` for three threads and `chat` for the fourth, whose final message is
//! the agent's answer that search finds. The words of the threads are made up for the run, and every
//! thread is renamed to a title that holds none of them. The user is `search@example.com`, a person
//! no other scenario signs in as.
//!
//! What it checks: words (prefix, capitals, folded accents, every term in one document, never the
//! middle of a word), the agent's final answer, rank, archived, a fork's copied messages, that another
//! person finds nothing, that text that looks like syntax is words, the refusals, paging cursors, a
//! deleted thread, the rate limit, and that the orchestrator's log holds no word of a query (skipped,
//! and said so, where `docker compose` has no such service).
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL`, `OTHER_EMAIL`
//! (admin@example.com), `AGENT_ID` (mock-coder), `CHAT_AGENT_ID` (chat), `ORCH_SERVICE`, `TIMEOUT`
//! (90, the seconds to wait for a thread to stop), `RPC_TIMEOUT`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;

use super::docker::Docker;
use super::rpc::{Arg, Reply, Rpc, auth_header, error_code};
use super::{
    Env, Sheet, Stop, finished, jq, listed_agents, require_tools, run_message, uuid, wait,
};

/// The fragment of the middle-of-a-word check.
const MID: &str = "ne";

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, sheet, Docker::of(vec!["docker".into()]))
}

fn run_with(env: &Env, sheet: &mut Sheet, docker: Docker) -> Result<i32> {
    let body = body(env, sheet, &docker);
    finished(sheet, body, "search e2e")
}

struct Stack {
    rpc: Rpc,
    other: Rpc,
    nobody: Rpc,
    email: String,
    agent: String,
    chat: String,
    service: String,
    timeout: u64,
}

impl Stack {
    /// A search, waiting a second on each 429 as a client must, at most 60 times.
    fn search(&self, rpc: &Rpc, body: &str) -> Result<Reply> {
        let mut tries = 0;
        loop {
            let reply = rpc.call("searchThreads", &[Arg::Json("body", body)])?;
            if reply.status != "429" || tries >= 60 {
                return Ok(reply);
            }
            std::thread::sleep(Duration::from_secs(1));
            tries += 1;
        }
    }

    /// The page of the person's own search, empty when it was not a 200.
    fn lookup(&self, body: &str) -> Result<String> {
        let reply = self.search(&self.rpc, body)?;
        Ok(if reply.status == "200" {
            reply.body
        } else {
            String::new()
        })
    }

    /// The page of a search for `q`.
    fn find(&self, q: &str) -> Result<String> {
        self.lookup(&query(q)?)
    }

    fn say(&self, thread: &str, text: &str, agent: &str) -> Result<String> {
        Ok(run_message(&self.rpc, agent, thread, text, "{}", self.timeout)?.0)
    }

    /// Whether the thread is `done` within `TIMEOUT`, looking every 0.2 s.
    fn done(&self, thread: &str) -> Result<bool> {
        let limit = wait::Limit::Looks {
            looks: self.timeout.saturating_mul(5),
            silent_after: Duration::from_secs(self.timeout),
        };
        let every = Duration::from_millis(200);
        let (done, _) = wait::for_thread(&self.rpc, thread, every, limit, |reply| {
            Ok(jq(&["-r", ".state"], &reply.body)?.1 == "done")
        })?;
        Ok(done)
    }

    fn patch(&self, thread: &str, title: &str) -> Result<String> {
        let body = jq(&["-n", "--arg", "t", title, "{title: $t}"], "")?.1;
        self.rpc.status(
            "patchThread",
            &[Arg::Text("threadId", thread), Arg::Json("body", &body)],
        )
    }
}

/// What the script's `rpc` printed: the body of a success, else nothing and the error on stderr.
fn said(reply: Reply) -> String {
    if reply.ok() {
        reply.body
    } else {
        eprintln!("{}", reply.error);
        String::new()
    }
}

fn query(q: &str) -> Result<String> {
    Ok(jq(&["-cn", "--arg", "q", q, "{q: $q}"], "")?.1)
}

/// The query with more members, written as jq.
fn query_and(q: &str, rest: &str) -> Result<String> {
    let program = format!("{{q: $q, {rest}}}");
    Ok(jq(&["-cn", "--arg", "q", q, &program], "")?.1)
}

/// `jq <args> <program>` over `input`.
fn of(input: &str, args: &[&str]) -> Result<String> {
    Ok(jq(args, input)?.1)
}

/// [`of`], where the script assigned it: jq failing ends the scenario with its own exit 5.
fn taken(input: &str, args: &[&str]) -> Result<String> {
    let (ok, out) = jq(args, input)?;
    if ok { Ok(out) } else { Err(Stop(5).into()) }
}

/// The ids of the results among this run's threads, in order, comma-separated.
fn ids_of(mine: &str, page: &str) -> Result<String> {
    of(
        page,
        &[
            "-r",
            "--argjson",
            "ours",
            mine,
            r#"[.results[].thread.id | select(. as $i | $ours | index($i))] | join(",")"#,
        ],
    )
}

fn json_list(ids: &[&str]) -> Result<String> {
    let mut args = vec!["-cn", "$ARGS.positional", "--args"];
    args.extend_from_slice(ids);
    Ok(jq(&args, "")?.1)
}

/// The run's words and threads.
struct Run {
    run: String,
    common: String,
    /// The four messages.
    messages: [String; 4],
    threads: [String; 4],
    /// This run's thread ids, as a JSON array.
    mine: String,
    /// The clock, read once: a clock that steps back would put a later id before an earlier one.
    now_ms: u128,
}

/// A time-ordered id (UUIDv7), as the web makes a thread's; `n` orders the ids of the run.
fn ordered_id(now_ms: u128, n: u128) -> Result<String> {
    let time = format!("{:012x}", now_ms + n);
    let random = uuid()?.replace('-', "");
    Ok(format!(
        "{}-{}-7{}-{}-{}",
        &time[..8],
        &time[8..12],
        &random[13..16],
        &random[16..20],
        &random[20..32]
    ))
}

fn new_run() -> Result<Run> {
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    // Letters only (a digit would be a word of its own). It starts with `q`, so that no word of the
    // run starts with `ne`, the fragment of the middle-of-a-word check (sys#434). The last hex
    // digits of the id are the random ones: the first are a v7 id's clock.
    let random = uuid()?.replace('-', "");
    let letters: String = random[21..32]
        .chars()
        .map(|c| match c {
            '0'..='9' => char::from(b'g' + (c as u8 - b'0')),
            other => other,
        })
        .collect();
    let run = format!("q{letters}");
    let common = format!("{run}common");
    let messages = [
        format!("Search e2e {run}one {common} Café cœur and the Straße"),
        format!("Search e2e {run}two {common} orchard"),
        format!("Search e2e {run}three {common} harbour and {run}tide"),
        format!("Search e2e {run}four hello"),
    ];
    let threads = [
        ordered_id(now_ms, 1)?,
        ordered_id(now_ms, 2)?,
        ordered_id(now_ms, 3)?,
        ordered_id(now_ms, 4)?,
    ];
    let ids: Vec<&str> = threads.iter().map(String::as_str).collect();
    let mine = json_list(&ids)?;
    Ok(Run {
        run,
        common,
        messages,
        threads,
        mine,
        now_ms,
    })
}

fn body(env: &Env, sheet: &mut Sheet, docker: &Docker) -> Result<()> {
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let base = env.url("BASE_URL", &edge);
    let email = env.or("AUTH_EMAIL", "search@example.com");
    let other = env.or("OTHER_EMAIL", "admin@example.com");
    let stack = Stack {
        rpc: Rpc::new(env, &base, auth_header(env, &email)?)?,
        other: Rpc::new(env, &base, auth_header(env, &other)?)?,
        nobody: Rpc::new(env, &base, String::new())?,
        email,
        agent: env.or("AGENT_ID", "mock-coder"),
        chat: env.or("CHAT_AGENT_ID", "chat"),
        service: env.or("ORCH_SERVICE", "orchestrator"),
        timeout: env.seconds("TIMEOUT", 90)?,
    };
    require_tools(&["curl", "jq"])?;
    for agent in [&stack.agent, &stack.chat] {
        let listed = listed_agents(&stack.rpc)?;
        if !format!(" {listed} ").contains(&format!(" {agent} ")) {
            eprintln!(
                "the agent '{agent}' is not listed by listAgents: is this the app profile of compose.yaml, with dev/agents.yaml?"
            );
            return Err(Stop(2).into());
        }
    }
    let mut run = new_run()?;

    sheet.say("== is the route there");
    let config = stack.rpc.call("getConfig", &[])?;
    if !config.ok() {
        eprintln!("{}", config.error);
        return Err(Stop(1).into());
    }
    sheet.expect(
        "getConfig says search is served, and what it bounds",
        &of(&config.body, &["-c", ".search"])?,
        r#"{"maxQueryLength":200,"maxTerms":8}"#,
    );

    four_threads(&stack, sheet, &run)?;
    words(&stack, sheet, &run)?;
    final_answer_and_rank(&stack, sheet, &run)?;
    let fork = a_fork(&stack, sheet, &mut run)?;
    others_and_syntax(&stack, sheet, &run)?;
    refusals_and_pages(&stack, sheet, &run)?;
    deleted_and_limited(&stack, sheet, &run, &fork)?;

    sheet.say("== the log");
    docker.log_holds_none(
        sheet,
        &stack.service,
        &[&run.run, &run.common, "DROP TABLE", "1=1"],
    )
}

fn four_threads(stack: &Stack, sheet: &mut Sheet, run: &Run) -> Result<()> {
    sheet.say(
        "== four threads: three with a word of their own and one in common, one on the chat agent",
    );
    let accepted = [
        "thread one is accepted",
        "thread two is accepted",
        "thread three is accepted",
        "thread four, on the chat agent, is accepted",
    ];
    for (i, name) in accepted.iter().enumerate() {
        let agent = if i == 3 { &stack.chat } else { &stack.agent };
        let status = stack.say(&run.threads[i], &run.messages[i], agent)?;
        sheet.expect(name, &status, "200");
    }
    for (n, thread) in run.threads.iter().enumerate() {
        sheet.check(
            stack.done(thread)?,
            &format!("{thread} ends done"),
            &format!("{thread} never reached done"),
        );
        // A person's rename is final: a title with none of this run's words.
        let status = stack.patch(thread, &format!("Search e2e thread {}", n + 1))?;
        sheet.expect(&format!("thread {} is renamed", n + 1), &status, "200");
    }
    Ok(())
}

fn words(stack: &Stack, sheet: &mut Sheet, run: &Run) -> Result<()> {
    sheet.say("== words: found by a word, a prefix, capitals, accents folded");
    let (word, mine) = (&run.run, &run.mine);
    let [t1, _, t3, _] = &run.threads;
    let ids = |q: &str| -> Result<String> { ids_of(mine, &stack.find(q)?) };

    let page = stack.find(&format!("{word}one"))?;
    sheet.expect(
        "the word of thread one finds it, and only it",
        &ids_of(mine, &page)?,
        t1,
    );
    sheet.expect(
        "the terms say what was searched for",
        &of(&page, &["-c", ".query.terms"])?,
        &format!(r#"["{word}one"]"#),
    );
    let hit = taken(
        &page,
        &[
            "-c",
            "--arg",
            "t",
            t1,
            ".results[] | select(.thread.id == $t)",
        ],
    )?;
    sheet.expect(
        "the person's message is a hit with its seq and role",
        &of(
            &hit,
            &[
                "-r",
                r#"[.hits[] | select(.field == "message")] | .[0] | [(.seq | type), .role] | join(" ")"#,
            ],
        )?,
        "number person",
    );
    sheet.expect(
        "the marked word of the snippet is the word searched for",
        &of(
            &hit,
            &[
                "-r",
                r#"[.hits[] | select(.field == "message")] | .[0].snippet | .matches[0] as $m | .text[$m.start:$m.end]"#,
            ],
        )?,
        &format!("{word}one"),
    );
    sheet.expect(
        "the rank is 0: only a message matches",
        &of(&hit, &["-r", ".rank"])?,
        "0",
    );
    sheet.expect(
        "messageHits says how many messages match",
        &of(&hit, &["-r", ".messageHits"])?,
        "1",
    );
    sheet.expect("a prefix finds it", &ids(&format!("{word}on"))?, t1);
    sheet.expect(
        "capitals find it",
        &ids(&format!("{word}ONE").to_ascii_uppercase())?,
        t1,
    );
    sheet.expect("cafe finds Café", &ids(&format!("{word}one cafe"))?, t1);
    sheet.expect("COEUR finds cœur", &ids(&format!("{word}one COEUR"))?, t1);
    sheet.expect(
        "strasse finds Straße",
        &ids(&format!("{word}one strasse"))?,
        t1,
    );
    sheet.expect(
        "two words of one message find it",
        &ids(&format!("{word}three {word}tide"))?,
        t3,
    );
    sheet.expect(
        "one word of each of two messages does not",
        &ids(&format!("{word}one {word}two"))?,
        "",
    );
    // The fragment is from the middle of `{run}one` and, by the run id's first letter, from no word
    // start.
    let page = stack.find(&format!("{MID} {}", run.common))?;
    let found = ids_of(mine, &page)?;
    sheet.expect("the middle of a word is not a prefix", &found, "");
    if !found.is_empty() {
        say_what_matched(sheet, run, &page)?;
    }
    Ok(())
}

/// A re-run hides a failure of the middle-of-a-word check (sys#434): say what matched.
fn say_what_matched(sheet: &mut Sheet, run: &Run, page: &str) -> Result<()> {
    sheet.say(format!(
        "     query '{MID} {}', terms: {}",
        run.common,
        of(page, &["-c", ".query.terms"])?
    ));
    sheet.say("     the rule (docs/api/thread-search-v1.md): a word is a run of letters, marks and numbers; its key is its NFKD form without marks, in lower case, and a term matches a key it begins");
    sheet.say(format!(
        "     run id '{}'; the words of this script's messages that begin with '{MID}', as the rule cuts them (an empty list means the index holds a word that this script never said):",
        run.run
    ));
    for message in &run.messages {
        let words: String = message
            .split(|c: char| !c.is_alphanumeric())
            .map(str::to_lowercase)
            .filter(|w| w.starts_with(MID))
            .map(|w| format!("{w} "))
            .collect();
        let start = message
            .split_once(&format!(" {}", run.common))
            .map_or(message.as_str(), |(start, _)| start);
        sheet.say(format!("       {words}<- {start}"));
    }
    let hits = of(
        page,
        &[
            "-r",
            "--argjson",
            "ours",
            &run.mine,
            r#".results[] | select(.thread.id as $i | $ours | index($i)) | . as $r
    | .hits[] | "     thread \($r.thread.id) \(.field) seq=\(.seq // "-") role=\(.role // "-") marked=\([.snippet.matches[]? as $m | .snippet.text[$m.start:$m.end]] | join("|")) text=\(.snippet.text)""#,
        ],
    )?;
    if !hits.is_empty() {
        sheet.say(hits);
    }
    Ok(())
}

fn final_answer_and_rank(stack: &Stack, sheet: &mut Sheet, run: &Run) -> Result<()> {
    let (mine, common) = (&run.mine, &run.common);
    let [t1, t2, t3, t4] = &run.threads;
    sheet.say("== the agent's final answer");
    let export = said(stack.rpc.export(t4)?);
    sheet.expect(
        "thread four holds a final message of the agent",
        &of(
            &export,
            &[
                "-r",
                r#"[.events[] | select(.kind == "agent_message" and .data.final == true)] | length > 0"#,
            ],
        )?,
        "true",
    );
    let page = stack.find("answer questions plain words")?;
    let hits = |role: &str| {
        format!(
            r#"[.results[] | select(.thread.id == $t) | .hits[] | select(.field == "message" and .role == "{role}")] | length"#
        )
    };
    let agent = taken(&page, &["-r", "--arg", "t", t4, &hits("agent")])?;
    sheet.expect(
        "its words are found, as the agent's",
        if agent.parse::<u64>().is_ok_and(|n| n >= 1) {
            "yes"
        } else {
            "no"
        },
        "yes",
    );
    sheet.expect(
        "and not as the person's: the person's message does not hold them",
        &of(&page, &["-r", "--arg", "t", t4, &hits("person")])?,
        "0",
    );

    sheet.say("== rank: a title beats a message, then the newest thread");
    let ids = |body: &str| -> Result<String> { ids_of(mine, &stack.lookup(body)?) };
    sheet.expect(
        "the common word is in all three messages, newest first",
        &ids(&query(common)?)?,
        &format!("{t3},{t2},{t1}"),
    );
    sheet.expect(
        "renaming is 200",
        &stack.patch(t1, &format!("Ranked {common}"))?,
        "200",
    );
    let page = stack.find(common)?;
    sheet.expect(
        "the thread whose title has the word is first",
        &ids_of(mine, &page)?,
        &format!("{t1},{t3},{t2}"),
    );
    sheet.expect(
        "its rank is 2 and its first hit is the title",
        &of(
            &page,
            &[
                "-r",
                "--arg",
                "t",
                t1,
                r#".results[] | select(.thread.id == $t) | [.rank, .hits[0].field] | join(" ")"#,
            ],
        )?,
        "2 title",
    );

    sheet.say("== archived: in by default, out when asked");
    let archive = [
        Arg::Text("threadId", t2),
        Arg::Json("body", r#"{"archived":true}"#),
    ];
    sheet.expect(
        "archiving is 200",
        &stack.rpc.status("arrangeThread", &archive)?,
        "200",
    );
    sheet.expect(
        "an archived thread is found by default",
        &ids(&query(common)?)?,
        &format!("{t1},{t3},{t2}"),
    );
    sheet.expect(
        "and says it is archived",
        &of(
            &stack.find(common)?,
            &[
                "-r",
                "--arg",
                "t",
                t2,
                ".results[] | select(.thread.id == $t) | .thread.archived",
            ],
        )?,
        "true",
    );
    sheet.expect(
        "archived: exclude leaves it out",
        &ids(&query_and(common, r#"archived: "exclude""#)?)?,
        &format!("{t1},{t3}"),
    );
    sheet.expect(
        "archived: only lists it alone",
        &ids(&query_and(common, r#"archived: "only""#)?)?,
        t2,
    );
    let listed = stack.rpc.call(
        "listThreads",
        &[Arg::Json("limit", "100"), Arg::Text("archived", "include")],
    )?;
    sheet.expect(
        "the results are among what listThreads lists",
        &of(
            &said(listed),
            &[
                "-r",
                "--argjson",
                "ours",
                mine,
                "[.[].id | select(. as $i | $ours | index($i))] | length",
            ],
        )?,
        "4",
    );
    Ok(())
}

/// A fork of thread one; its id.
fn a_fork(stack: &Stack, sheet: &mut Sheet, run: &mut Run) -> Result<String> {
    sheet.say("== a fork: its copied messages are its parent's");
    let [t1, t2, t3, t4] = &run.threads;
    let fork = ordered_id(run.now_ms, 5)?;
    run.mine = json_list(&[t1, t2, t3, t4, &fork])?;
    let body = jq(&["-cn", "--arg", "id", &fork, "{after: 1, id: $id}"], "")?.1;
    let status = stack.rpc.status(
        "forkThread",
        &[Arg::Text("threadId", t1), Arg::Json("body", &body)],
    )?;
    sheet.expect("the fork is created", &status, "200");
    sheet.expect(
        "the words of the parent's message are the parent's, not the fork's",
        &ids_of(&run.mine, &stack.find(&format!("{}one cafe", run.run))?)?,
        t1,
    );
    let spoken = stack.say(
        &fork,
        &format!("Search e2e {}forked words", run.run),
        &stack.agent,
    )?;
    sheet.expect("the fork says another message", &spoken, "200");
    sheet.check(
        stack.done(&fork)?,
        "the fork ends done",
        "the fork never reached done",
    );
    let page = stack.find(&format!("{}forked", run.run))?;
    sheet.expect(
        "its own message finds it",
        &ids_of(&run.mine, &page)?,
        &fork,
    );
    sheet.expect(
        "the hit is a message after the cut",
        &of(
            &page,
            &[
                "-r",
                "--arg",
                "t",
                &fork,
                r#".results[] | select(.thread.id == $t) | .hits[0] | [.field, .role] | join(" ")"#,
            ],
        )?,
        "message person",
    );
    let thread = stack
        .rpc
        .call("getThread", &[Arg::Text("threadId", &fork)])?;
    let cut = taken(&said(thread), &["-r", ".forkedFrom.seq"])?;
    sheet.expect(
        "its seq is after the events it copied",
        &of(
            &page,
            &[
                "-r",
                "--arg",
                "t",
                &fork,
                "--argjson",
                "cut",
                &cut,
                ".results[] | select(.thread.id == $t) | (.hits[0].seq > $cut)",
            ],
        )?,
        "true",
    );
    Ok(fork)
}

/// A search that says its status and, after a space, what jq reads of the answer.
fn status_and(stack: &Stack, body: &str, program: &str) -> Result<String> {
    let reply = stack.search(&stack.rpc, body)?;
    Ok(format!(
        "{} {}",
        reply.status,
        of(&reply.body, &["-c", program])?
    ))
}

fn others_and_syntax(stack: &Stack, sheet: &mut Sheet, run: &Run) -> Result<()> {
    sheet.say("== another person finds none of it");
    let reply = stack.search(&stack.other, &query(&run.common)?)?;
    sheet.expect(
        "the administrator's search of the common word is 200",
        &reply.status,
        "200",
    );
    sheet.expect(
        "and finds nothing",
        &of(&reply.body, &["-r", ".results | length"])?,
        "0",
    );
    let reply = stack.search(&stack.other, &query("Ranked")?)?;
    sheet.expect("nor by a word of a title", &reply.status, "200");
    sheet.expect(
        "none of ours is in what they find",
        &of(
            &reply.body,
            &[
                "-r",
                "--argjson",
                "ours",
                &run.mine,
                "[.results[].thread.id | select(. as $i | $ours | index($i))] | length",
            ],
        )?,
        "0",
    );

    sheet.say("== text that looks like syntax is words");
    for (name, q, want) in [
        ("SQL is words: terms say so", "' OR 1=1 --", r#"200 ["or"]"#),
        ("a tsquery is words", "a:* | b & !c <-> dd", r#"200 ["dd"]"#),
        (
            "quotes and a semicolon are words",
            "\"; DROP TABLE threads; --",
            r#"200 ["drop","table","threads"]"#,
        ),
    ] {
        sheet.expect(name, &status_and(stack, &query(q)?, ".query.terms")?, want);
    }
    sheet.expect(
        "the threads are still found",
        &ids_of(&run.mine, &stack.find(&format!("{}one", run.run))?)?,
        &run.threads[0],
    );
    sheet.expect(
        "a query that keeps no term is 200 with no term",
        &status_and(stack, r#"{"q":"!!"}"#, "[.query.terms, .results]")?,
        "200 [[],[]]",
    );
    Ok(())
}

fn refusals_and_pages(stack: &Stack, sheet: &mut Sheet, run: &Run) -> Result<()> {
    sheet.say("== refusals carry the codes of the contract");
    let search = |body: &str| stack.search(&stack.rpc, body);
    let reply = search(r#"{"q":"  "}"#)?;
    sheet.expect("a blank query is 400", &reply.status, "400");
    sheet.expect(
        "it is query_empty",
        &error_code(&reply.body)?,
        "query_empty",
    );
    let reply = search(&query(&"x".repeat(201))?)?;
    sheet.expect("201 characters are 400", &reply.status, "400");
    sheet.expect(
        "it is query_too_long",
        &error_code(&reply.body)?,
        "query_too_long",
    );
    // The body is typed (`SearchThreadsRequest`) and a member the type does not name is dropped
    // before the handler sees it: the search is the person's own.
    let owner = jq(
        &["-cn", "--arg", "o", &stack.email, r#"{q: "x1", owner: $o}"#],
        "",
    )?
    .1;
    sheet.expect(
        "an owner member is dropped: the search is the person's own (200)",
        &search(&owner)?.status,
        "200",
    );
    sheet.expect(
        "a limit out of range is 400",
        &search(r#"{"q":"xx","limit":51}"#)?.status,
        "400",
    );
    let reply = search(r#"{"q":"xx","cursor":"nonsense"}"#)?;
    sheet.expect("a cursor that is nobody's is 400", &reply.status, "400");
    sheet.expect("it is bad_cursor", &error_code(&reply.body)?, "bad_cursor");
    // No bearer token: the edge or the identity layer answers before the route is reached.
    let body = [Arg::Json("body", r#"{"q":"xx"}"#)];
    sheet.expect(
        "without a sign-in it is 401",
        &stack.nobody.status("searchThreads", &body)?,
        "401",
    );

    sheet.say("== pages: a cursor is for its own request");
    let common = &run.common;
    let page = stack.lookup(&query_and(common, "limit: 1")?)?;
    sheet.expect(
        "a page of one has the newest first and a next",
        &of(
            &page,
            &["-r", r#"[(.results | length), (.next | type)] | join(" ")"#],
        )?,
        "1 string",
    );
    let next = taken(&page, &["-r", ".next"])?;
    let following = |q: &str, filter: &str| -> Result<String> {
        let program = format!("{{q: $q, limit: 1, {filter}cursor: $c}}");
        Ok(jq(&["-cn", "--arg", "q", q, "--arg", "c", &next, &program], "")?.1)
    };
    sheet.expect(
        "the next page goes on from there",
        &of(
            &stack.lookup(&following(common, "")?)?,
            &["-r", ".results | length"],
        )?,
        "1",
    );
    sheet.expect(
        "another query's cursor is 400",
        &search(&following(&format!("{common}x"), "")?)?.status,
        "400",
    );
    sheet.expect(
        "so is one with another filter",
        &search(&following(common, r#"archived: "only", "#)?)?.status,
        "400",
    );
    Ok(())
}

fn deleted_and_limited(stack: &Stack, sheet: &mut Sheet, run: &Run, fork: &str) -> Result<()> {
    sheet.say("== a deleted thread is gone at once");
    let [t1, t2, t3, _] = &run.threads;
    let tide = format!("{}tide", run.run);
    let ids = |q: &str| -> Result<String> { ids_of(&run.mine, &stack.find(q)?) };
    sheet.expect("thread three is found by its words", &ids(&tide)?, t3);
    sheet.expect(
        "deleting it is 200 (204 on the route)",
        &stack
            .rpc
            .status("deleteThread", &[Arg::Text("threadId", t3)])?,
        "200",
    );
    sheet.expect("its words find nothing", &ids(&tide)?, "");
    // The fork has its parent's title, which holds the common word: rank 2, and the newest.
    sheet.expect(
        "nor does the word it shared",
        &ids(&run.common)?,
        &format!("{fork},{t1},{t2}"),
    );

    sheet.say("== a burst is limited: 429 with Retry-After, and nothing else breaks");
    let mut last = String::new();
    let mut limited = "0";
    for _ in 0..60 {
        let body = [Arg::Json("body", r#"{"q":"burst"}"#)];
        let reply = stack.rpc.call("searchThreads", &body)?;
        last = reply.body;
        if reply.status == "429" {
            limited = "1";
            break;
        }
    }
    sheet.expect("a burst of searches is limited", limited, "1");
    sheet.expect(
        "the 429 is rate_limited",
        &error_code(&last)?,
        "rate_limited",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run_with(&env, sheet, Docker::of(vec!["false".into()]))
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"mock-coder"},{"id":"chat"}]"#
            } else if path.ends_with("getThread") {
                r#"{"state":"done","forkedFrom":{"seq":1}}"#
            } else {
                r#"{"results":[],"query":{"terms":[]}}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        assert!(
            sheet.lines.iter().any(|l| l.starts_with(
                "FAIL getConfig says search is served, and what it bounds:"
            )),
            "{:?}",
            sheet.lines
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }
}
