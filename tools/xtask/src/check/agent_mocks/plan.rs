//! `[mock:plan]` (cargo xtask dev e2e agents, ADR 0050): the chat starts its `planner` helper with
//! `subagent_start` and waits, the helper's run answers with a plan, and the chat shows its goal and
//! questions from the result. `[mock:plan-session]` (adam-rs ADR 0045 slice 6): the chat starts the
//! planner in a session it keeps open, says it waits, then says the plan is ready when adam hands it
//! the round's report, and a second round is answered as round two. Last, what no script matches.

use anyhow::Result;

use super::{Run, TURN_ONLY, call, chat_system, jqr, msgs, must_curl, pipe, result, step, user};

const PLAN_WITH: &str = r#"[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"subagent_start","parameters":{"type":"object"}}}]"#;
const PS_WITH: &str = r#"[{"type":"function","function":{"name":"turn_output","parameters":{"type":"object"}}},{"type":"function","function":{"name":"subagent_start","parameters":{"type":"object"}}},{"type":"function","function":{"name":"planner","parameters":{"type":"object"}}}]"#;

const PLAN_MESSAGE: &str = "[mock:plan-sub] The person wants to organise a team offsite for twelve people and has given no dates and no budget. Make the plan.";
const PLAN_RESULT: &str = "session 01936f1c-7a2e-7000-8000-00000000004c (planner, \"Plan the team offsite\"): round 1, closed\nreport: done\n     1\tGoal: Organise a team offsite for twelve people | Steps: 1) fix the dates | Questions: Which dates work and what is the budget?\n[end: 1 lines]";
const PS_PROMPT: &str = "[mock:plan-session-r1] The person wants to organise a team offsite for twelve people and has given no dates and no budget. Make the plan.";
const PS_PLAN: &str = "Goal: Organise a team offsite for twelve people | Steps: 1) fix the dates, 2) fix the budget, 3) book a venue | Questions: Which dates work and what is the budget?";

/// The planner's own run: its system prompt and the message it was given.
fn planner_run(message: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "m",
            message,
            r#"[{role: "system", content: "You are the planner, a helper of the chat agent."}, {role: "user", content: $m}]"#,
        ],
        "",
    )
}

/// The second round of the planner's session.
fn second_round() -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "m",
            PS_PROMPT,
            "--arg",
            "p",
            PS_PLAN,
            r#"[{role: "system", content: "You are the planner, a helper of the chat agent."}, {role: "user", content: $m}, {role: "assistant", content: $p}, {role: "user", content: "Book the venue. [mock:plan-session-r2]"}]"#,
        ],
        "",
    )
}

pub(super) fn run(r: &mut Run) -> Result<()> {
    plan(r)?;
    plan_session(r)?;
    unmatched(r)
}

fn plan(r: &mut Run) -> Result<()> {
    let persona = "mock-persona";
    let sys = chat_system()?;
    let plan_user = user("Help me organise a team offsite. [mock:plan]")?;
    let ask = msgs(&[&sys, &plan_user]);
    let back = msgs(&[
        &sys,
        &plan_user,
        &step("plan-call-1", "subagent_start", PLAN_RESULT)?,
    ]);
    let with = Some(PLAN_WITH);
    let own = planner_run(PLAN_MESSAGE)?;

    let answer = jqr(
        &r.completion(persona, &ask, with)?,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name, (.message.tool_calls[0].function.arguments | fromjson | [(keys | join(",")), .agent, (.wait | tostring), (.prompt | startswith("[mock:plan-sub]"))] | join(" "))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan]: with subagent_start among the tools the chat starts the planner (plan-call-1), waits for it, with the helper's marker in its prompt",
        &answer,
        "tool_calls | plan-call-1 | subagent_start | agent,description,prompt,wait planner true true",
    );
    let answer = jqr(
        &r.completion(persona, &own, None)?,
        r#"[.finish_reason, (.message.content | startswith("Goal: ") and contains("Questions: "))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan]: the helper's own run (the marker, no tools) is answered with a plan that has a goal and questions",
        &answer,
        "stop | true",
    );
    let answer = jqr(
        &r.completion(persona, &back, with)?,
        r#"[.finish_reason, (.message.content | contains("Goal: Organise a team offsite for twelve people") and contains("Questions: Which dates work and what is the budget?") and contains("say go"))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan]: the plan is back: the chat shows its goal and its questions, from the result, and starts nothing before the person confirms",
        &answer,
        "stop | true",
    );
    let useless = msgs(&[
        &sys,
        &plan_user,
        &step("plan-call-1", "subagent_start", "nothing useful")?,
    ]);
    let answer = jqr(
        &r.completion(persona, &useless, with)?,
        r#".message.content | contains("Goal: (missing)")"#,
    )?;
    r.check(
        "mock-persona [mock:plan]: a result that is not in the history shows as (missing), never as an invented plan",
        &answer,
        "true",
    );
    let answer = jqr(
        &r.completion(persona, &ask, Some(TURN_ONLY))?,
        r#"[.finish_reason, (.message.content | startswith("No session tools are offered")), (.message.tool_calls // [] | length)] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan]: with no subagent_start among the tools it says so, and calls nothing",
        &answer,
        "stop | true | 0",
    );
    r.twin(
        "mock-persona [mock:plan], start the planner",
        persona,
        &ask,
        None,
        with,
    )?;
    r.twin(
        "mock-persona [mock:plan], the planner's own run",
        persona,
        &own,
        Some(2),
        None,
    )?;
    r.twin(
        "mock-persona [mock:plan], the plan is back",
        persona,
        &back,
        Some(2),
        with,
    )?;
    r.twin(
        "mock-persona [mock:plan], subagent_start not offered",
        persona,
        &ask,
        Some(2),
        Some(TURN_ONLY),
    )
}

