//! `[mock:slow]` (cargo xtask dev e2e steer), `[mock:think]` (cargo xtask dev e2e reasoning, ADR 0044) and the
//! orchestrator's own model calls: the title, the description and the suggestions of a thread
//! (ADR 0005, ADR 0035, ADR 0123).
//!
//! `[mock:slow]` has two phases: a request whose last message is the person's and carries the
//! keyword is answered at once with words and a call of `ui_catalog`; the request with its result is
//! answered after 20 s, plain and as a stream (the two probes run side by side), and every other
//! request is answered at once, in role. The utility calls speak the OpenAI Responses API with the
//! person's signed prompt and no `Authorization`, and the stubs refuse any other call.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;

use super::{
    Run, assistant, chat_system, curl, events, jq, jqc, jqr, msgs, must_curl, pipe, step, text,
    user,
};

/// Placeholders: nothing here verifies them.
const SIGNED: [&str; 4] = [
    "-H",
    "Prompt-User-Signature:probe-envelope-0123456789",
    "-H",
    "Prompt-Binding:probe-binding-0123456789",
];

/// Whether the answer of a slow probe took at least 15 s and less than 40.
fn slow(seconds: &str) -> &'static str {
    let t: f64 = seconds.trim().parse().unwrap_or(0.0);
    if (15.0..40.0).contains(&t) {
        "slow"
    } else {
        "not slow"
    }
}

impl Run {
    /// A Responses call as the orchestrator makes it: the text of its answer, or `HTTP code` when it
    /// is not a 200. `path` is `/v1/responses` (the endpoint `default`) or `/responses` (`small`).
    fn responded(&self, model: &str, input: &str, path: &str) -> Result<String> {
        Ok(text(&self.responded_raw(model, input, path)?))
    }

    /// [`Run::responded`] with the line ends `jq` printed.
    fn responded_raw(&self, model: &str, input: &str, path: &str) -> Result<Vec<u8>> {
        let body = pipe(
            "jq",
            &[
                "-cn",
                "--arg",
                "m",
                model,
                "--arg",
                "u",
                input,
                r#"{model: $m, instructions: "Reply with a 3 to 6 word title", input: $u, max_output_tokens: 120, stream: false, store: false}"#,
            ],
            "",
        )?;
        let tmp = crate::util::TempDir::new("agent-mocks")?;
        let out = tmp.path().join("answer");
        let url = format!("{}{path}", self.model);
        let out_name = out.to_string_lossy().into_owned();
        let mut args = vec![
            "-sS",
            "-o",
            &out_name,
            "-w",
            "%{http_code}",
            "-X",
            "POST",
            &url,
            "-H",
            "content-type: application/json",
        ];
        args.extend_from_slice(&SIGNED);
        args.extend_from_slice(&["--data-binary", "@-"]);
        let code = curl(&args, &body)?;
        if code != "200" {
            return Ok(format!("HTTP {code}\n").into_bytes());
        }
        let answer = std::fs::read_to_string(&out).unwrap_or_default();
        Ok(super::exec(
            "jq",
            &[
                "-r",
                r#"[.output[] | select(.type == "message") | .content[] | select(.type == "output_text") | .text] | join("")"#,
            ],
            answer.as_bytes(),
        )?
        .1)
    }

    fn reset_scenarios(&self) -> Result<()> {
        must_curl(&[
            "-sS",
            "-X",
            "POST",
            &format!("{}/__admin/scenarios/reset", self.model),
            "-o",
            "/dev/null",
        ])
    }

    /// The request of a slow probe in the background: the body into `out`, the seconds it took as
    /// the result.
    fn slow_probe(&self, history: &str, stream: &str, out: &std::path::Path) -> Result<String> {
        let body = pipe(
            "jq",
            &[
                "-cn",
                "--argjson",
                "stream",
                stream,
                "--argjson",
                "msgs",
                history,
                r#"{model: "mock-persona", messages: $msgs, stream: $stream}"#,
            ],
            "",
        )?;
        let url = format!("{}/v1/chat/completions", self.model);
        let out = out.to_string_lossy();
        curl(
            &[
                "-sS",
                "--max-time",
                "60",
                "-X",
                "POST",
                &url,
                "-H",
                "content-type: application/json",
                "--data-binary",
                "@-",
                "-o",
                &out,
                "-w",
                "%{time_total}",
            ],
            &body,
        )
    }
}

