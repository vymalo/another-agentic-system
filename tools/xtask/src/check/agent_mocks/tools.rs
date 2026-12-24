//! `[mock:websearch]` (cargo xtask dev e2e tools), `[mock:own-search]` (cargo xtask dev e2e user-tools-relay,
//! ADR 0046), `[mock:window]` (cargo xtask dev e2e windows), and the SSE twins of the scripts so far.
//!
//! The search scripts read the functions the agent offers the model. With the relayed tool of the
//! thread's endpoint among them (`websearch__web_search`, or a person's own
//! `u-<ten characters>__web_search`) the model calls it, once the result is in it names the first
//! link, and without it it says that no search is attached, whatever the history holds. Since
//! adam-rs ADR 0097 decision 4 the tools array of a run is fixed at its first call, so a call to a
//! detached tool is refused, and the refusal gets the same answer as a tool that is not offered.

use anyhow::Result;

use super::{
    Run, TURN_ONLY, assistant, chat_system, events, jq, jqr, msgs, pipe, step, system, user,
};

const WS_WITH: &str = r#"[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"websearch__web_search","parameters":{"type":"object"}}}]"#;
const RESULTS: &str = "1. A (mock) — https://example.org/mock-search/world-cup-2014\n   Germany won\n2. B — https://example.org/mock-search/world-cup-winners";
const CARDS_RESULTS: &str = "1. A (mock) — https://example.org/mock-search/async-book\n   x\n2. B — https://example.org/mock-search/async-futures\n   y\n3. C — https://example.org/mock-search/async-tokio\n   z";

/// One function of a `tools` array.
fn tool(name: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "n",
            name,
            r#"{type: "function", function: {name: $n, parameters: {type: "object"}}}"#,
        ],
        "",
    )
}

/// A `tools` array of those names.
fn tool_list(names: &[&str]) -> Result<String> {
    let tools = names.iter().map(|n| tool(n)).collect::<Result<Vec<_>>>()?;
    Ok(format!("[{}]", tools.join(", ")))
}

