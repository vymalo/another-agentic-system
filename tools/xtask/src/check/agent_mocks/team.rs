//! `[mock:football]` (cargo xtask dev e2e mentions): with `ask_agent` offered the chat asks the three agents
//! the person mentioned, one call a turn, and the last turn names the three answers from the results
//! (a result that did not go back shows as "(missing)"). `[mock:team-read]` and
//! `[mock:team-summary]` (cargo xtask dev e2e team-lead): the lead of a team reads the steps of its thread
//! 30 times with `read_thread` and asks for the summary (`(no summary)` when the result has none).
//! `[mock:option-code]` (cargo xtask dev e2e questions): the lead asks a question whose options have a
//! `code`. Each turn is played with its SSE twin.

use anyhow::Result;

use super::{Run, TURN_ONLY, call, chat_system, jqr, msgs, pipe, result, step, system, user};

const FB_WITH: &str = r#"[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"ask_agent","parameters":{"type":"object"}}}]"#;
const TL_WITH: &str = r#"[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"read_thread","parameters":{"type":"object"}}}]"#;

const QUESTIONS_WITH: &str = r#"[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"questions","parameters":{"type":"object"}}}]"#;

const DATA: &str = "Data: probe seasons (probe.csv).";
const PICTURES: &str = "Pictures: probe photographs, https://example.org/probe.jpg.";
const PLOT: &str = "Plot: probe figure in probe.png.";

/// Runs a jq filter that takes `--arg`s over the answer of a turn.
fn jq_with(input: &str, args: &[(&str, &str)], filter: &str) -> Result<String> {
    let mut all = vec!["-r"];
    for (name, value) in args {
        all.extend(["--arg", name, value]);
    }
    all.push(filter);
    pipe("jq", &all, input)
}

pub(super) fn run(r: &mut Run) -> Result<()> {
    football(r)?;
    team_lead(r)?;
    option_code(r)
}

fn option_code(r: &mut Run) -> Result<()> {
    let lead = "mock-team-lead";
    let sys = system("Lead", "I lead a team")?;
    let person = user("Make the download survive. [mock:option-code]")?;
    let ask = msgs(&[&sys, &person]);
    let back = msgs(&[
        &sys,
        &person,
        &step(
            "option-code-call-1",
            "questions",
            "Which fix?: Fail at once",
        )?,
    ]);
    let with = Some(QUESTIONS_WITH);
    let answer = jqr(
        &r.completion(lead, &ask, with)?,
        r#"[.finish_reason, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .questions[0].options | map(has("code")) | all | tostring)] | join(" | ")"#,
    )?;
    r.check(
        "mock-team-lead [mock:option-code]: the lead asks one question, and both options have a code",
        &answer,
        "tool_calls | questions | true",
    );
    let answer = jqr(
        &r.completion(lead, &back, with)?,
        r#"[.finish_reason, (.message.tool_calls // [] | length)] | join(" | ")"#,
    )?;
    r.check(
        "mock-team-lead [mock:option-code]: the answer is back: the lead ends, and asks nothing more",
        &answer,
        "stop | 0",
    );
    r.twin(
        "mock-team-lead [mock:option-code], ask",
        lead,
        &ask,
        None,
        with,
    )?;
    r.twin(
        "mock-team-lead [mock:option-code], answered",
        lead,
        &back,
        None,
        with,
    )
}

