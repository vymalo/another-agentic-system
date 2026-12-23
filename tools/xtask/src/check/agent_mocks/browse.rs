//! `[mock:browse]` (cargo xtask dev e2e browser, ADR 0057): the chat asks the `browser` agent with
//! `ask_agent` and names what the page says, taken from the result ("(not found)" when it did not
//! come back). `mock-browse` is the browser agent's own model: it resets the browser, opens the
//! page the message names, reads it, takes a screenshot on `[mock:shot]` and answers.
//! `[mock:browser-tool]` (cargo xtask dev e2e chat-browser): the chat starts its own sub-agent `browser`
//! with `subagent_start` and names the screenshot the browser kept (adam-rs ADR 0089 C4: a remote
//! subagent's files are not shared). Each turn is played with its SSE twin.

use anyhow::Result;

use super::{Run, TURN_ONLY, chat_system, jqr, msgs, pipe, step, user};

const FB_WITH: &str = r#"[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"ask_agent","parameters":{"type":"object"}}}]"#;
const BT_WITH: &str = r#"[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"subagent_start","parameters":{"type":"object"}}}]"#;

const ANSWER: &str = "I read the page at http://browser-site:8080/. Lighthouse code: PROBE-1. Ships counted in October: 7.";
const PAGE: &str =
    "# Harbour Lighthouse Log\n\nLighthouse code: PROBE-2.\n\nShips counted in October: 9.";
const SHOT: &str = "Shared browser_screenshot-0a1b2c3d.png (12.3 KiB, image/png). To show it in your answer, write ![description](browser_screenshot-0a1b2c3d.png).";
const REPORT: &str = "session 01936f1c-7a2e-7000-8000-00000000004d (browser, \"Read the page and take a screenshot\"): round 1, closed\nreport: done\n     1\tI read the page at http://browser-site:8080/. Lighthouse code: PROBE-3. Ships counted in October: 11. I took a screenshot of it: ![The page, as the browser showed it](browser_screenshot-0a1b2c3d.png).\n     2\t[file `browser_screenshot-0a1b2c3d.png` not included: 12601 bytes, image/png]\n[end: 2 lines]";

pub(super) fn run(r: &mut Run) -> Result<()> {
    asking(r)?;
    browser_model(r)?;
    browser_tool(r)
}

fn asking(r: &mut Run) -> Result<()> {
    let persona = "mock-persona";
    let sys = chat_system()?;
    let br_user =
        user("[mock:browse] What does http://browser-site:8080/ say? @browser please read it.")?;
    let shot_user = user(
        "[mock:browse] [mock:shot] What does http://browser-site:8080/ say? @browser read it and show me.",
    )?;
    let ask = msgs(&[&sys, &br_user]);
    let shot_ask = msgs(&[&sys, &shot_user]);
    let answered = msgs(&[&sys, &br_user, &step("browse-ask-1", "ask_agent", ANSWER)?]);
    let with = Some(FB_WITH);

    let answer = jqr(
        &r.completion(persona, &ask, with)?,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .agent, (.message | startswith("Open http://browser-site:8080/,")), (.message | contains("screenshot")))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:browse]: the first turn asks the browser (ask_agent, browse-ask-1) to open the page the person named",
        &answer,
        "tool_calls | browse-ask-1 | ask_agent | browser | true | false",
    );
    let answer = jqr(
        &r.completion(persona, &shot_ask, with)?,
        r#".message.tool_calls[0].function.arguments | fromjson | [.agent, (.message | contains("Take a screenshot")), (.message | endswith("[mock:shot]"))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:browse] [mock:shot]: the browser is asked for a screenshot too, and passed the marker its model answers on",
        &answer,
        "browser | true | true",
    );
    let answer = jqr(
        &r.completion(persona, &answered, with)?,
        r#"[.finish_reason, (.message.content | contains("Lighthouse code: PROBE-1") and contains("Ships counted in October: 7") and contains("Source: http://browser-site:8080/"))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:browse]: the browser's answer is in, the last turn names what the page says and its URL, from the result",
        &answer,
        "stop | true",
    );
    let unread = msgs(&[
        &sys,
        &br_user,
        &step("browse-ask-1", "ask_agent", "the page did not load")?,
    ]);
    let answer = jqr(
        &r.completion(persona, &unread, with)?,
        r#".message.content | contains("Lighthouse code: (not found)")"#,
    )?;
    r.check(
        "mock-persona [mock:browse]: an answer that is not in the history shows as (not found), never as an invented one",
        &answer,
        "true",
    );
    let answer = jqr(
        &r.completion(persona, &ask, Some(TURN_ONLY))?,
        r#"[.finish_reason, (.message.content | startswith("ask_agent was not offered")), (.message.tool_calls // [] | length)] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:browse]: with no ask_agent among the tools it says the browser was not asked, and calls nothing",
        &answer,
        "stop | true | 0",
    );
    r.twin(
        "mock-persona [mock:browse], ask the browser",
        persona,
        &ask,
        None,
        with,
    )?;
    r.twin(
        "mock-persona [mock:browse] [mock:shot], ask the browser for a screenshot too",
        persona,
        &shot_ask,
        None,
        with,
    )?;
    r.twin(
        "mock-persona [mock:browse], name the answer",
        persona,
        &answered,
        Some(2),
        with,
    )?;
    r.twin(
        "mock-persona [mock:browse], ask_agent not offered",
        persona,
        &ask,
        Some(2),
        Some(TURN_ONLY),
    )
}