pub(super) fn run(r: &mut Run) -> Result<()> {
    let sys = chat_system()?;
    let ws_user = user("[mock:websearch] Who won the football world cup in 2014?")?;
    let done = assistant("Done.")?;
    let now = user("[mock:websearch] And now?")?;
    let searched = step("websearch-call-1", "websearch__web_search", RESULTS)?;
    let persona = "mock-persona";
    let ask = msgs(&[&sys, &ws_user]);

    let ws_call = r.completion(persona, &ask, Some(WS_WITH))?;
    let answer = jqr(
        &ws_call,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:websearch]: with the search offered, the first turn calls websearch__web_search (id websearch-call-1)",
        &answer,
        "tool_calls | websearch-call-1 | websearch__web_search",
    );
    let answer = jqr(
        &ws_call,
        r#".message.tool_calls[0].function.arguments | fromjson | .query | test("world cup")"#,
    )?;
    r.check(
        "mock-persona [mock:websearch]: the query holds the words the mock search knows (world cup)",
        &answer,
        "true",
    );
    let none = r#"[.finish_reason, (.message.content | startswith("No web search attached"))] | join(" | ")"#;
    let answer = jqr(
        &r.completion(persona, &msgs(&[&sys, &ws_user, &searched]), Some(WS_WITH))?,
        r#"[.finish_reason, .message.content] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:websearch]: the result is in, it answers with the first link",
        &answer,
        "stop | I searched the web with the tool you attached. The best source I found is https://example.org/mock-search/world-cup-2014.",
    );
    let answer = jqr(&r.completion(persona, &ask, Some(TURN_ONLY))?, none)?;
    r.check(
        "mock-persona [mock:websearch]: without the search offered it says that none is attached",
        &answer,
        "stop | true",
    );
    let answer = jqr(
        &r.completion(persona, &ask, None)?,
        r#".message.content | startswith("No web search attached")"#,
    )?;
    r.check(
        "mock-persona [mock:websearch]: with no tools at all it says so too",
        &answer,
        "true",
    );
    let answer = jqr(
        &r.completion(
            persona,
            &msgs(&[&sys, &ws_user, &searched, &now]),
            Some(TURN_ONLY),
        )?,
        none,
    )?;
    r.check(
        "mock-persona [mock:websearch]: after a detach (a search in the history, none offered) a new question gets the same answer",
        &answer,
        "stop | true",
    );
    let refused = step(
        "websearch-call-1",
        "websearch__web_search",
        "the tool websearch__web_search is not attached to this thread",
    )?;
    let answer = jqr(
        &r.completion(
            persona,
            &msgs(&[&sys, &ws_user, &searched, &done, &now, &refused]),
            Some(WS_WITH),
        )?,
        none,
    )?;
    r.check(
        "mock-persona [mock:websearch]: after a detach the tool is still in the array (adam-rs ADR 0097), its call is refused, and the refusal gets the same answer",
        &answer,
        "stop | true",
    );
    let answer = jqr(
        &r.completion(
            persona,
            &msgs(&[&sys, &ws_user, &searched, &done, &now]),
            Some(WS_WITH),
        )?,
        ".message.tool_calls[0].function.name",
    )?;
    r.check(
        "mock-persona [mock:websearch]: with the search offered again, the next question searches again",
        &answer,
        "websearch__web_search",
    );

    // `[mock:own-search]`: the name of the tool has a random id, so the script reads it from the
    // functions it is offered.
    let os_user = user("[mock:own-search] Who won the football world cup in 2014?")?;
    let os_with = tool_list(&[
        "turn_output",
        "websearch__web_search",
        "u-k3j9x2m1q7__web_search",
    ])?;
    let os_other = tool_list(&["turn_output", "u-0a1b2c3d4e__web_search"])?;
    let os_without = tool_list(&["turn_output", "websearch__web_search"])?;
    let os_ask = msgs(&[&sys, &os_user]);
    let os_searched = step("own-search-call-1", "u-k3j9x2m1q7__web_search", RESULTS)?;
    let os_now = user("[mock:own-search] And now?")?;
    let os_none = r#"[.finish_reason, (.message.content | startswith("No search server of your own is offered"))] | join(" | ")"#;
    let name = ".message.tool_calls[0].function.name";

    let os_call = r.completion(persona, &os_ask, Some(&os_with))?;
    let answer = jqr(
        &os_call,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:own-search]: with a person's search offered, the first turn calls it by the name it was offered under (id own-search-call-1)",
        &answer,
        "tool_calls | own-search-call-1 | u-k3j9x2m1q7__web_search",
    );
    let answer = jqr(
        &os_call,
        r#".message.tool_calls[0].function.arguments | fromjson | .query | test("world cup")"#,
    )?;
    r.check(
        "mock-persona [mock:own-search]: the query holds the words the mock search knows (world cup)",
        &answer,
        "true",
    );
    let answer = jqr(&r.completion(persona, &os_ask, Some(&os_other))?, name)?;
    r.check(
        "mock-persona [mock:own-search]: another id, another name: the script reads it from the request, it does not know one",
        &answer,
        "u-0a1b2c3d4e__web_search",
    );
    let answer = jqr(
        &r.completion(
            persona,
            &msgs(&[&sys, &os_user, &os_searched]),
            Some(&os_with),
        )?,
        r#"[.finish_reason, .message.content] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:own-search]: the result is in, it answers with the first link",
        &answer,
        "stop | I searched with the server you added. The best source I found is https://example.org/mock-search/world-cup-2014.",
    );
    let answer = jqr(&r.completion(persona, &os_ask, Some(&os_without))?, os_none)?;
    r.check(
        "mock-persona [mock:own-search]: without one of a person's offered (the deployment's websearch is not one) it says that none is offered",
        &answer,
        "stop | true",
    );
    let answer = jqr(
        &r.completion(persona, &os_ask, None)?,
        r#".message.content | startswith("No search server of your own is offered")"#,
    )?;
    r.check(
        "mock-persona [mock:own-search]: with no tools at all it says so too",
        &answer,
        "true",
    );
    let answer = jqr(
        &r.completion(
            persona,
            &msgs(&[&sys, &os_user, &os_searched, &done, &os_now]),
            Some(&os_without),
        )?,
        r#".message.content | startswith("No search server of your own is offered")"#,
    )?;
    r.check(
        "mock-persona [mock:own-search]: after a detach (a call in the history, none offered) a new question gets the same answer",
        &answer,
        "true",
    );
    let answer = jqr(
        &r.completion(
            persona,
            &msgs(&[&sys, &os_user, &os_searched, &done, &os_now]),
            Some(&os_with),
        )?,
        name,
    )?;
    r.check(
        "mock-persona [mock:own-search]: offered again, the next question searches again",
        &answer,
        "u-k3j9x2m1q7__web_search",
    );
    let two = tool_list(&[
        "turn_output",
        "u-0a1b2c3d4e__web_search",
        "window_look",
        "u-k3j9x2m1q7__web_search",
    ])?;
    let answer = jqr(&r.completion(persona, &os_ask, Some(&two))?, name)?;
    r.check(
        "mock-persona [mock:own-search]: two of a person's in the array (one attached later, appended: adam-rs ADR 0097 decision 4), the newest is called",
        &answer,
        "u-k3j9x2m1q7__web_search",
    );
    let os_refused = step(
        "own-search-call-1",
        "u-k3j9x2m1q7__web_search",
        "the tool is not attached to this thread",
    )?;
    let answer = jqr(
        &r.completion(
            persona,
            &msgs(&[&sys, &os_user, &os_refused]),
            Some(&os_with),
        )?,
        os_none,
    )?;
    r.check(
        "mock-persona [mock:own-search]: a refused call (a result with no link: the tool is no longer attached, or not permitted) gets the words of none offered",
        &answer,
        "stop | true",
    );
    let answer = jqr(&r.completion(persona, &ask, Some(&os_with))?, name)?;
    r.check(
        "mock-persona [mock:websearch] is not [mock:own-search]: a person's tool offered beside the deployment's, the websearch script calls the deployment's",
        &answer,
        "websearch__web_search",
    );

    // `[mock:window]`: a window of the orchestrator's window tools: open, look, close, say so.
    let win_user = user("[mock:window] open a page, look at it and close it")?;
    let win_with = tool_list(&["turn_output", "window_open", "window_look"])?;
    let opened = step(
        "window-call-open",
        "window_open",
        r#"{"window":"w-7","frame":{"mediaType":"image/png","width":1280,"height":800,"scale":1,"url":"artifact:fake-7","at":"2026-01-01T00:00:00Z"}}"#,
    )?;
    let looked = step(
        "window-call-look",
        "window_look",
        r#"{"frame":{"mediaType":"image/png","width":1280,"height":800,"scale":1,"url":"artifact:fake-7","at":"2026-01-01T00:00:00Z"}}"#,
    )?;
    let win_ask = msgs(&[&sys, &win_user]);
    let win_opened = msgs(&[&sys, &win_user, &opened]);
    let win_looked = msgs(&[&sys, &win_user, &opened, &looked]);
    let win_closed = msgs(&[
        &sys,
        &win_user,
        &opened,
        &looked,
        &step("window-call-close", "window_close", r#"{"closed":true}"#)?,
    ]);
    let answer = jqr(
        &r.completion(persona, &win_ask, Some(&win_with))?,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .url)] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:window]: with window_open offered, the first turn opens a window on the public address (id window-call-open)",
        &answer,
        "tool_calls | window-call-open | window_open | http://93.184.216.34/",
    );
    let window_of = r#"[.finish_reason, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .window)] | join(" | ")"#;
    let answer = jqr(
        &r.completion(persona, &win_opened, Some(&win_with))?,
        window_of,
    )?;
    r.check(
        "mock-persona [mock:window]: with the open result in, it looks at the window the result names",
        &answer,
        "tool_calls | window_look | w-7",
    );
    let answer = jqr(
        &r.completion(persona, &win_looked, Some(&win_with))?,
        window_of,
    )?;
    r.check(
        "mock-persona [mock:window]: with the look result in, it closes the window the open result named, not another",
        &answer,
        "tool_calls | window_close | w-7",
    );
    let answer = jqr(
        &r.completion(persona, &win_closed, Some(&win_with))?,
        r#"[.finish_reason, (.message.content | startswith("I opened a window, looked at it and closed it."))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:window]: with the close result in, it says it opened, looked and closed",
        &answer,
        "stop | true",
    );
    let answer = jqr(
        &r.completion(persona, &win_ask, Some(&os_without))?,
        r#"[.finish_reason, (.message.content | startswith("No window tools are offered"))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:window]: without window_open offered it says that no window tool is offered",
        &answer,
        "stop | true",
    );
    let answer = jqr(
        &r.completion(persona, &win_ask, None)?,
        r#".message.content | startswith("No window tools are offered")"#,
    )?;
    r.check(
        "mock-persona [mock:window]: with no tools at all it says so too",
        &answer,
        "true",
    );
    let answer = jqr(
        &r.completion(persona, &msgs(&[&sys, &user("hi")?]), Some(WS_WITH))?,
        r#".message.content | startswith("Hi! I'm Chat.")"#,
    )?;
    r.check(
        "mock-persona: without the keyword the search is ignored: a greeting, whatever is offered",
        &answer,
        "true",
    );

    twins(
        r,
        &Scripts {
            sys: &sys,
            ws_user: &ws_user,
            searched: &searched,
            refused: &refused,
            os_user: &os_user,
            os_refused: &os_refused,
            os_searched: &os_searched,
            os_with: &os_with,
            os_other: &os_other,
            os_without: &os_without,
            win_with: &win_with,
            win_ask: &win_ask,
            win_opened: &win_opened,
            win_looked: &win_looked,
            win_closed: &win_closed,
        },
    )
}

