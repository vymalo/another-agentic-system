//! The agent under an access tier, the agent that runs a helper as a session and the team.

use anyhow::Result;

use super::*;

pub(super) fn run(r: &mut Report, urls: &Urls) -> Result<()> {
    tiered(r, &urls.tiered)?;
    child_sessions(r, &urls.sessions)?;
    team(r, &urls.team)
}

/// A JSON-RPC request with the bearer token and, when `activate` names an extension, the
/// `A2A-Extensions` header: the raw answer.
fn post(base: &str, activate: Option<&str>, body: &str) -> Result<String> {
    let url = format!("{base}/a2a");
    let header = activate.map(|ext| format!("A2A-Extensions: {ext}"));
    let mut args = vec![
        "-X",
        "POST",
        &url,
        "-H",
        AUTH,
        "-H",
        "content-type: application/json",
    ];
    if let Some(header) = &header {
        args.extend(["-H", header]);
    }
    args.extend(["--data-binary", "@-"]);
    curl(&args, body)
}

/// A `SendStreamingMessage` to mock-tiered: `activate` sends the header, `tier` (may be empty) is
/// the tier in the message's metadata under the extension's URI. The data lines of the answer.
fn under_tier(base: &str, activate: bool, tier: &str) -> Result<String> {
    let body = jq(
        &["-n", "--arg", "t", tier, "--arg", "u", TIER_EXT],
        r#"
    {jsonrpc: "2.0", id: "check-1", method: "SendStreamingMessage",
     params: {message: ({messageId: "check-msg", role: "ROLE_USER", parts: [{text: "fix the test"}]}
              + (if $t == "" then {} else {metadata: {($u): {tier: $t}}} end))}}"#,
        "",
    )?;
    Ok(data_lines(&post(
        base,
        activate.then_some(TIER_EXT),
        &body,
    )?))
}

/// The access tier (access-tier/v1, ADR 0061, cargo xtask dev e2e tier): the card with the four tiers and
/// the default, the tier echoed on the task and the `working` update of a request that activates
/// the extension and names one, and the answer of the agent's default otherwise.
fn tiered(r: &mut Report, base: &str) -> Result<()> {
    println!("== the agent that works under an access tier: {base} (mock-tiered)");
    let card = card(base)?;
    r.check(
        "mock-tiered card: its name, streaming, a JSONRPC interface on the same host",
        jqr(
            &card,
            &format!(
                r#"[.name, .capabilities.streaming, (.supportedInterfaces[0].url | startswith("{base}/")), .supportedInterfaces[0].protocolVersion] | join(",")"#
            ),
        )?,
        "mock-tiered,true,true,1.0",
    );
    r.check(
        "mock-tiered card: it lists access-tier/v1, not required, with the four tiers and the default auto",
        jq(
            &["-r", "--arg", "u", TIER_EXT],
            r#".capabilities.extensions[] | select(.uri == $u) | [.required, (.params.tiers | join("<")), .params.default] | join(",")"#,
            &card,
        )?,
        "false,plan<edits<auto<bypass,auto",
    );
    r.check(
        "mock-tiered: no token -> 401",
        http_status(&["-X", "POST", &format!("{base}/a2a"), "-d", "{}"])?,
        "401",
    );
    const ANSWER: &str = r#"select(.result.statusUpdate.status.state == "TASK_STATE_COMPLETED") | .result.statusUpdate.status.message.parts[0].text"#;
    for tier in ["plan", "edits", "auto", "bypass"] {
        let events = under_tier(base, true, tier)?;
        r.check(
            format!("mock-tiered: the tier {tier}, activated: submitted, working, completed, the tier echoed on the task and the working update and not on the end"),
            commas(&jq(
                &["-r", "--arg", "u", TIER_EXT],
                r#".result | (.task // .statusUpdate) as $e | "\($e.status.state | sub("TASK_STATE_"; "") | ascii_downcase)=\($e.metadata[$u].tier // "-")""#,
                &events,
            )?),
            &format!("submitted={tier},working={tier},completed=-"),
        );
        r.check(
            format!("mock-tiered: the tier {tier}, activated: the answer says which tier it worked under"),
            jqr(&events, ANSWER)?,
            &format!("Worked under the tier: {tier}."),
        );
    }
    r.check(
        "mock-tiered: a tier named but the extension not activated is not read: the agent's default, nothing echoed",
        commas(&jq(
            &["-r", "--arg", "u", TIER_EXT],
            r#".result | (.task // .statusUpdate) as $e | "\($e.metadata[$u].tier // "-")""#,
            &under_tier(base, false, "bypass")?,
        )?),
        "-,-,-",
    );
    r.check(
        "mock-tiered: no tier named, the extension not activated: the answer of the agent's default",
        jqr(&under_tier(base, false, "")?, ANSWER)?,
        "Worked under no tier named: my default, auto.",
    );
    r.check(
        "mock-tiered: GetTask -> completed",
        jqr(
            &rpc(base, "GetTask")?,
            r#"[.result.id, .result.status.state] | join(" ")"#,
        )?,
        "task-check TASK_STATE_COMPLETED",
    );
    r.check(
        "mock-tiered: CancelTask -> canceled",
        jqr(&rpc(base, "CancelTask")?, ".result.status.state")?,
        "TASK_STATE_CANCELED",
    );
    r.check(
        "mock-tiered: SubscribeToTask -> task not found (-32001)",
        jqr(&rpc(base, "SubscribeToTask")?, ".error.code")?,
        "-32001",
    );
    r.check(
        "mock-tiered: unknown method -> -32601",
        jqr(&rpc(base, "message/send")?, ".error.code")?,
        "-32601",
    );
    Ok(())
}