fn browser_model(r: &mut Run) -> Result<()> {
    let model = "mock-browse";
    let sys = pipe(
        "jq",
        &[
            "-cn",
            r#"{role: "system", content: "Your name is Browser.\nIn one sentence: I open public web pages for you and say what they show, with their links."}"#,
        ],
        "",
    )?;
    let bm_user =
        user("Open http://browser-site:8080/, read it and tell me what it says, with its URL.")?;
    let shot_user = user(
        "Open http://browser-site:8080/, read it and tell me what it says, with its URL. Take a screenshot of it too. [mock:shot]",
    )?;
    let h1 = format!(
        "{sys}, {bm_user}, {}",
        step(
            "browser-call-1",
            "browser__browser_close",
            "All browser tabs closed."
        )?
    );
    let h2 = format!(
        "{h1}, {}",
        step(
            "browser-call-2",
            "browser__browser_navigate",
            "Navigated to http://browser-site:8080/"
        )?
    );
    let h3 = format!(
        "{h2}, {}",
        step("browser-call-3", "browser__browser_markdown", PAGE)?
    );
    let s3 = format!(
        "{sys}, {shot_user}, {}, {}, {}",
        step("browser-call-1", "browser__browser_close", "x")?,
        step("browser-call-2", "browser__browser_navigate", "x")?,
        step("browser-call-3", "browser__browser_markdown", PAGE)?
    );
    let s4 = format!(
        "{s3}, {}",
        step("browser-call-4", "browser__browser_screenshot", SHOT)?
    );
    let ask = msgs(&[&sys, &bm_user]);
    let id_and_name =
        r#"[.message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")"#;

    let answer = jqr(
        &r.completion(model, &ask, None)?,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, .message.tool_calls[0].function.arguments] | join(" | ")"#,
    )?;
    r.check(
        "mock-browse: a message that names a page starts with a reset (browser__browser_close, browser-call-1)",
        &answer,
        "tool_calls | browser-call-1 | browser__browser_close | {}",
    );
    let answer = jqr(
        &r.completion(model, &msgs(&[&h1]), None)?,
        r#"[.message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .url)] | join(" | ")"#,
    )?;
    r.check(
        "mock-browse: then it opens the page the message names (browser__browser_navigate, browser-call-2)",
        &answer,
        "browser-call-2 | browser__browser_navigate | http://browser-site:8080/",
    );
    let other = msgs(&[
        &sys,
        &user("Open http://browser-site:8080/notes.html please.")?,
        &step("browser-call-1", "browser__browser_close", "x")?,
    ]);
    let answer = jqr(
        &r.completion(model, &other, None)?,
        ".message.tool_calls[0].function.arguments | fromjson | .url",
    )?;
    r.check(
        "mock-browse: a page on another path of the site is the one it opens",
        &answer,
        "http://browser-site:8080/notes.html",
    );
    let answer = jqr(&r.completion(model, &msgs(&[&h2]), None)?, id_and_name)?;
    r.check(
        "mock-browse: then it reads the page as Markdown (browser__browser_markdown, browser-call-3)",
        &answer,
        "browser-call-3 | browser__browser_markdown",
    );
    let answer = jqr(
        &r.completion(model, &msgs(&[&h3]), None)?,
        r#"[.finish_reason, .message.content] | join(" | ")"#,
    )?;
    r.check(
        "mock-browse: then it answers with what the page says and its URL, from the result",
        &answer,
        "stop | I read the page at http://browser-site:8080/. Lighthouse code: PROBE-2. Ships counted in October: 9.",
    );
    let answer = jqr(&r.completion(model, &msgs(&[&s3]), None)?, id_and_name)?;
    r.check(
        "mock-browse [mock:shot]: once the page is read it takes a screenshot (browser__browser_screenshot, browser-call-4)",
        &answer,
        "browser-call-4 | browser__browser_screenshot",
    );
    let answer = jqr(
        &r.completion(model, &msgs(&[&s4]), None)?,
        r#"[.finish_reason, (.message.content | contains("Lighthouse code: PROBE-2") and contains("](browser_screenshot-0a1b2c3d.png)."))] | join(" | ")"#,
    )?;
    r.check(
        "mock-browse [mock:shot]: then it answers, and shows the screenshot by the file name the shared line gave (adam-rs ADR 0033)",
        &answer,
        "stop | true",
    );
    let undescribed = msgs(&[
        &s3,
        &step(
            "browser-call-4",
            "browser__browser_screenshot",
            "[image not included: image/png]",
        )?,
    ]);
    let answer = jqr(
        &r.completion(model, &undescribed, None)?,
        r#".message.content | contains("](no-screenshot-was-shared.png)")"#,
    )?;
    r.check(
        "mock-browse [mock:shot]: a picture that was not shared (described only) is named as such, never as an invented file",
        &answer,
        "true",
    );
    let unread = msgs(&[
        &h2,
        &step(
            "browser-call-3",
            "browser__browser_markdown",
            "Error: Network error",
        )?,
    ]);
    let answer = jqr(
        &r.completion(model, &unread, None)?,
        r#".message.content | contains("Lighthouse code: (not found)")"#,
    )?;
    r.check(
        "mock-browse: a page that did not read shows as (not found), never as an invented one",
        &answer,
        "true",
    );
    let nothing = msgs(&[&sys, &user("hi")?]);
    let answer = jqr(
        &r.completion(model, &nothing, None)?,
        r#"[.finish_reason, (.message.content | startswith("Give me the address of a public page")), (.message.tool_calls // [] | length)] | join(" | ")"#,
    )?;
    r.check(
        "mock-browse: a message that names no page is asked for one, and nothing is called",
        &answer,
        "stop | true | 0",
    );
    r.twin("mock-browse, reset", model, &ask, None, None)?;
    r.twin(
        "mock-browse, open the page",
        model,
        &msgs(&[&h1]),
        None,
        None,
    )?;
    r.twin("mock-browse, read it", model, &msgs(&[&h2]), None, None)?;
    r.twin(
        "mock-browse, the answer",
        model,
        &msgs(&[&h3]),
        Some(2),
        None,
    )?;
    r.twin(
        "mock-browse [mock:shot], the screenshot",
        model,
        &msgs(&[&s3]),
        None,
        None,
    )?;
    r.twin(
        "mock-browse [mock:shot], the answer",
        model,
        &msgs(&[&s4]),
        Some(2),
        None,
    )?;
    r.twin("mock-browse, no page", model, &nothing, Some(2), None)
}