pub(super) fn run(r: &mut Run) -> Result<()> {
    slow_checks(r)?;
    think_checks(r)?;
    title_checks(r)
}

fn slow_checks(r: &mut Run) -> Result<()> {
    let sys = chat_system()?;
    let persona = "mock-persona";
    let slow_user = user("[mock:slow] take your time")?;
    let slow_call = step("slow-call-1", "ui_catalog", "{}")?;
    let history = msgs(&[&sys, &slow_user, &slow_call]);
    let tmp = crate::util::TempDir::new("agent-mocks")?;
    let (plain, stream) = (tmp.path().join("plain"), tmp.path().join("stream"));
    let (plain_time, stream_time) = std::thread::scope(|scope| {
        let first = scope.spawn(|| r.slow_probe(&history, "false", &plain));
        let second = scope.spawn(|| r.slow_probe(&history, "true", &stream));
        (first.join(), second.join())
    });
    let plain_time = plain_time.map_err(|_| anyhow::anyhow!("the plain probe panicked"))??;
    let stream_time = stream_time.map_err(|_| anyhow::anyhow!("the stream probe panicked"))??;
    for (name, time) in [("plain", &plain_time), ("stream", &stream_time)] {
        r.check(
            &format!(
                "mock-persona [mock:slow]: the {name} answer comes after at least 15 s (it took {time}s)"
            ),
            slow(time),
            "slow",
        );
    }
    let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap_or_default();
    let answer = jqr(
        &read(&plain),
        r#".choices[0] | [.finish_reason, .message.content] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:slow]: the plain answer says it is still working",
        &answer,
        "stop | Still working on it, one moment.",
    );
    let answer = jq(
        &["-rs"],
        r#"[.[] | select((.choices | length) > 0) | .choices[0] | (.delta.content // empty, (.finish_reason // empty | "[" + . + "]"))] | join("")"#,
        &events(&read(&stream)),
    )?;
    r.check(
        "twin, mock-persona [mock:slow]: the stream assembles to the same words",
        &answer,
        "Still working on it, one moment.[stop]",
    );
    let answer = jqr(
        &r.completion(persona, &msgs(&[&sys, &slow_user]), None)?,
        r#"[.finish_reason, (.message.tool_calls[0] | [.id, .function.name, .function.arguments] | join(" "))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:slow], phase 1: the first message is answered at once with a call of ui_catalog (slow-call-1)",
        &answer,
        "tool_calls | slow-call-1 ui_catalog {}",
    );
    r.twin(
        "mock-persona [mock:slow], phase 1: the tool call",
        persona,
        &msgs(&[&sys, &slow_user]),
        None,
        None,
    )?;
    let no_keyword = msgs(&[&sys, &user("hi")?, &step("c1", "ui_catalog", "{}")?]);
    let answer = jqr(
        &r.completion(persona, &no_keyword, None)?,
        r#".message.content | startswith("I looked into it with the tool")"#,
    )?;
    r.check(
        "mock-persona [mock:slow]: a tool result in a conversation without the keyword is not slow (the usual tool-result answer, at once)",
        &answer,
        "true",
    );
    let steered = msgs(&[
        &sys,
        &slow_user,
        &slow_call,
        &assistant("Still working on it, one moment.")?,
        &user("you were wrong since line 1")?,
    ]);
    let greets = r#".message.content | startswith("Hi! I'm Chat.")"#;
    let answer = jqr(&r.completion(persona, &steered, None)?, greets)?;
    r.check(
        "mock-persona [mock:slow]: the next request of the conversation (a steered message last, the keyword in the history) is answered in role",
        &answer,
        "true",
    );
    r.twin(
        "mock-persona [mock:slow], the request after a steer is not slow",
        persona,
        &steered,
        Some(2),
        None,
    )?;
    let stopped = msgs(&[&sys, &slow_user, &slow_call, &user("do something else")?]);
    let answer = jqr(&r.completion(persona, &stopped, None)?, greets)?;
    r.check(
        "mock-persona [mock:slow]: after a Stop & send the new message (the cancelled task's first message and its tool step in front of it) is answered in role",
        &answer,
        "true",
    );
    r.twin(
        "mock-persona [mock:slow], the request after a Stop & send is not slow",
        persona,
        &stopped,
        Some(2),
        None,
    )
}

