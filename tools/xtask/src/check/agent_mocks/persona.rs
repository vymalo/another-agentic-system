//! `mock-persona`, `mock-researcher` and `[mock:cards]` (dev/wiremock/model, dev/README.md "Several
//! agents"). Each turn is told by the call ids of the history, and a conversation with the keyword
//! never reaches the other scripts.

use anyhow::Result;

use super::{Run, call, chat_system, jqr, msgs, must_curl, result, step, system, user};

/// The system prompt of the researcher.
fn researcher() -> Result<String> {
    system(
        "Researcher",
        "I search the web for you and answer with the sources I found",
    )
}

const CARDS_RESULTS: &str = "1. A (mock) — https://example.org/mock-search/async-book\n   x\n2. B — https://example.org/mock-search/async-futures\n   y\n3. C — https://example.org/mock-search/async-tokio\n   z";

pub(super) fn run(r: &mut Run) -> Result<()> {
    let base = r.model.clone();
    println!(
        "== {base} (the model mock: mock-persona, mock-researcher, mock-browse, mock-title, mock-description)"
    );
    let health = super::curl(
        &[
            "-sS",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            &format!("{base}/__admin/health"),
        ],
        "",
    )?;
    r.check("model mock: health", &health, "200");
    must_curl(&[
        "-sS",
        "-X",
        "DELETE",
        &format!("{base}/__admin/requests"),
        "-o",
        "/dev/null",
    ])?;

    let chat = chat_system()?;
    let greeting = r.completion("mock-persona", &msgs(&[&chat, &user("hi")?]), None)?;
    let answer = jqr(
        &greeting,
        r#"[.message.content, .finish_reason] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona: a greeting built from the two persona lines",
        &answer,
        "Hi! I'm Chat. I chat with you and answer your questions in plain words. | stop",
    );
    let who = msgs(&[
        &system("Dr Who-2", "I help with the chores")?,
        &user("what can you do?")?,
    ]);
    let answer = jqr(
        &r.completion("mock-persona", &who, None)?,
        ".message.content",
    )?;
    r.check(
        "mock-persona: any folder that follows the convention (a fourth agent): its own name and summary",
        &answer,
        "Hi! I'm Dr Who-2. I help with the chores.",
    );
    let history = msgs(&[
        &system("Chat", "x")?,
        &user("hi")?,
        &step("c1", "some_tool", "finished")?,
    ]);
    let answer = jqr(
        &r.completion("mock-persona", &history, None)?,
        r#".message.content | startswith("I looked into it with the tool")"#,
    )?;
    r.check(
        "mock-persona: a tool result in is answered with a fixed text",
        &answer,
        "true",
    );

    let question = "Who won the football world cup in 2014?";
    let first = r.completion(
        "mock-researcher",
        &msgs(&[&researcher()?, &user(question)?]),
        None,
    )?;
    let answer = jqr(
        &first,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" ")"#,
    )?;
    r.check(
        "mock-researcher: the first turn calls search__web_search (id researcher-call-1)",
        &answer,
        "tool_calls researcher-call-1 search__web_search",
    );
    let answer = jqr(
        &first,
        ".message.tool_calls[0].function.arguments | fromjson | .query",
    )?;
    r.check(
        "mock-researcher: the query is the person's words (letters, digits and spaces: a template must not put a quote in JSON)",
        &answer,
        "Who won the football world cup in 2014",
    );
    let history = msgs(&[
        &system("Researcher", "x")?,
        &user(question)?,
        &call("researcher-call-1", "search__web_search")?,
        &result(
            "researcher-call-1",
            "1. A (mock) — https://example.org/mock-search/world-cup-2014\n   snippet\n2. B — https://example.org/mock-search/2",
        )?,
    ]);
    let answer = jqr(
        &r.completion("mock-researcher", &history, None)?,
        r#"[.finish_reason, .message.content] | join(" | ")"#,
    )?;
    r.check(
        "mock-researcher: the second turn answers with the first link of the results",
        &answer,
        "stop | I searched the web for you. The best source I found is https://example.org/mock-search/world-cup-2014.",
    );
    let history = msgs(&[
        &system("Researcher", "x")?,
        &user("q")?,
        &step("researcher-call-1", "search__web_search", "No results.")?,
    ]);
    let answer = jqr(
        &r.completion("mock-researcher", &history, None)?,
        ".message.content",
    )?;
    r.check(
        "mock-researcher: results without a link: no source is given",
        &answer,
        "I searched the web for you, but I did not find a source to give you.",
    );
    let history = msgs(&[
        &system("Researcher", "x")?,
        &user("first")?,
        &step(
            "researcher-call-1",
            "search__web_search",
            "1. A — https://example.org/mock-search/1",
        )?,
        &user("And Rust?")?,
    ]);
    let answer = jqr(
        &r.completion("mock-researcher", &history, None)?,
        r#"[.finish_reason, (.message.tool_calls[0].function.arguments | fromjson | .query)] | join(" | ")"#,
    )?;
    r.check(
        "mock-researcher: a follow-up question (a tool result is in the history, not last) searches again",
        &answer,
        "tool_calls | And Rust",
    );

    // `[mock:cards]`: search, read the catalog, show cards and a graph, answer.
    let sys = researcher()?;
    let ask = user("[mock:cards] what is async rust?")?;
    let turn1 = r.completion("mock-researcher", &msgs(&[&sys, &ask]), None)?;
    let answer = jqr(
        &turn1,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | .query)] | join(" | ")"#,
    )?;
    r.check(
        "mock-researcher [mock:cards]: the first turn searches for async programming (id cards-call-1)",
        &answer,
        "tool_calls | cards-call-1 | search__web_search | async programming",
    );
    let searched = step("cards-call-1", "search__web_search", CARDS_RESULTS)?;
    let turn2 = r.completion("mock-researcher", &msgs(&[&sys, &ask, &searched]), None)?;
    let answer = jqr(
        &turn2,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")"#,
    )?;
    r.check(
        "mock-researcher [mock:cards]: the results are in, it reads which components the screen has (ui_catalog, cards-call-2)",
        &answer,
        "tool_calls | cards-call-2 | ui_catalog",
    );
    let catalog = step("cards-call-2", "ui_catalog", r#"{"Cards":{},"Mermaid":{}}"#)?;
    let turn3 = r.completion(
        "mock-researcher",
        &msgs(&[&sys, &ask, &searched, &catalog]),
        None,
    )?;
    let answer = jqr(
        &turn3,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | [.blocks[].component] | join("+"))] | join(" | ")"#,
    )?;
    r.check(
        "mock-researcher [mock:cards]: then it shows (cards-call-3): a Text, a Cards and a Mermaid",
        &answer,
        "tool_calls | cards-call-3 | show | Text+Cards+Mermaid",
    );
    let answer = jqr(
        &turn3,
        r#".message.tool_calls[0].function.arguments | fromjson | [([.blocks[] | select(.component == "Cards") | .cards[].url] | join(" ")), (.blocks[] | select(.component == "Mermaid") | .code | startswith("graph TD") | tostring)] | join(" | ")"#,
    )?;
    r.check(
        "mock-researcher [mock:cards]: the three cards carry the links the search returned, and the graph is a graph TD",
        &answer,
        "https://example.org/mock-search/async-book https://example.org/mock-search/async-futures https://example.org/mock-search/async-tokio | true",
    );
    let history = msgs(&[
        &sys,
        &ask,
        &searched,
        &step("cards-call-2", "ui_catalog", "{}")?,
        &step("cards-call-3", "show", "Shown to the person.")?,
    ]);
    let answer = jqr(
        &r.completion("mock-researcher", &history, None)?,
        r#"[.finish_reason, .message.content] | join(" | ")"#,
    )?;
    r.check(
        "mock-researcher [mock:cards]: once show is answered it says the three links in words",
        &answer,
        "stop | Here are the three sources I found: https://example.org/mock-search/async-book, https://example.org/mock-search/async-futures and https://example.org/mock-search/async-tokio.",
    );
    let history = msgs(&[
        &sys,
        &ask,
        &step("cards-call-1", "search__web_search", "x")?,
        &step("cards-call-2", "ui_catalog", "{}")?,
        &step("cards-call-3", "show", "unknown component Cards")?,
    ]);
    let answer = jqr(
        &r.completion("mock-researcher", &history, None)?,
        ".finish_reason",
    )?;
    r.check(
        "mock-researcher [mock:cards]: a refused show (the screen has no Cards) is answered in words too",
        &answer,
        "stop",
    );
    Ok(())
}