fn browser_tool(r: &mut Run) -> Result<()> {
    let persona = "mock-persona";
    let sys = chat_system()?;
    let bt_user = user(
        "[mock:browse] [mock:browser-tool] [mock:shot] What does http://browser-site:8080/ look like? Ask the browser and show me.",
    )?;
    let ask = msgs(&[&sys, &bt_user]);
    let h1 = format!(
        "{sys}, {bt_user}, {}",
        step("browser-sub-1", "subagent_start", REPORT)?
    );
    let with = Some(BT_WITH);

    let answer = jqr(
        &r.completion(persona, &ask, with)?,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .agent, (.wait | tostring), (.prompt | startswith("Open http://browser-site:8080/,")), (.prompt | contains("Take a screenshot")), (.prompt | endswith("[mock:shot]")))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:browser-tool]: the first turn starts the chat's own sub-agent browser (browser-sub-1) and waits, for the page the person named, with a screenshot",
        &answer,
        "tool_calls | browser-sub-1 | subagent_start | browser | true | true | true | true",
    );
    let answer = jqr(
        &r.completion(persona, &msgs(&[&h1]), with)?,
        r#"[.finish_reason, (.message.content | contains("Lighthouse code: PROBE-3") and contains("Ships counted in October: 11") and contains("Source: http://browser-site:8080/") and contains("browser_screenshot-0a1b2c3d.png") and (contains("](") | not))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:browser-tool]: the browser's report is in, the last turn names the page's words and URL and the screenshot the browser kept, and shows no picture",
        &answer,
        "stop | true",
    );
    let bare = msgs(&[
        &sys,
        &bt_user,
        &step(
            "browser-sub-1",
            "subagent_start",
            "report: done. I read the page.",
        )?,
    ]);
    let answer = jqr(
        &r.completion(persona, &bare, with)?,
        r#".message.content | contains("(no screenshot named)")"#,
    )?;
    r.check(
        "mock-persona [mock:browser-tool]: a report that names no screenshot is said as such, never an invented file",
        &answer,
        "true",
    );
    let answer = jqr(
        &r.completion(persona, &ask, Some(TURN_ONLY))?,
        r#"[.finish_reason, (.message.content | startswith("ask_agent was not offered")), (.message.tool_calls // [] | length)] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:browser-tool]: without subagent_start (the stack without the override) the browse script says ask_agent was not offered, and calls nothing",
        &answer,
        "stop | true | 0",
    );
    r.twin(
        "mock-persona [mock:browser-tool], start the sub-agent",
        persona,
        &ask,
        None,
        with,
    )?;
    r.twin(
        "mock-persona [mock:browser-tool], name the answer and the screenshot the browser kept",
        persona,
        &msgs(&[&h1]),
        Some(2),
        with,
    )
}