/// The histories of the scripts above, which the twins play again.
struct Scripts<'a> {
    sys: &'a str,
    ws_user: &'a str,
    searched: &'a str,
    refused: &'a str,
    os_user: &'a str,
    os_refused: &'a str,
    os_searched: &'a str,
    os_with: &'a str,
    os_other: &'a str,
    os_without: &'a str,
    win_with: &'a str,
    win_ask: &'a str,
    win_opened: &'a str,
    win_looked: &'a str,
    win_closed: &'a str,
}

/// Each probe is played both ways with the same messages; the stream must also be a
/// `text/event-stream` that ends with `[DONE]`, and a text must arrive in several deltas.
fn twins(r: &mut Run, s: &Scripts) -> Result<()> {
    let sys = s.sys;
    let persona = "mock-persona";
    let researcher = "mock-researcher";
    let hi = user("hi")?;

    let tmp = crate::util::TempDir::new("agent-mocks")?;
    let (head, body) = (tmp.path().join("head"), tmp.path().join("body"));
    let request = pipe(
        "jq",
        &[
            "-cn",
            "--argjson",
            "msgs",
            &msgs(&[sys, &hi]),
            r#"{model: "mock-persona", messages: $msgs, stream: true, stream_options: {include_usage: true}}"#,
        ],
        "",
    )?;
    super::must_curl(&[
        "-sS",
        "-X",
        "POST",
        &format!("{}/v1/chat/completions", r.model),
        "-D",
        &head.to_string_lossy(),
        "-o",
        &body.to_string_lossy(),
        "-H",
        "content-type: application/json",
        "-d",
        &request,
    ])?;
    let read = |p: &std::path::Path| {
        String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned()
    };
    let answer = stream_shape(&read(&head), &read(&body));
    r.check(
        "twin: a streaming request is a text/event-stream, with the usage chunk, ending with [DONE]",
        &answer,
        "sse usage finished",
    );

    r.twin(
        "mock-persona greets",
        persona,
        &msgs(&[sys, &hi]),
        Some(2),
        None,
    )?;
    let who = msgs(&[
        &system("Dr Who-2", "I help with the chores")?,
        &user("what can you do?")?,
    ]);
    r.twin(
        "mock-persona, a fourth agent's own name and summary",
        persona,
        &who,
        Some(2),
        None,
    )?;
    let history = msgs(&[sys, &hi, &step("c1", "some_tool", "finished")?]);
    r.twin(
        "mock-persona, a tool result in",
        persona,
        &history,
        Some(2),
        None,
    )?;
    let rsys = system(
        "Researcher",
        "I search the web for you and answer with the sources I found",
    )?;
    let question = user("Who won the football world cup in 2014?")?;
    r.twin(
        "mock-researcher searches",
        researcher,
        &msgs(&[&rsys, &question]),
        None,
        None,
    )?;
    let first = step(
        "researcher-call-1",
        "search__web_search",
        "1. A (mock) — https://example.org/mock-search/world-cup-2014\n   snippet\n2. B — https://example.org/mock-search/2",
    )?;
    r.twin(
        "mock-researcher answers with the first link",
        researcher,
        &msgs(&[&rsys, &question, &first]),
        Some(2),
        None,
    )?;
    let empty = step("researcher-call-1", "search__web_search", "No results.")?;
    r.twin(
        "mock-researcher, no link in the results",
        researcher,
        &msgs(&[&rsys, &user("q")?, &empty]),
        Some(2),
        None,
    )?;
    let one = step(
        "researcher-call-1",
        "search__web_search",
        "1. A — https://example.org/mock-search/1",
    )?;
    r.twin(
        "mock-researcher, a follow-up question searches again",
        researcher,
        &msgs(&[&rsys, &user("first")?, &one, &user("And Rust?")?]),
        None,
        None,
    )?;

    let ask = user("[mock:cards] what is async rust?")?;
    let searched = step("cards-call-1", "search__web_search", CARDS_RESULTS)?;
    let catalog = step("cards-call-2", "ui_catalog", r#"{"Cards":{},"Mermaid":{}}"#)?;
    let empty_catalog = step("cards-call-2", "ui_catalog", "{}")?;
    r.twin(
        "mock-researcher [mock:cards], search",
        researcher,
        &msgs(&[&rsys, &ask]),
        None,
        None,
    )?;
    r.twin(
        "mock-researcher [mock:cards], ui_catalog",
        researcher,
        &msgs(&[&rsys, &ask, &searched]),
        None,
        None,
    )?;
    r.twin(
        "mock-researcher [mock:cards], show (the arguments arrive in several deltas)",
        researcher,
        &msgs(&[&rsys, &ask, &searched, &catalog]),
        None,
        None,
    )?;
    let cut = pipe(
        "jq",
        &[
            "-cn",
            "--argjson",
            "msgs",
            &msgs(&[&rsys, &ask, &searched, &empty_catalog]),
            r#"{model: "mock-researcher", messages: $msgs, stream: true}"#,
        ],
        "",
    )?;
    let chunks = events(&r.post_chat(&cut)?);
    let answer = jq(
        &["-s"],
        r#"[.[] | select((.choices | length) > 0) | .choices[0].delta.tool_calls // [] | .[] | select(.function.arguments != "")] | length > 2"#,
        &chunks,
    )?;
    r.check(
        "twin, mock-researcher [mock:cards], show: the arguments of the call are cut into several deltas",
        &answer,
        "true",
    );
    r.twin(
        "mock-researcher [mock:cards], the words",
        researcher,
        &msgs(&[
            &rsys,
            &ask,
            &searched,
            &empty_catalog,
            &step("cards-call-3", "show", "Shown to the person.")?,
        ]),
        Some(2),
        None,
    )?;

    let ws_ask = msgs(&[sys, s.ws_user]);
    r.twin(
        "mock-persona [mock:websearch], search",
        persona,
        &ws_ask,
        None,
        Some(WS_WITH),
    )?;
    r.twin(
        "mock-persona [mock:websearch], the words with the first link",
        persona,
        &msgs(&[sys, s.ws_user, s.searched]),
        Some(2),
        Some(WS_WITH),
    )?;
    r.twin(
        "mock-persona [mock:websearch], none attached",
        persona,
        &ws_ask,
        Some(2),
        Some(TURN_ONLY),
    )?;
    r.twin(
        "mock-persona [mock:websearch], a refused call",
        persona,
        &msgs(&[sys, s.ws_user, s.refused]),
        Some(2),
        Some(WS_WITH),
    )?;
    let os_ask = msgs(&[sys, s.os_user]);
    r.twin(
        "mock-persona [mock:own-search], search (the name is read from the request in the stream too)",
        persona,
        &os_ask,
        None,
        Some(s.os_with),
    )?;
    r.twin(
        "mock-persona [mock:own-search], another id",
        persona,
        &os_ask,
        None,
        Some(s.os_other),
    )?;
    r.twin(
        "mock-persona [mock:own-search], the words with the first link",
        persona,
        &msgs(&[sys, s.os_user, s.os_searched]),
        Some(2),
        Some(s.os_with),
    )?;
    r.twin(
        "mock-persona [mock:own-search], none offered",
        persona,
        &os_ask,
        Some(2),
        Some(s.os_without),
    )?;
    let two = tool_list(&["u-0a1b2c3d4e__web_search", "u-k3j9x2m1q7__web_search"])?;
    r.twin(
        "mock-persona [mock:own-search], the newest of two is called",
        persona,
        &os_ask,
        None,
        Some(&two),
    )?;
    r.twin(
        "mock-persona [mock:own-search], a refused call",
        persona,
        &msgs(&[sys, s.os_user, s.os_refused]),
        Some(2),
        Some(s.os_with),
    )?;
    let win = Some(s.win_with);
    r.twin(
        "mock-persona [mock:window], open",
        persona,
        s.win_ask,
        None,
        win,
    )?;
    r.twin(
        "mock-persona [mock:window], look (the id is read from the request in the stream too)",
        persona,
        s.win_opened,
        None,
        win,
    )?;
    r.twin(
        "mock-persona [mock:window], close (the id of the open result, three messages back)",
        persona,
        s.win_looked,
        None,
        win,
    )?;
    r.twin(
        "mock-persona [mock:window], the words",
        persona,
        s.win_closed,
        Some(2),
        win,
    )?;
    r.twin(
        "mock-persona [mock:window], none offered",
        persona,
        s.win_ask,
        Some(2),
        Some(s.os_without),
    )?;
    let answer = jqr(
        &r.completion(persona, &msgs(&[sys, &hi]), None)?,
        r#".message.content | startswith("Hi! I'm Chat.")"#,
    )?;
    r.check(
        "twin: a request that does not ask for a stream still gets the plain JSON answer",
        &answer,
        "true",
    );
    Ok(())
}

/// Whether the answer is an event stream, has the usage chunk and ends with `[DONE]`.
fn stream_shape(head: &str, body: &str) -> String {
    let sse = head.lines().any(|l| {
        l.to_ascii_lowercase()
            .starts_with("content-type: text/event-stream")
    });
    let usage = body.lines().any(|l| {
        l.strip_prefix("data: {")
            .is_some_and(|rest| rest.contains(r#""usage":{"#))
    });
    let lines: Vec<&str> = body.lines().collect();
    let done = lines[lines.len().saturating_sub(2)..]
        .iter()
        .any(|l| l.starts_with("data: [DONE]"));
    format!(
        "{} {} {}",
        if sse { "sse" } else { "other" },
        if usage { "usage" } else { "no-usage" },
        if done { "finished" } else { "unfinished" }
    )
}

#[cfg(test)]
mod tests {
    use super::stream_shape;

    #[test]
    fn a_stream_without_its_usage_or_its_end_is_named() {
        let head = "Content-Type: text/event-stream\r\n";
        let ok = "data: {\"usage\":{}}\n\ndata: [DONE]\n\n";
        assert_eq!(stream_shape(head, ok), "sse usage finished");
        assert_eq!(stream_shape("", "data: {}\n"), "other no-usage unfinished");
    }
}