/// `[mock:think]`: `reasoning_content` first and the words after it, plain and as a stream.
/// Without the keyword nothing reasons.
fn think_checks(r: &mut Run) -> Result<()> {
    let persona_system = chat_system()?;
    let persona = "mock-persona";
    let history = msgs(&[&persona_system, &user("[mock:think] say something short")?]);
    let plain = r.completion(persona, &history, None)?;
    let answer = jqr(
        &plain,
        r#"[.finish_reason, (.message.reasoning_content | startswith("The person wants a short answer.")), (.message.content | startswith("Thinking is on: ")), (.message.content | contains("person wants") | not)] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:think]: the plain answer has the reasoning in reasoning_content and the words in content, apart",
        &answer,
        "stop | true | true | true",
    );
    let request = pipe(
        "jq",
        &[
            "-cn",
            "--argjson",
            "msgs",
            &history,
            r#"{model: "mock-persona", messages: $msgs, stream: true, stream_options: {include_usage: true}}"#,
        ],
        "",
    )?;
    let stream = jq(
        &["-cs"],
        r#"[.[] | select((.choices | length) > 0) | .choices[0].delta] as $ds | {
    reasoning: ([$ds[].reasoning_content // empty] | join("")),
    content: ([$ds[].content // empty] | join("")),
    reasoning_deltas: ([$ds[].reasoning_content // empty | select(. != "")] | length),
    reasoning_last_before_content: (([$ds | to_entries[] | select((.value.reasoning_content // "") != "") | .key] | max) < ([$ds | to_entries[] | select((.value.content // "") != "") | .key] | min))}"#,
        &events(&r.post_chat(&request)?),
    )?;
    let got = jqc(&stream, "[.reasoning, .content]")?;
    let want = jqc(&plain, "[.message.reasoning_content, .message.content]")?;
    r.check(
        "twin, mock-persona [mock:think]: the stream assembles to the plain answer, reasoning and words each",
        &got,
        &want,
    );
    let answer = jqr(
        &stream,
        r#"[(.reasoning_deltas >= 2), .reasoning_last_before_content] | join(" ")"#,
    )?;
    r.check(
        "twin, mock-persona [mock:think]: the reasoning arrives in several deltas, all before the first word",
        &answer,
        "true true",
    );
    let answer = jqr(
        &r.completion(persona, &msgs(&[&persona_system, &user("hi")?]), None)?,
        r#".message | has("reasoning_content")"#,
    )?;
    r.check(
        "mock-persona [mock:think]: without the keyword nothing reasons",
        &answer,
        "false",
    );
    Ok(())
}

fn conversation(said: &str) -> String {
    format!("```conversation\n{said}\n```")
}

fn title_checks(r: &mut Run) -> Result<()> {
    let v1 = "/v1/responses";
    let small = "/responses";
    let title = "mock-title";
    let answer = r.responded(
        title,
        "Title this conversation.\n```conversation\nuser: hello\nagent: hi there\n```",
        v1,
    )?;
    r.check(
        "mock-title: any conversation is titled \"Mock thread title\"",
        &answer,
        "Mock thread title",
    );
    let answer = r.responded(title, &conversation("user: [mock:untitled] hello"), v1)?;
    r.check(
        "mock-title: [mock:untitled] in the conversation says NONE (no topic yet)",
        &answer,
        "NONE",
    );
    let answer = r.responded(title, &conversation("user: [mock:title-error] hello"), v1)?;
    r.check(
        "mock-title: [mock:title-error] in the conversation is a 500",
        &answer,
        "HTTP 500",
    );
    // A model that drifts into Chinese, once (a WireMock scenario: reset here and after), and one
    // that is right to.
    r.reset_scenarios()?;
    let chinese = "```conversation\nuser: [mock:title-chinese] Please fix the login page\n```\nWrite the title in English.";
    let answer = r.responded(title, chinese, v1)?;
    r.check(
        "mock-title: the first ask about [mock:title-chinese] is answered in Chinese",
        &answer,
        "绘图导出问题",
    );
    let answer = r.responded(title, chinese, v1)?;
    r.check(
        "mock-title: the next ask about it is the default title (the Chinese answer is given once)",
        &answer,
        "Mock thread title",
    );
    let answer = r.responded(
        title,
        &conversation("user: [mock:title-zh] 请修复登录页面"),
        v1,
    )?;
    r.check(
        "mock-title: [mock:title-zh] in the conversation is always titled in Chinese",
        &answer,
        "登录页面修复",
    );
    let now = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    };
    let started = now();
    let answer = r.responded(title, &conversation("user: [mock:title-slow] hello"), v1)?;
    let late = u8::from(now().saturating_sub(started) >= 5);
    r.check(
        "mock-title: [mock:title-slow] in the conversation is titled \"Slow mock title\", after six seconds (cargo xtask dev e2e delete deletes the thread meanwhile)",
        &format!("{answer} {late}"),
        "Slow mock title 1",
    );
    r.reset_scenarios()?;
    let answer = r.responded(title, "hello", small)?;
    r.check(
        "mock-title: the base path may be /responses as well as /v1/responses",
        &answer,
        "Mock thread title",
    );

    // `mock-description`: the orchestrator reaches it at the endpoint `small`, so the path without
    // `/v1` is the one that matters here.
    let description = "mock-description";
    let text_in = "Describe this conversation.\n```conversation\nuser: hello\nagent: hi there\n```\nWrite the description in English.";
    let answer = r.responded(description, text_in, small)?;
    r.check(
        "mock-description: any conversation is described as \"Mock thread description.\" (at /responses, the endpoint small)",
        &answer,
        "Mock thread description.",
    );
    let answer = r.responded(description, text_in, v1)?;
    r.check(
        "mock-description: and at /v1/responses too",
        &answer,
        "Mock thread description.",
    );
    let answer = r.responded(
        description,
        &conversation("user: [mock:undescribed] hello"),
        small,
    )?;
    r.check(
        "mock-description: [mock:undescribed] in the conversation says NONE (nothing to describe yet)",
        &answer,
        "NONE",
    );
    let answer = r.responded(
        description,
        &conversation("user: [mock:description-error] hello"),
        small,
    )?;
    r.check(
        "mock-description: [mock:description-error] in the conversation is a 500",
        &answer,
        "HTTP 500",
    );
    let answer = r.responded(
        title,
        &conversation("user: [mock:undescribed] hello"),
        small,
    )?;
    r.check(
        "mock-description: the title model does not answer for it, nor it for the title (the model name decides)",
        &answer,
        "Mock thread title",
    );
    let out = r.responded_raw(
        "mock-suggestions",
        "Suggest what the person could say next.",
        small,
    )?;
    let lines = out.iter().filter(|b| **b == b'\n').count();
    r.check(
        "mock-suggestions: three next things, one per line",
        &lines.to_string(),
        "3",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::slow;

    #[test]
    fn a_slow_answer_takes_from_15_to_under_40_seconds() {
        assert_eq!(slow("20.01"), "slow");
        assert_eq!(slow("0.2"), "not slow");
        assert_eq!(slow("41"), "not slow");
        assert_eq!(slow(""), "not slow");
    }
}