/// A `GetTask`, `SubscribeToTask` or `CancelTask` of `task` to mock-sessions; `activate` sends the
/// header. The raw answer.
fn session_call(base: &str, method: &str, task: &str, activate: bool) -> Result<String> {
    let body = jq(
        &["-n", "--arg", "m", method, "--arg", "id", task],
        r#"{jsonrpc: "2.0", id: "check-1", method: $m, params: {id: $id}}"#,
        "",
    )?;
    post(base, activate.then_some(SESSIONS_EXT), &body)
}

/// A person's `SendStreamingMessage` to mock-sessions (activated); `metadata` is the object under
/// the extension. The raw answer.
fn person(base: &str, text: &str, context: &str, metadata: &str) -> Result<String> {
    let body = jq(
        &[
            "-n",
            "--arg",
            "t",
            text,
            "--arg",
            "c",
            context,
            "--argjson",
            "md",
            metadata,
            "--arg",
            "u",
            SESSIONS_EXT,
            "--arg",
            "task",
            "",
        ],
        r#"{jsonrpc: "2.0", id: "check-1", method: "SendStreamingMessage", params: {message: ({role: "ROLE_USER", messageId: "msg-person", contextId: $c, parts: [{text: $t}], metadata: {($u): $md}, extensions: [$u]} + (if $task == "" then {} else {taskId: $task} end))}}"#,
        "",
    )?;
    post(base, Some(SESSIONS_EXT), &body)
}

/// The agent that runs a helper as a session (child-sessions/v1, ADR 0072,
/// cargo xtask dev e2e child-sessions): its card with the helper and the bound, the parent's stream, the
/// parent task with its sessions only for a request that activates the extension, the round (a task
/// id ending `-s1`) served by task, and a person's starts, messages and closes.
fn child_sessions(r: &mut Report, base: &str) -> Result<()> {
    println!("== the agent that runs a helper as a session: {base} (mock-sessions)");
    let card = card(base)?;
    r.check(
        "mock-sessions card: its name, streaming, a JSONRPC interface on the same host",
        jqr(
            &card,
            &format!(
                r#"[.name, .capabilities.streaming, (.supportedInterfaces[0].url | startswith("{base}/")), .supportedInterfaces[0].protocolVersion] | join(",")"#
            ),
        )?,
        "mock-sessions,true,true,1.0",
    );
    r.check(
        "mock-sessions card: it lists child-sessions/v1, steps/v1, usage/v1 and steer/v1, none required",
        jqr(
            &card,
            r#"[.capabilities.extensions[] | "\(.uri | split("/") | .[-2])=\(.required)"] | join(",")"#,
        )?,
        "child-sessions=false,steps=false,usage=false,steer=false",
    );
    r.check(
        "mock-sessions card: the params of child-sessions/v1 are one helper, planner, and maxOpen 4",
        jq(
            &["-r", "--arg", "u", SESSIONS_EXT],
            r#".capabilities.extensions[] | select(.uri == $u) | .params | [(.agents | map(.name) | join("+")), .maxOpen] | join(" ")"#,
            &card,
        )?,
        "planner 4",
    );
    r.check(
        "mock-sessions: no token -> 401",
        http_status(&["-X", "POST", &format!("{base}/a2a"), "-d", "{}"])?,
        "401",
    );
    parent(r, base)?;
    tasks_and_rounds(r, base)?;
    persons(r, base)?;
    Ok(())
}