fn football(r: &mut Run) -> Result<()> {
    let sys = chat_system()?;
    let persona = "mock-persona";
    let fb_user = user(
        "Help me understand football in Europe from 2011 till 2019. @researcher first, @browser pictures, then @coder plots. [mock:football]",
    )?;
    let h1 = format!(
        "{sys}, {fb_user}, {}",
        step("fb-call-1", "ask_agent", DATA)?
    );
    let h2 = format!("{h1}, {}", step("fb-call-2", "ask_agent", PICTURES)?);
    let h3 = format!("{h2}, {}", step("fb-call-3", "ask_agent", PLOT)?);
    let ask = msgs(&[&sys, &fb_user]);
    let turn1 = r.completion(persona, &ask, Some(FB_WITH))?;
    let answer = jqr(
        &turn1,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .agent)] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:football]: the first turn asks the researcher (ask_agent, fb-call-1)",
        &answer,
        "tool_calls | fb-call-1 | ask_agent | mock-researcher",
    );
    let answer = jqr(
        &turn1,
        r#".message.tool_calls[0].function.arguments | fromjson | [(keys | join(",")), (.message | startswith("Find data on football"))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:football]: the arguments are exactly agent and message, and the message is a request, not a marker",
        &answer,
        "agent,message | true",
    );
    let next = r#"[.finish_reason, .message.tool_calls[0].id, (.message.tool_calls[0].function.arguments | fromjson | .agent)] | join(" | ")"#;
    let turn2 = r.completion(persona, &msgs(&[&h1]), Some(FB_WITH))?;
    let answer = jqr(&turn2, next)?;
    r.check(
        "mock-persona [mock:football]: the researcher's result is in, the second turn asks the browser (fb-call-2)",
        &answer,
        "tool_calls | fb-call-2 | mock-browser",
    );
    let turn3 = r.completion(persona, &msgs(&[&h2]), Some(FB_WITH))?;
    let answer = jqr(&turn3, next)?;
    r.check(
        "mock-persona [mock:football]: the browser's result is in, the third turn asks the coder (fb-call-3)",
        &answer,
        "tool_calls | fb-call-3 | mock-coder",
    );
    let answer = jq_with(
        &turn3,
        &[("d", DATA), ("p", PICTURES)],
        r#".message.tool_calls[0].function.arguments | fromjson | .message | [contains($d), contains($p), endswith("[mock:football]")] | join(" ")"#,
    )?;
    r.check(
        "mock-persona [mock:football]: the message to the coder carries the researcher's and the browser's answers and the marker its mock answers on",
        &answer,
        "true true true",
    );
    let answer = jq_with(
        &r.completion(persona, &msgs(&[&h3]), Some(FB_WITH))?,
        &[("d", DATA), ("p", PICTURES), ("l", PLOT)],
        r#"[.finish_reason, (.message.content | contains($d) and contains($p) and contains($l))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:football]: the last turn says all three answers, from the results",
        &answer,
        "stop | true",
    );
    let nothing = step("fb-call-3", "ask_agent", "nothing useful")?;
    let answer = jqr(
        &r.completion(persona, &msgs(&[&h2, &nothing]), Some(FB_WITH))?,
        r#".message.content | contains("Plot: (missing)")"#,
    )?;
    r.check(
        "mock-persona [mock:football]: an answer that is not in the history shows as (missing), never as an invented one",
        &answer,
        "true",
    );
    let answer = jqr(
        &r.completion(persona, &ask, Some(TURN_ONLY))?,
        r#"[.finish_reason, (.message.content | startswith("ask_agent was not offered")), (.message.tool_calls // [] | length)] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:football]: with no ask_agent among the tools it says nobody was asked, and calls nothing",
        &answer,
        "stop | true | 0",
    );
    let with = Some(FB_WITH);
    r.twin(
        "mock-persona [mock:football], ask the researcher",
        persona,
        &ask,
        None,
        with,
    )?;
    r.twin(
        "mock-persona [mock:football], ask the browser",
        persona,
        &msgs(&[&h1]),
        None,
        with,
    )?;
    r.twin(
        "mock-persona [mock:football], ask the coder with both answers",
        persona,
        &msgs(&[&h2]),
        None,
        with,
    )?;
    r.twin(
        "mock-persona [mock:football], the three answers",
        persona,
        &msgs(&[&h3]),
        Some(2),
        with,
    )?;
    r.twin(
        "mock-persona [mock:football], ask_agent not offered",
        persona,
        &ask,
        Some(2),
        Some(TURN_ONLY),
    )
}