fn plan_session(r: &mut Run) -> Result<()> {
    let persona = "mock-persona";
    let sys = chat_system()?;
    let ps_user = user("Organise a team offsite. [mock:plan-session]")?;
    let started = result(
        "plan-session-start",
        r#"{"session":"01936f1c-7a2e-7000-8000-00000000004b","agent":"planner","state":"working","keep_open":true}"#,
    )?;
    let report = result(
        "wait_1",
        &format!(
            "session 01936f1c-7a2e-7000-8000-00000000004b (planner, \"Plan the team offsite\"): round 1, idle\nreport: done\n1\t{PS_PLAN}\n[end: 1 lines]"
        ),
    )?;
    let started_call = call("plan-session-start", "subagent_start")?;
    let read_call = call("wait_1", "subagent_read")?;
    let ask = msgs(&[&sys, &ps_user]);
    let waiting = msgs(&[&sys, &ps_user, &started_call, &started]);
    let ready = msgs(&[&sys, &ps_user, &started_call, &started, &read_call, &report]);
    let again = msgs(&[
        &sys,
        &ps_user,
        &started_call,
        &started,
        &read_call,
        &report,
        &user("and now?")?,
    ]);
    let own = planner_run(PS_PROMPT)?;
    let round_two = second_round()?;
    let with = Some(PS_WITH);

    let turn1 = r.completion(persona, &ask, with)?;
    let answer = jqr(
        &turn1,
        r#"[.finish_reason, .message.tool_calls[0].id, .message.tool_calls[0].function.name] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan-session]: with subagent_start among the tools the chat starts the planner in a session (plan-session-start)",
        &answer,
        "tool_calls | plan-session-start | subagent_start",
    );
    let answer = jqr(
        &turn1,
        r#".message.tool_calls[0].function.arguments | fromjson | [(keys | join(",")), .agent, (.keep_open | tostring), (.prompt | startswith("[mock:plan-session-r1] "))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan-session]: the start keeps the session open, names the planner, and passes the marker of round 1 in its prompt",
        &answer,
        "agent,description,keep_open,prompt | planner | true | true",
    );
    let answer = jqr(
        &r.completion(persona, &own, None)?,
        r#"[.finish_reason, (.message.content | startswith("Goal: ") and contains("Questions: "))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan-session]: the round's own run is answered with a plan that has a goal and questions",
        &answer,
        "stop | true",
    );
    let answer = jqr(
        &r.completion(persona, &waiting, with)?,
        r#"[.finish_reason, (.message.content | startswith("The planner is working in a session of its own"))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan-session]: the start's result is in and no report yet: the chat says it waits for the session",
        &answer,
        "stop | true",
    );
    let answer = jqr(
        &r.completion(persona, &ready, with)?,
        r#"[.finish_reason, (.message.content | contains("its plan is ready") and contains("stays open"))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan-session]: the report is read (a tool result last, its report: done line): the chat says the plan is ready and the session stays open",
        &answer,
        "stop | true",
    );
    let answer = jqr(
        &r.completion(persona, &again, with)?,
        r#"[.finish_reason, (.message.content // "none"), (.message.tool_calls[0].id)] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan-session]: a report in the history and the person's message last: the chat starts the session, it never answers the report again",
        &answer,
        "tool_calls | none | plan-session-start",
    );
    let answer = jqr(
        &r.completion(persona, &round_two, None)?,
        r#"[.finish_reason, (.message.content | startswith("Round two:"))] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan-session]: the person's second round to the session is answered as round two",
        &answer,
        "stop | true",
    );
    let answer = jqr(
        &r.completion(persona, &ask, Some(TURN_ONLY))?,
        r#"[.finish_reason, (.message.content | startswith("No session tools are offered")), (.message.tool_calls // [] | length)] | join(" | ")"#,
    )?;
    r.check(
        "mock-persona [mock:plan-session]: with no subagent_start among the tools the chat says it started no session, and calls nothing",
        &answer,
        "stop | true | 0",
    );
    r.twin(
        "mock-persona [mock:plan-session], start the session",
        persona,
        &ask,
        None,
        with,
    )?;
    r.twin(
        "mock-persona [mock:plan-session], the round's own run",
        persona,
        &own,
        Some(2),
        None,
    )?;
    r.twin(
        "mock-persona [mock:plan-session], the chat waits",
        persona,
        &waiting,
        Some(2),
        with,
    )?;
    r.twin(
        "mock-persona [mock:plan-session], the plan is ready",
        persona,
        &ready,
        Some(2),
        with,
    )?;
    r.twin(
        "mock-persona [mock:plan-session], round two",
        persona,
        &round_two,
        Some(2),
        None,
    )?;
    r.twin(
        "mock-persona [mock:plan-session], a report in the history and a new message",
        persona,
        &again,
        None,
        with,
    )?;
    r.twin(
        "mock-persona [mock:plan-session], subagent_start not offered",
        persona,
        &ask,
        Some(2),
        Some(TURN_ONLY),
    )
}