/// The parent's stream.
fn parent(r: &mut Report, base: &str) -> Result<()> {
    r.check(
        "mock-sessions: any request streams submitted, working, the session opened, the start step, the helper's call, the step done, the parent's call, completed",
        frames(base, "delegate this")?,
        "submitted,working,working,working,working,working,working,completed",
    );
    r.check(
        "mock-sessions: the first Task says its sessions, none yet, and the one event is opened (round 1 working, no message), as adam sends them",
        jq(
            &["-rs", "--arg", "u", SESSIONS_EXT],
            r#"
     [.[].result | (.task // .statusUpdate) as $e | $e.metadata[$u] // empty | if has("sessions") then "sessions=\(.sessions | length)" else "\(.event) \(.round.number) \(.round.state) \(.session) \(.by)" end] | join("|")"#,
            &stream(base, "delegate this")?,
        )?,
        "sessions=0|opened 1 TASK_STATE_WORKING task-check-msg-s1 agent",
    );
    r.check(
        "mock-sessions: the call of the helper is reported on the parent's task under the start step, and so is the parent's own",
        jq(
            &["-rs", "--arg", "u", USAGE_EXT],
            r#"[.[].result.statusUpdate.metadata[$u] // empty | "\(.call):\(.model):\(.totalTokens):\(.stepId // "-")"] | join(",")"#,
            &stream(base, "delegate this")?,
        )?,
        "h1:glm-5.3-mini:450:tool:s1,p1:glm-5.3:1100:-",
    );
    r.check(
        "mock-sessions: [mock:sessions-poll] streams the same states with no sessions object and no event (an agent that says none)",
        jq(
            &["-rs", "--arg", "u", SESSIONS_EXT],
            "[.[].result | (.task // .statusUpdate) | .metadata[$u] // empty] | length",
            &stream(base, "delegate this [mock:sessions-poll]")?,
        )?,
        "0",
    );
    r.check(
        "mock-sessions: the stream's context is ctx- and the task's id (the first message of a thread names none)",
        jqr(
            &stream_without_context(base, "delegate this")?,
            "select(.result.task) | .result.task.contextId",
        )?,
        "ctx-task-check-msg",
    );
    Ok(())
}

/// GetTask and SubscribeToTask of the parent and of a round.
fn tasks_and_rounds(r: &mut Report, base: &str) -> Result<()> {
    // The answer of a call over one task, read with the two extension URIs as `$u` and `$v`.
    let read = |method: &str, task: &str, activate: bool, filter: &str| -> Result<String> {
        jq(
            &["-r", "--arg", "u", SESSIONS_EXT, "--arg", "v", USAGE_EXT],
            filter,
            &session_call(base, method, task, activate)?,
        )
    };
    r.check(
        "mock-sessions: GetTask of the parent, activated -> its totals (both models) and one session, working, whose round 1 is working",
        read(
            "GetTask",
            "task-check-msg",
            true,
            r#".result | [(.metadata[$u].sessions | map("\(.session) \(.agent) \(.state) \(.keepOpen) \(.round.number) \(.round.taskId) \(.round.state)") | join("|")), (.metadata[$v].totals | map("\(.model):\(.totalTokens)") | join(","))] | join(" ; ")"#,
        )?,
        "task-check-msg-s1 planner working false 1 task-check-msg-s1 TASK_STATE_WORKING ; glm-5.3:1100,glm-5.3-mini:450",
    );
    let of_parent = read("GetTask", "task-check-msg", true, ".result.contextId")?;
    let of_round = read(
        "GetTask",
        "task-check-msg-s1",
        true,
        ".result.metadata[$u].parentContextId",
    )?;
    r.check(
        "mock-sessions: the parent's context is one value: the stream's, the task's and the round's parentContextId",
        format!("{of_parent} {of_round}"),
        "ctx-task-check-msg ctx-task-check-msg",
    );
    r.check(
        "mock-sessions: GetTask of the parent, not activated -> the usage totals and nothing of sessions",
        read(
            "GetTask",
            "task-m1",
            false,
            r#"[(.result.metadata | has($u)), (.result.metadata[$v].totals | map(.model) | join(","))] | join(" ")"#,
        )?,
        "false glm-5.3,glm-5.3-mini",
    );
    r.check(
        "mock-sessions: the session's context is not the task's",
        read(
            "GetTask",
            "task-m1",
            true,
            ".result | (.metadata[$u].sessions[0].contextId != .contextId)",
        )?,
        "true",
    );
    r.check(
        "mock-sessions: GetTask of the round, activated -> completed, its session object (round 1, by the agent, closed) and its own totals",
        read(
            "GetTask",
            "task-m1-s1",
            true,
            r#".result | [.status.state, .metadata[$u].session, .metadata[$u].round, .metadata[$u].by, .metadata[$u].state, (.metadata[$v].totals | map("\(.model):\(.totalTokens)") | join(","))] | join(" ")"#,
        )?,
        "TASK_STATE_COMPLETED task-m1-s1 1 agent closed glm-5.3-mini:450",
    );
    r.check(
        "mock-sessions: GetTask of the round, not activated -> InvalidParams (-32602)",
        read("GetTask", "task-m1-s1", false, ".error.code")?,
        "-32602",
    );
    let subscribed = |activate: bool| -> Result<String> {
        Ok(data_lines(&session_call(
            base,
            "SubscribeToTask",
            "task-m1-s1",
            activate,
        )?))
    };
    r.check(
        "mock-sessions: SubscribeToTask of the round, activated -> the task, a step, its call, the step done, completed",
        commas(&jqr(
            &subscribed(true)?,
            r#".result | (.task // .statusUpdate) | .status.state | sub("TASK_STATE_"; "") | ascii_downcase"#,
        )?),
        "working,working,working,working,completed",
    );
    r.check(
        "mock-sessions: SubscribeToTask of the round, activated -> the round's own context and the object on the ending status",
        jq(
            &["-r", "--arg", "u", SESSIONS_EXT],
            r#".result | (.task // .statusUpdate) | select(.status.state == "TASK_STATE_COMPLETED") | [.contextId, .metadata[$u].session, .metadata[$u].state, .status.message.parts[0].text] | join(" ")"#,
            &subscribed(true)?,
        )?,
        "ctx-task-m1-s1 task-m1-s1 closed planner: done",
    );
    r.check(
        "mock-sessions: SubscribeToTask of the round, not activated -> InvalidParams (-32602)",
        read("SubscribeToTask", "task-m1-s1", false, ".error.code")?,
        "-32602",
    );
    r.check(
        "mock-sessions: SubscribeToTask of any other task -> task not found (-32001)",
        read("SubscribeToTask", "task-m1", true, ".error.code")?,
        "-32001",
    );
    r.check(
        "mock-sessions: CancelTask -> canceled",
        jqr(&rpc(base, "CancelTask")?, ".result.status.state")?,
        "TASK_STATE_CANCELED",
    );
    r.check(
        "mock-sessions: unknown method -> -32601",
        jqr(&rpc(base, "message/send")?, ".error.code")?,
        "-32601",
    );
    Ok(())
}

/// A person's start, message and close, and the rounds that follow.
fn persons(r: &mut Report, base: &str) -> Result<()> {
    const SESSION: &str = "ctx-task-parent.keep-true.msg-person";
    let child = format!("ctx-{SESSION}");
    let slurped = |raw: String, filter: &str| -> Result<String> {
        jq(
            &["-rs", "--arg", "u", SESSIONS_EXT],
            filter,
            &data_lines(&raw),
        )
    };
    r.check(
        "mock-sessions: a person's start -> round 1's task, in a context of its own, whose object says by person, keepOpen and the parent's context",
        slurped(
            person(
                base,
                "list the writers",
                "ctx-task-parent",
                r#"{"start":{"agent":"planner","description":"Find the writers","keepOpen":true}}"#,
            )?,
            r#"[.[0].result.task | .id, .contextId, (.metadata[$u] | "\(.round) \(.by) \(.keepOpen) \(.parentContextId) \(.session)")] | join(" ; ")"#,
        )?,
        &format!("{SESSION} ; {child} ; 1 person true ctx-task-parent {SESSION}"),
    );
    r.check(
        "mock-sessions: a start with no description -> InvalidParams (-32602), adam's words",
        jqr(
            &person(
                base,
                "x",
                "ctx-task-parent",
                r#"{"start":{"agent":"planner","keepOpen":true}}"#,
            )?,
            r#"[.error.code, .error.message] | join(" ")"#,
        )?,
        "-32602 `start.description` is missing: it is a string",
    );
    r.check(
        "mock-sessions: a start whose text starts [mock:refuse-working] -> UnsupportedOperation (-32004), adam's words",
        jqr(
            &person(
                base,
                "[mock:refuse-working] x",
                "ctx-task-parent",
                r#"{"start":{"agent":"planner","description":"d"}}"#,
            )?,
            r#"[.error.code, (.error.message | .[0:30])] | join(" ")"#,
        )?,
        "-32004 4 rounds are already working i",
    );
    r.check(
        "mock-sessions: a message to the child context -> round 2 of the session, working, by person",
        slurped(
            person(base, "now the editors", &child, "{}")?,
            r#"[.[0].result.task | .id, (.metadata[$u] | "\(.round) \(.state)")] | join(" ")"#,
        )?,
        &format!("{SESSION}.r2 2 working"),
    );
    r.check(
        "mock-sessions: a message whose text starts [mock:refuse-rounds] -> UnsupportedOperation (-32004), adam's words",
        jqr(
            &person(base, "[mock:refuse-rounds] x", &child, "{}")?,
            r#"[.error.code, (.error.message | .[0:30])] | join(" ")"#,
        )?,
        "-32004 session S has had 20 rounds, t",
    );
    r.check(
        "mock-sessions: a close -> a task of the child context whose session says closed",
        slurped(
            person(base, "close", &child, r#"{"close":{"cancel":false}}"#)?,
            r#".[0].result.task | [.id, .contextId, .metadata[$u].state] | join(" ")"#,
        )?,
        &format!("{SESSION}.close {child} closed"),
    );
    r.check(
        "mock-sessions: SubscribeToTask of round 2 of a kept-open session -> working, working, then completed with the session idle",
        slurped(
            session_call(base, "SubscribeToTask", &format!("{SESSION}.r2"), true)?,
            r#"[.[].result | (.task // .statusUpdate) | (.status.state | sub("TASK_STATE_"; "") | ascii_downcase) + ((.metadata[$u].state // "") | if . == "" then "" else ":" + . end)] | join(",")"#,
        )?,
        "working:working,working,completed:idle",
    );
    let read = |method: &str, task: &str, filter: &str| -> Result<String> {
        jq(
            &["-r", "--arg", "u", SESSIONS_EXT],
            filter,
            &session_call(base, method, task, true)?,
        )
    };
    r.check(
        "mock-sessions: GetTask of round 1 of a one-shot session -> completed, the session closed",
        read(
            "GetTask",
            "ctx-task-parent.keep-false.msg-x",
            r#".result | [.status.state, .metadata[$u].round, .metadata[$u].state, .metadata[$u].parentContextId] | join(" ")"#,
        )?,
        "TASK_STATE_COMPLETED 1 closed ctx-task-parent",
    );
    r.check(
        "mock-sessions: CancelTask of round 2 of a person's kept-open session -> canceled, in the child's context, the session idle",
        read(
            "CancelTask",
            "ctx-task-parent.keep-true.msg-x.r2",
            r#".result | [.status.state, .contextId, .metadata[$u].round, .metadata[$u].state] | join(" ")"#,
        )?,
        "TASK_STATE_CANCELED ctx-ctx-task-parent.keep-true.msg-x 2 idle",
    );
    Ok(())
}

/// The last text of the stream a message that starts "You are @NAME," gets.
fn member(base: &str, name: &str) -> Result<String> {
    let body = jq(
        &[
            "-n",
            "--arg",
            "t",
            &format!("You are @{name}, a member of a team.\n[person]\nhi"),
        ],
        r#"{jsonrpc: "2.0", id: "check-1", method: "SendStreamingMessage", params: {message: {messageId: "check-team", role: "ROLE_USER", parts: [{text: $t}]}}}"#,
        "",
    )?;
    let answer = curl(
        &[
            "-X",
            "POST",
            &format!("{base}/a2a"),
            "-H",
            AUTH,
            "-H",
            "Content-Type: application/json",
            "-d",
            "@-",
        ],
        &body,
    )?;
    jq(
        &["-rs"],
        r#"[.[].result.statusUpdate.status | select(.state == "TASK_STATE_COMPLETED") | .message.parts[0].text] | last"#,
        &data_lines(&answer),
    )
}

/// The members of a team (mock-team, cargo xtask dev e2e team): each hands off with its last line.
fn team(r: &mut Report, base: &str) -> Result<()> {
    println!("== the members of a team: {base} (mock-team, cargo xtask dev e2e team)");
    let last_line = |name: &str, n: usize| -> Result<String> {
        let text = member(base, name)?;
        Ok(cut(text.lines().last().unwrap_or_default(), n))
    };
    r.check(
        "mock-team: the planner's last line hands off to @writer",
        last_line("planner", 9)?,
        "@writer W",
    );
    r.check(
        "mock-team: the writer's last line hands off to @reviewer",
        last_line("writer", 11)?,
        "@reviewer C",
    );
    r.check(
        "mock-team: the reviewer's last line asks for a checkpoint",
        last_line("reviewer", 15)?,
        "[checkpoint: Th",
    );
    r.check(
        "mock-team: no token -> 401",
        http_status(&["-X", "POST", &format!("{base}/a2a"), "-d", "{}"])?,
        "401",
    );
    Ok(())
}