fn team_lead(r: &mut Run) -> Result<()> {
    let lead = "mock-team-lead";
    let sys = system("Lead", "I lead a team")?;
    let read = user("Read the thread. [mock:team-read]")?;
    let sum_user = user("Summarise the thread. [mock:team-summary]")?;
    let pieces = r#"{"pieces":[]}"#;
    let h1 = format!("{sys}, {read}, {}", step("tl-1", "read_thread", pieces)?);
    let mut h29 = format!("{sys}, {read}");
    for n in 1..=29 {
        let id = format!("tl-{n}");
        h29 = format!(
            "{h29}, {}, {}",
            call(&id, "read_thread")?,
            result(&id, pieces)?
        );
    }
    let h30 = format!("{h29}, {}", step("tl-30", "read_thread", pieces)?);
    let ask = msgs(&[&sys, &read]);
    let with = Some(TL_WITH);

    let answer = jqr(
        &r.completion(lead, &ask, with)?,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .include)] | join(" | ")"#,
    )?;
    r.check(
        "mock-team-lead [mock:team-read]: the first turn reads the steps (read_thread, tl-1)",
        &answer,
        "tool_calls | tl-1 | read_thread | steps",
    );
    let turn = r#"[.finish_reason, .message.tool_calls[0].id] | join(" | ")"#;
    let answer = jqr(&r.completion(lead, &msgs(&[&h1]), with)?, turn)?;
    r.check(
        "mock-team-lead [mock:team-read]: the result of tl-1 is in, the next turn is tl-2",
        &answer,
        "tool_calls | tl-2",
    );
    let answer = jqr(&r.completion(lead, &msgs(&[&h29]), with)?, turn)?;
    r.check(
        "mock-team-lead [mock:team-read]: the result of tl-29 is in, the next turn is tl-30",
        &answer,
        "tool_calls | tl-30",
    );
    let answer = jqr(
        &r.completion(lead, &msgs(&[&h30]), with)?,
        r#"[.finish_reason, (.message.content | contains("30 times")), (.message.tool_calls // [] | length)] | join(" | ")"#,
    )?;
    r.check(
        "mock-team-lead [mock:team-read]: the result of tl-30 is in, it says it read 30 times and calls nothing",
        &answer,
        "stop | true | 0",
    );
    let answer = jqr(
        &r.completion(lead, &ask, Some(TURN_ONLY))?,
        r#"[.finish_reason, (.message.content | startswith("read_thread was not offered")), (.message.tool_calls // [] | length)] | join(" | ")"#,
    )?;
    r.check(
        "mock-team-lead [mock:team-read]: with no read_thread among the tools it says so, and calls nothing",
        &answer,
        "stop | true | 0",
    );
    let sum_ask = msgs(&[&h30, &sum_user]);
    let answer = jqr(
        &r.completion(lead, &sum_ask, with)?,
        r#"[.finish_reason, .message.tool_calls[0].id, (.message.tool_calls[0].function.arguments | fromjson | .include)] | join(" | ")"#,
    )?;
    r.check(
        "mock-team-lead [mock:team-summary]: the message asks for the summary, even after the steps were read (tl-sum)",
        &answer,
        "tool_calls | tl-sum | summary",
    );
    let sum_h = format!("{h30}, {sum_user}, {}", call("tl-sum", "read_thread")?);
    let summary = result(
        "tl-sum",
        r#"{"summary":{"text":"Mock thread description."}}"#,
    )?;
    let answer = jqr(
        &r.completion(lead, &msgs(&[&sum_h, &summary]), with)?,
        r#"[.finish_reason, (.message.content | contains("The summary says: Mock thread description."))] | join(" | ")"#,
    )?;
    r.check(
        "mock-team-lead [mock:team-summary]: the summary is in, it says what the result holds",
        &answer,
        "stop | true",
    );
    let short = result("tl-sum", "this thread is too short to summarise")?;
    let answer = jqr(
        &r.completion(lead, &msgs(&[&sum_h, &short]), with)?,
        r#".message.content | contains("(no summary)")"#,
    )?;
    r.check(
        "mock-team-lead [mock:team-summary]: a result with no summary shows as (no summary), never as an invented one",
        &answer,
        "true",
    );
    r.twin(
        "mock-team-lead [mock:team-read], the first read",
        lead,
        &ask,
        None,
        with,
    )?;
    r.twin(
        "mock-team-lead [mock:team-read], a later read",
        lead,
        &msgs(&[&h1]),
        None,
        with,
    )?;
    r.twin(
        "mock-team-lead [mock:team-read], the end",
        lead,
        &msgs(&[&h30]),
        Some(1),
        with,
    )?;
    r.twin(
        "mock-team-lead [mock:team-read], read_thread not offered",
        lead,
        &ask,
        Some(1),
        Some(TURN_ONLY),
    )?;
    r.twin(
        "mock-team-lead [mock:team-summary], ask for the summary",
        lead,
        &sum_ask,
        None,
        with,
    )?;
    r.twin(
        "mock-team-lead [mock:team-summary], the summary",
        lead,
        &msgs(&[&sum_h, &summary]),
        Some(1),
        with,
    )
}