/// A model nobody scripted, the calls the gateway would refuse, and the journal that says which
/// requests matched nothing.
fn unmatched(r: &mut Run) -> Result<()> {
    let base = r.model.clone();
    let chat = format!("{base}/v1/chat/completions");
    let responses = format!("{base}/v1/responses");
    let requests = format!("{base}/__admin/requests");
    let empty = || must_curl(&["-sS", "-X", "DELETE", &requests, "-o", "/dev/null"]);
    let json = "content-type: application/json";

    let body = pipe(
        "jq",
        &[
            "-cn",
            r#"{model: "no-such-model", messages: [{role: "user", content: "hi"}]}"#,
        ],
        "",
    )?;
    let answer = super::http_code(
        &["-X", "POST", &chat, "-H", json, "--data-binary", "@-"],
        &body,
    )?;
    r.check(
        "an unknown model is a 404, not an invented answer",
        &answer,
        "404",
    );
    let journal = super::curl(&["-fsS", &format!("{requests}/unmatched")], "")?;
    let answer = jqr(
        &journal,
        r#"[(.requests | length), (.requests[0].body | fromjson | .model)] | join(" ")"#,
    )?;
    r.check(
        "the journal holds the requests, and exactly the unknown model was unmatched",
        &answer,
        "1 no-such-model",
    );
    empty()?;
    // A utility call the gateway would refuse is not served by the stub either (these are unmatched
    // requests, so they come after the check above).
    let call_body = pipe(
        "jq",
        &[
            "-cn",
            r#"{model: "mock-title", instructions: "x", input: "hello", max_output_tokens: 50, stream: false, store: false}"#,
        ],
        "",
    )?;
    let answer = super::http_code(
        &["-X", "POST", &responses, "-H", json, "--data-binary", "@-"],
        &call_body,
    )?;
    r.check(
        "mock-title: a call with no signed prompt is not served (the gateway refuses it, so the stub does)",
        &answer,
        "404",
    );
    let answer = super::http_code(
        &[
            "-X",
            "POST",
            &responses,
            "-H",
            json,
            "-H",
            "Authorization: Bearer sk-not-held",
            "-H",
            "Prompt-User-Signature: probe-envelope-0123456789",
            "-H",
            "Prompt-Binding: probe-binding-0123456789",
            "--data-binary",
            "@-",
        ],
        &call_body,
    )?;
    r.check(
        "mock-title: a call with a key is not served either (the orchestrator holds none, ADR 0123)",
        &answer,
        "404",
    );
    empty()
}
