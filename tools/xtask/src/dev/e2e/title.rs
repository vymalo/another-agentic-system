//! The orchestrator's own model call (ADR 0005, MVP slice 6): after the agent's first reply the
//! thread is given a short title by a model, and a person's rename is final.
//!
//! `cargo xtask dev e2e title` needs the `app` profile. The model is `mock-title` on the WireMock
//! `mock-model` (dev/wiremock/model/mappings/title.json): it titles every conversation "Mock thread
//! title", says NONE when the conversation holds `[mock:untitled]`, fails with a 500 when it holds
//! `[mock:title-error]`, answers in Chinese the first time it is asked about one that holds
//! `[mock:title-chinese]` and always for one that holds `[mock:title-zh]`. The agent is the `chat` of
//! dev/agents. The orchestrator's model calls carry the person's signed prompt and make none for a
//! thread whose latest message has none (ADR 0123): the runs are sent as the signing client, with the
//! envelope of dev/prompt-envelope.py.
//!
//! The checks:
//! * "hi": the thread ends `done`, then its title becomes "Mock thread title" (the sidebar's list and
//!   the last STATE_SNAPSHOT say so), the log has one `thread_titled` of the orchestrator, and the
//!   model was asked once, with the conversation in a fence as data, the instruction for a 3 to 6 word
//!   title, the signature headers and no `Authorization`;
//! * `[mock:untitled] hi` and `[mock:title-error] hi` keep the first words of the first message;
//! * a title in a script the person never wrote is declined, and the model is asked again with the
//!   language named last; one in the person's own script is kept;
//! * a rename then another message: the title stays, and the model is not asked again.
//!
//! It EMPTIES the request journal of `mock-model` first and resets its scenarios (the Chinese answer
//! is given once). Variables: `BASE_URL`, `EDGE_PORT` (8080), `AUTH_EMAIL`, `MOCK_MODEL_URL`,
//! `MOCK_MODEL_PORT` (8094), `TIMEOUT` (120, the seconds to wait for a thread to stop or a title to
//! appear), `RPC_TIMEOUT` (60).

use std::path::Path;

use anyhow::Result;

use super::rpc::Arg;
use super::utility::{Stack, unknown};
use super::{Env, Sheet, fetch, finished, head, jq, jq_or, jqr, uuid};

const WANT: &str = "Mock thread title";
/// What mock-title was asked, one JSON body each, oldest first.
const ASKS: &str = r#".requests | sort_by(.request.loggedDate) | .[].request.body | fromjson? | select(.model == "mock-title")"#;

/// `jq -rs <program>` over JSON documents, one a line.
fn slurp(program: &str, lines: &[String]) -> Result<String> {
    Ok(jq(&["-r", "-s", program], &lines.join("\n"))?.1)
}

/// The `input` of the `n`-th (from 0) of `lines`.
fn input_of(lines: &[String], n: usize) -> Result<String> {
    slurp(&format!(r#".[{n}] | (.input // "")"#), lines)
}

/// The last line of the `input` of the `n`-th (from 0) of `lines`.
fn last_line(lines: &[String], n: usize) -> Result<String> {
    slurp(
        &format!(r#".[{n}] | (.input // "") | split("\n") | map(select(length > 0)) | last"#),
        lines,
    )
}

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    finished(sheet, body, "title e2e")
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let stack = Stack::of(env, root)?;
    if !stack.reset(sheet)? {
        return Ok(());
    }
    let Some(a) = the_first_title(&stack, sheet)? else {
        return Ok(());
    };
    let Some(b) = no_topic_yet(&stack, sheet)? else {
        return Ok(());
    };
    if !a_failing_model(&stack, sheet)?
        || !a_script_never_written(&stack, sheet)?
        || !the_persons_own_script(&stack, sheet)?
    {
        return Ok(());
    }
    a_rename_is_final(&stack, sheet, &[a, b])
}

/// A thread is titled by the model after the agent's first reply.
fn the_first_title(config: &Stack, sheet: &mut Sheet) -> Result<Option<String>> {
    let a = uuid()?;
    sheet.say(format!("thread {a} (hi)"));
    let (code, reply) = config.say(&a, "hi")?;
    if code != "200" {
        sheet.bad(&format!(
            "runAgent chat answered HTTP {}: {}",
            if code.is_empty() { "none" } else { &code },
            head(&reply.error, 300).trim_end_matches('\n')
        ));
        return Ok(None);
    }
    let state = config.state(&a)?;
    sheet.check(
        state == "done",
        "hi: the thread ended done (the chat answered)",
        &format!("hi: the thread ended '{}', want done", unknown(&state)),
    );
    if config.wait_member(&a, "title", WANT)? {
        sheet.ok("hi: the thread's title became \"Mock thread title\"");
    } else {
        let title = config.member(&a, "title")?;
        sheet.bad(&format!(
            "hi: the title is \"{title}\" after at most {}s, want \"Mock thread title\" (the orchestrator needs ORCH_TITLE_MODEL and ORCH_MODEL_BASE_URL: compose.yaml)",
            config.timeout
        ));
    }
    let listed = config.sidebar(&a, r#".[] | select(.id == $id) | .title"#)?;
    sheet.check(
        listed == WANT,
        "hi: the thread list (the sidebar) says the new title",
        &format!("hi: the thread list says \"{listed}\""),
    );
    let events = config.rpc.log_of(&a)?;
    let last = jqr(
        r#"[.[] | select(.type == "STATE_SNAPSHOT") | .snapshot.thread.title] | last // empty"#,
        &events,
    )?;
    sheet.check(
        last == WANT,
        "hi: the AG-UI stream's last STATE_SNAPSHOT carries the title (the screen's header)",
        &format!("hi: the last STATE_SNAPSHOT says \"{last}\""),
    );
    let export = config.rpc.export(&a)?.body;
    let titled = jq(
        &[
            "-c",
            r#"[.events[] | select(.kind == "thread_titled")] | map({title: .data.title, source: .data.source, by: .actor.name}) "#,
        ],
        &export,
    )?
    .1;
    sheet.check(
        titled == r#"[{"title":"Mock thread title","source":"model","by":"orchestrator"}]"#,
        "hi: the log has one thread_titled, written by the orchestrator, source model",
        &format!("hi: the log's thread_titled events: {titled}"),
    );
    the_first_ask(config, sheet)?;
    Ok(Some(a))
}

fn the_first_ask(config: &Stack, sheet: &mut Sheet) -> Result<()> {
    let n = config.requests(ASKS)?.len();
    sheet.check(
        n == 1,
        "hi: mock-model was asked once",
        &format!("hi: mock-model was asked {n} times, want 1"),
    );
    let requests = config.requests(ASKS)?;
    let prompt = slurp(r#".[0] | (.instructions // "")"#, &requests)?;
    let user = input_of(&config.requests(ASKS)?, 0)?;
    sheet.check(
        prompt.contains("3 to 6 word title"),
        "hi: the instruction asks for a 3 to 6 word title",
        &format!("hi: the instruction is: {prompt}"),
    );
    let fenced = user
        .find("conversation")
        .is_some_and(|at| user[at + "conversation".len()..].contains("user: hi"));
    sheet.check(
        fenced,
        "hi: the conversation is shown as data, in a fence (user: hi)",
        &format!("hi: the model was shown: {user}"),
    );
    // The call is the orchestrator's own and carries the person's signed prompt, not a key
    // (ADR 0123): the envelope and the binding of the message it titles, and no `Authorization`.
    let journal = fetch(&format!("{}/__admin/requests", config.model))?;
    let headers = jq(
        &[
            "-c",
            r#"[.requests | sort_by(.request.loggedDate) | .[].request | select((.body | fromjson? | .model) == "mock-title")][0].headers
         | with_entries(.key |= ascii_downcase) | {envelope: has("prompt-user-signature"), binding: has("prompt-binding"), key: has("authorization")}"#,
        ],
        &journal,
    )?
    .1;
    sheet.check(
        headers == r#"{"envelope":true,"binding":true,"key":false}"#,
        "hi: the call carries Prompt-User-Signature and Prompt-Binding and no Authorization",
        &format!("hi: the call's headers: {headers}"),
    );
    Ok(())
}

/// A model with no topic yet: the first words stay.
fn no_topic_yet(config: &Stack, sheet: &mut Sheet) -> Result<Option<String>> {
    let text = "[mock:untitled] hi";
    let Some(b) = config.a_thread(sheet, "untitled", text, text)? else {
        return Ok(None);
    };
    config.wait_holding(ASKS, "mock:untitled", 1)?;
    std::thread::sleep(config.settle * 2);
    sheet.check(
        !config.holding(ASKS, "mock:untitled")?.is_empty(),
        "untitled: the model was asked, and said NONE",
        "untitled: the model was never asked",
    );
    let title = config.member(&b, "title")?;
    sheet.check(
        title == text,
        "untitled: the thread keeps the first words of its first message",
        &format!("untitled: the title is \"{title}\", want the first message"),
    );
    Ok(Some(b))
}

/// A model that fails: nothing fails.
fn a_failing_model(config: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let text = "[mock:title-error] hi";
    let Some(c) = config.a_thread(sheet, "title-error", text, text)? else {
        return Ok(false);
    };
    config.wait_holding(ASKS, "mock:title-error", 3)?;
    let n = config.holding(ASKS, "mock:title-error")?.len();
    sheet.check(
        n == 3,
        "title-error: the model was asked three times (a failing model is retried a little, then given up on)",
        &format!("title-error: the model was asked {n} times, want 3"),
    );
    std::thread::sleep(config.settle * 2);
    let title = config.member(&c, "title")?;
    sheet.check(
        title == text,
        "title-error: the thread keeps the first words of its first message",
        &format!("title-error: the title is \"{title}\""),
    );
    let export = config.rpc.export(&c)?.body;
    let errors = jq_or(
        r#"[.events[] | select(.kind == "error")] | length"#,
        &export,
        "?",
    )?;
    sheet.check(
        errors == "0",
        "title-error: nothing failed in the thread's log (no error event)",
        &format!("title-error: the log has {errors} error events"),
    );
    Ok(true)
}

/// A title in a script the person did not write is declined, and the next ask names the language.
fn a_script_never_written(config: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let Some(d) = config.a_thread(
        sheet,
        "chinese",
        "[mock:title-chinese], English",
        "[mock:title-chinese] Please fix the login page and the redirect to the dashboard",
    )?
    else {
        return Ok(false);
    };
    if config.wait_member(&d, "title", WANT)? {
        sheet.ok("chinese: the thread's title is the model's second answer (\"Mock thread title\"), not its Chinese one");
    } else {
        let title = config.member(&d, "title")?;
        sheet.bad(&format!(
            "chinese: the title is \"{title}\" after at most {}s, want \"Mock thread title\"",
            config.timeout
        ));
    }
    let marker = "mock:title-chinese";
    let n = config.holding(ASKS, marker)?.len();
    sheet.check(
        n == 2,
        "chinese: the model was asked twice (the Chinese title was declined, then asked again)",
        &format!("chinese: the model was asked {n} times, want 2"),
    );
    let first = last_line(&config.holding(ASKS, marker)?, 0)?;
    let second = last_line(&config.holding(ASKS, marker)?, 1)?;
    let english = "Write the title in English.";
    sheet.check(
        first == english,
        &format!("chinese: the first ask names the language last (\"{first}\")"),
        &format!("chinese: the last line of the first ask is \"{first}\", want \"{english}\""),
    );
    sheet.check(
        second == english,
        &format!("chinese: the second ask names the language last again (\"{second}\")"),
        &format!("chinese: the last line of the second ask is \"{second}\", want \"{english}\""),
    );
    let retry = input_of(&config.holding(ASKS, marker)?, 1)?;
    sheet.check(
        retry.contains("script the person did not write in"),
        "chinese: the second ask says what was wrong with the first answer",
        &format!("chinese: the second ask is: {retry}"),
    );
    let export = config.rpc.export(&d)?.body;
    let titled = jq(
        &[
            "-c",
            r#"[.events[] | select(.kind == "thread_titled") | .data.title]"#,
        ],
        &export,
    )?
    .1;
    sheet.check(
        titled == r#"["Mock thread title"]"#,
        "chinese: the log has one thread_titled, and the Chinese title is in none",
        &format!("chinese: the log's titles: {titled}"),
    );
    Ok(true)
}

/// A title in the person's own script is kept.
fn the_persons_own_script(config: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let Some(e) = config.a_thread(
        sheet,
        "zh",
        "[mock:title-zh], Chinese",
        "[mock:title-zh] 请修复登录页面的重定向问题",
    )?
    else {
        return Ok(false);
    };
    if config.wait_member(&e, "title", "登录页面修复")? {
        sheet.ok("zh: the Chinese conversation keeps its Chinese title");
    } else {
        let title = config.member(&e, "title")?;
        sheet.bad(&format!(
            "zh: the title is \"{title}\" after at most {}s, want \"登录页面修复\"",
            config.timeout
        ));
    }
    let n = config.holding(ASKS, "mock:title-zh")?.len();
    sheet.check(
        n == 1,
        "zh: the model was asked once",
        &format!("zh: the model was asked {n} times, want 1"),
    );
    let last = last_line(&config.holding(ASKS, "mock:title-zh")?, 0)?;
    sheet.check(
        last == "Write the title in Chinese.",
        &format!("zh: the ask names the language last (\"{last}\")"),
        &format!("zh: the last line of the ask is \"{last}\""),
    );
    Ok(true)
}

/// A person's title is final.
fn a_rename_is_final(config: &Stack, sheet: &mut Sheet, threads: &[String]) -> Result<()> {
    let before = config.requests(ASKS)?.len();
    for t in threads {
        let renamed = config.rpc.call(
            "patchThread",
            &[
                Arg::Text("threadId", t),
                Arg::Json("body", r#"{"title":"My own title"}"#),
            ],
        )?;
        if renamed.ok() {
            sheet.check(
                jqr(".title", &renamed.body)? == "My own title",
                &format!("rename {t}: PATCH answered the thread with the new title"),
                &format!("rename {t}: PATCH answered {}", renamed.body),
            );
        } else {
            sheet.bad(&format!(
                "rename {t}: PATCH failed: {} {}",
                head(&renamed.error, 300).trim_end_matches('\n'),
                renamed.body
            ));
        }
        if !config.sent(sheet, t, "and one more thing", false)? {
            continue;
        }
        let state = config.state(t)?;
        sheet.check(
            state == "done",
            &format!("rename {t}: the next message was answered (done)"),
            &format!("rename {t}: the thread ended '{}'", unknown(&state)),
        );
    }
    std::thread::sleep(config.settle * 4);
    let after = config.requests(ASKS)?.len();
    sheet.check(
        after == before,
        &format!("renamed threads: the model was not asked again ({after} requests in all)"),
        &format!("renamed threads: the model was asked {before}->{after} times"),
    );
    for t in threads {
        let title = config.member(t, "title")?;
        sheet.check(
            title == "My own title",
            &format!("renamed {t}: the person's title stays"),
            &format!("renamed {t}: the title is \"{title}\""),
        );
    }
    config.unmatched(sheet)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn env(base: &str) -> Env {
        Env::of(&[
            ("BASE_URL", base),
            ("MOCK_MODEL_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "2"),
        ])
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| (500, "{}".into()))?;
        let mut sheet = Sheet::new();
        assert_eq!(run(&env(&base), &root(), &mut sheet)?, 1);
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("title e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        // A run and the waits: the journal has the fixed 30 s of its curl.
        let root = root();
        let stack = Stack::of(&env(&silent()?), &root)?;
        let started = Instant::now();
        assert_eq!(stack.say("t", "hi")?.0, "000");
        assert_eq!(stack.state("t")?, "");
        assert!(!stack.wait_member("t", "title", WANT)?);
        assert!(started.elapsed().as_secs() < 12, "{:?}", started.elapsed());
        Ok(())
    }
}
