use super::*;

// ------------------------------------------------------------------ A2UI (ADR 0013)

pub(super) fn surface_ops() -> Value {
    json!([
        {"version": "1.0", "createSurface": {"surfaceId": "s1", "catalogId": "c"}},
        {"version": "1.0", "updateComponents": {"surfaceId": "s1", "components": []}}
    ])
}

/// A data part the way the A2UI extension spells it: `metadata.mimeType`.
pub(super) fn ui_part(data: Value) -> Part {
    let mut p = Part::data(data);
    p.metadata = Some(HashMap::from([(
        "mimeType".to_owned(),
        json!("application/a2ui+json"),
    )]));
    p
}

fn ui_ops(env: &AgentEnvelope) -> &Vec<Value> {
    let Some(AgentUpdate::Ui { operations }) = &env.update else {
        panic!("not a ui update: {env:?}");
    };
    operations
}

pub(super) fn ok(v: Vec<Result<AgentEnvelope, AgentError>>) -> Vec<AgentEnvelope> {
    v.into_iter().map(Result::unwrap).collect()
}

#[test]
fn an_agent_message_with_text_and_a_surface_maps_to_two_envelopes() {
    let mut message = Message::new(
        Role::Agent,
        vec![Part::text("Here is the form"), ui_part(surface_ops())],
    );
    message.message_id = "m-1".into();
    message.task_id = Some(T.into());
    message.context_id = Some(C.into());
    let envs = ok(StreamMapper::default().map(StreamResponse::Message(message)));
    assert_eq!(envs.len(), 2);
    assert_eq!(envs[0].key, IdemKey::Task("a2a:msg:m-1".into()));
    assert!(matches!(envs[0].update, Some(AgentUpdate::Message { .. })));
    assert_eq!(envs[1].key, IdemKey::Task("a2a:msg:m-1:ui:1".into()));
    assert_eq!(envs[1].task_id, T);
    assert_eq!(envs[1].task_state, None);
    assert_eq!(Value::Array(ui_ops(&envs[1]).clone()), surface_ops());
}

#[test]
fn a_message_of_only_a_surface_has_no_text_envelope() {
    let mut message = Message::new(Role::Agent, vec![ui_part(surface_ops())]);
    message.message_id = "m-2".into();
    message.task_id = Some(T.into());
    let envs = ok(StreamMapper::default().map(StreamResponse::Message(message)));
    assert_eq!(envs.len(), 1);
    assert_eq!(envs[0].key, IdemKey::Task("a2a:msg:m-2:ui:0".into()));
}

fn trusted_message(id: &str, entry: Value) -> Message {
    let mut message = Message::new(Role::Agent, vec![]);
    message.message_id = id.into();
    message.task_id = Some(T.into());
    message.context_id = Some(C.into());
    message.metadata = Some(HashMap::from([(
        TRUSTED_COMPONENTS_EXTENSION.to_owned(),
        entry,
    )]));
    message
}

#[test]
fn a_message_with_text_and_a_trusted_request_maps_to_two_envelopes() {
    let mut message = Message::new(Role::Agent, vec![Part::text("Use this widget")]);
    message.message_id = "m-4".into();
    message.task_id = Some(T.into());
    message.context_id = Some(C.into());
    message.metadata = Some(HashMap::from([(
        TRUSTED_COMPONENTS_EXTENSION.to_owned(),
        json!({"component": "McpCredential", "hints": {"name": "My search"}}),
    )]));
    let envs = ok(StreamMapper::default().map(StreamResponse::Message(message)));
    assert_eq!(envs.len(), 2);
    assert_eq!(envs[0].key, IdemKey::Task("a2a:msg:m-4".into()));
    assert!(matches!(envs[0].update, Some(AgentUpdate::Message { .. })));
    assert_eq!(envs[1].key, IdemKey::Task("a2a:msg:m-4:trusted".into()));
    let Some(AgentUpdate::TrustedRequest(request)) = &envs[1].update else {
        panic!("not a trusted request: {envs:?}");
    };
    assert_eq!(
        request.component,
        orch_core::TrustedComponent::McpCredential
    );
    assert_eq!(request.hints.name.as_deref(), Some("My search"));
}

#[test]
fn a_message_of_only_a_trusted_request_is_the_request() {
    let message = trusted_message("m-5", json!({"component": "McpCredential", "hints": {}}));
    let envs = ok(StreamMapper::default().map(StreamResponse::Message(message)));
    assert_eq!(envs.len(), 1);
    assert_eq!(envs[0].key, IdemKey::Task("a2a:msg:m-5:trusted".into()));
    assert!(matches!(
        envs[0].update,
        Some(AgentUpdate::TrustedRequest(_))
    ));
}

#[test]
fn a_trusted_request_on_the_status_message_of_an_input_required_task_is_the_request() {
    let message = trusted_message(
        "m-6",
        json!({"component": "McpCredential", "hints": {"name": "My search"}}),
    );
    let envs =
        ok(StreamMapper::default().map(status_update(TaskState::InputRequired, Some(message))));
    let trusted: Vec<_> = envs
        .iter()
        .filter(|e| matches!(e.update, Some(AgentUpdate::TrustedRequest(_))))
        .collect();
    assert_eq!(trusted.len(), 1, "{envs:?}");
    assert_eq!(
        trusted[0].key,
        IdemKey::Task(format!("a2a:{T}:status-msg:m-6:trusted"))
    );
    let Some(AgentUpdate::TrustedRequest(request)) = &trusted[0].update else {
        panic!("not a trusted request");
    };
    assert_eq!(
        request.component,
        orch_core::TrustedComponent::McpCredential
    );
    assert_eq!(request.hints.name.as_deref(), Some("My search"));
}

fn questions_message(id: &str, set: Value) -> Message {
    let mut message = Message::new(
        Role::Agent,
        vec![
            Part::text("Before I book\n1. Which venue?"),
            Part::data(set).with_media_type(orch_core::QUESTIONS_SET_MEDIA_TYPE),
        ],
    );
    message.message_id = id.into();
    message
}

fn a_set() -> Value {
    json!({"v": 1, "askId": "ask-1", "questions": [
        {"id": "venue", "kind": "single", "prompt": "Which venue?",
         "options": [{"id": "a", "label": "Ilomba"}, {"id": "b", "label": "Framotel"}]}]})
}

#[test]
fn a_question_set_on_the_status_of_an_input_required_task_comes_before_the_status() {
    let message = questions_message("m-q1", a_set());
    let envs =
        ok(StreamMapper::default().map(status_update(TaskState::InputRequired, Some(message))));
    let at = envs
        .iter()
        .position(|e| matches!(e.update, Some(AgentUpdate::QuestionsAsked(_))))
        .unwrap_or_else(|| panic!("no questions_asked: {envs:?}"));
    assert_eq!(
        envs[at].key,
        IdemKey::Task(format!("a2a:{T}:status-msg:m-q1:questions"))
    );
    let Some(AgentUpdate::QuestionsAsked(asked)) = &envs[at].update else {
        panic!()
    };
    assert_eq!(asked.ask_id, "ask-1");
    let status = envs
        .iter()
        .position(|e| matches!(e.update, Some(AgentUpdate::Status { .. })))
        .expect("the status");
    assert!(
        at < status,
        "the set is read before the status makes the interrupt"
    );
}

#[test]
fn a_set_whose_whole_numbers_arrive_as_doubles_is_read() {
    // What the A2A wire makes of an agent's integers (a protobuf `Struct`): `1` arrives as `1.0`.
    let set = json!({"v": 1.0, "askId": "ask-d", "questions": [
        {"id": "venue", "kind": "single", "prompt": "Which venue?",
         "options": [{"id": "a", "label": "Ilomba"}, {"id": "b", "label": "Framotel"}]},
        {"id": "extras", "kind": "multiple", "prompt": "Which extras?", "min": 1.0, "max": 2.0,
         "options": [{"id": "x", "label": "Projector"}, {"id": "y", "label": "Coffee"}]},
        {"id": "note", "kind": "text", "prompt": "Anything else?", "maxLength": 500.0,
         "required": false}]});
    let message = questions_message("m-qd", set);
    let envs =
        ok(StreamMapper::default().map(status_update(TaskState::InputRequired, Some(message))));
    let asked = envs
        .iter()
        .find_map(|e| match &e.update {
            Some(AgentUpdate::QuestionsAsked(asked)) => Some(asked),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no questions_asked: {envs:?}"));
    assert_eq!(asked.ask_id, "ask-d");
    assert_eq!(
        asked
            .set
            .questions
            .iter()
            .map(|q| q.id.as_str())
            .collect::<Vec<_>>(),
        ["venue", "extras", "note"]
    );
}

#[test]
fn whole_doubles_are_integers_and_the_rest_is_kept() {
    let read = whole_doubles(
        &json!({"a": [1.0, 2, 2.5, -3.0], "b": {"c": 9_007_199_254_740_992.0_f64, "d": "1.0"}}),
    );
    assert!(read["a"][0].is_i64() && read["a"][0] == 1);
    assert!(read["a"][1].is_u64() && read["a"][1] == 2);
    assert!(read["a"][2].is_f64());
    assert!(read["a"][3].is_i64() && read["a"][3] == -3);
    assert!(read["b"]["c"].is_f64(), "beyond 2^53 - 1 stays a double");
    assert_eq!(read["b"]["d"], "1.0");
}

#[test]
fn a_set_that_breaks_a_rule_is_not_read_and_the_words_stay_the_question() {
    let mut set = a_set();
    set["questions"][0]["kind"] = json!("ranking");
    let message = questions_message("m-q2", set);
    let envs =
        ok(StreamMapper::default().map(status_update(TaskState::InputRequired, Some(message))));
    assert!(
        !envs
            .iter()
            .any(|e| matches!(e.update, Some(AgentUpdate::QuestionsAsked(_))))
    );
    assert!(
        envs.iter().any(|e| matches!(
            &e.update,
            Some(AgentUpdate::Status { detail: Some(d), .. }) if d.contains("Which venue?")
        )),
        "{envs:?}"
    );
}

#[test]
fn a_set_on_a_status_that_is_not_input_required_is_not_read() {
    let message = questions_message("m-q3", a_set());
    let envs = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(message))));
    assert!(
        !envs
            .iter()
            .any(|e| matches!(e.update, Some(AgentUpdate::QuestionsAsked(_))))
    );
}

#[test]
fn a_trusted_request_on_a_status_that_is_not_input_required_is_not_read() {
    let message = trusted_message("m-7", json!({"component": "McpCredential", "hints": {}}));
    let envs = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(message))));
    assert!(
        !envs
            .iter()
            .any(|e| matches!(e.update, Some(AgentUpdate::TrustedRequest(_)))),
        "{envs:?}"
    );
}

#[test]
fn the_same_status_message_twice_is_one_request() {
    let message = trusted_message("m-10", json!({"component": "McpCredential", "hints": {}}));
    let mut mapper = StreamMapper::default();
    let once = ok(mapper.map(status_update(
        TaskState::InputRequired,
        Some(message.clone()),
    )));
    let again = ok(mapper.map(status_update(TaskState::InputRequired, Some(message))));
    let key = |envs: &[AgentEnvelope]| {
        envs.iter()
            .find(|e| matches!(e.update, Some(AgentUpdate::TrustedRequest(_))))
            .map(|e| e.key.clone())
    };
    assert_eq!(
        key(&once),
        Some(IdemKey::Task(format!("a2a:{T}:status-msg:m-10:trusted")))
    );
    assert_eq!(key(&once), key(&again));
}

#[test]
fn a_later_question_on_the_same_task_is_a_second_request() {
    let first = trusted_message("m-8", json!({"component": "McpCredential", "hints": {}}));
    let second = trusted_message("m-9", json!({"component": "McpCredential", "hints": {}}));
    let mut mapper = StreamMapper::default();
    let one = ok(mapper.map(status_update(TaskState::InputRequired, Some(first))));
    let two = ok(mapper.map(status_update(TaskState::InputRequired, Some(second))));
    let key = |envs: &[AgentEnvelope]| {
        envs.iter()
            .find(|e| matches!(e.update, Some(AgentUpdate::TrustedRequest(_))))
            .map(|e| e.key.clone())
    };
    assert_eq!(
        key(&one),
        Some(IdemKey::Task(format!("a2a:{T}:status-msg:m-8:trusted")))
    );
    assert_eq!(
        key(&two),
        Some(IdemKey::Task(format!("a2a:{T}:status-msg:m-9:trusted")))
    );
    assert_ne!(key(&one), key(&two));
}

#[test]
fn a_trusted_request_this_build_does_not_draw_is_not_read() {
    for entry in [
        // a component with no API yet (the ADR's other three)
        json!({"component": "ModelServer", "hints": {}}),
        // no hints
        json!({"component": "McpCredential"}),
        // hints out of bounds
        json!({"component": "McpCredential", "hints": {"scopes": ["has space"]}}),
        // not an object
        json!("McpCredential"),
    ] {
        let message = trusted_message("m-6", entry.clone());
        assert!(
            StreamMapper::default()
                .map(StreamResponse::Message(message))
                .is_empty(),
            "{entry}"
        );
    }
}

#[test]
fn a_surface_message_without_a_task_is_unsupported_like_any_message() {
    let mut m = StreamMapper::default();
    let mut message = Message::new(Role::Agent, vec![ui_part(surface_ops())]);
    message.message_id = "m-3".into();
    let out = m.map(StreamResponse::Message(message));
    assert!(matches!(out.as_slice(), [Err(AgentError::Unsupported(_))]));
}

#[test]
fn a_user_message_with_a_surface_is_ignored() {
    let message = Message::new(Role::User, vec![ui_part(surface_ops())]);
    assert!(
        StreamMapper::default()
            .map(StreamResponse::Message(message))
            .is_empty()
    );
}

#[test]
fn a_status_message_surface_comes_before_the_status() {
    let mut m = msg("sm-1", Role::Agent, "Fill this in");
    m.parts.push(ui_part(surface_ops()));
    let envs = ok(StreamMapper::default().map(status_update(TaskState::InputRequired, Some(m))));
    assert_eq!(envs.len(), 2);
    assert_eq!(
        envs[0].key,
        IdemKey::Task("a2a:task-1:status-msg:sm-1:ui:1".into())
    );
    assert!(matches!(envs[0].update, Some(AgentUpdate::Ui { .. })));
    assert_eq!(envs[0].task_state, None);
    assert_eq!(envs[1].task_state, Some(AgentTaskState::InputRequired));
    assert_eq!(
        envs[1].update,
        Some(AgentUpdate::Status {
            network_tier: None,
            state: AgentTaskState::InputRequired,
            detail: Some("Fill this in".into()),
            tier: None,
        }),
        "the detail is the text only, never the A2UI JSON"
    );
}

#[test]
fn a_status_message_without_an_id_uses_a_turn_key() {
    let mut m = Message::new(Role::Agent, vec![ui_part(surface_ops())]);
    m.message_id.clear();
    let envs = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    assert_eq!(
        envs[0].key,
        IdemKey::Turn("task-1:status-ui:working:0".into())
    );
}

#[test]
fn an_artifact_of_only_a_surface_maps_to_no_artifact() {
    let a = art("a-ui", Some("form"), vec![ui_part(surface_ops())]);
    let envs = ok(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    assert_eq!(envs.len(), 1, "{envs:?}");
    assert_eq!(
        envs[0].key,
        IdemKey::Task("a2a:task-1:artifact:a-ui:ui:0".into())
    );
    assert!(matches!(envs[0].update, Some(AgentUpdate::Ui { .. })));
}

#[test]
fn a_mixed_artifact_keeps_its_text_and_never_prints_the_surface_as_json() {
    let a = art(
        "a-mix",
        Some("report"),
        vec![Part::text("summary"), ui_part(surface_ops())],
    );
    let envs = ok(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    assert_eq!(envs.len(), 2);
    assert_eq!(
        envs[0].key,
        IdemKey::Task("a2a:task-1:artifact:a-mix".into())
    );
    assert_eq!(
        envs[0].update,
        Some(AgentUpdate::Artifact {
            name: "report".into(),
            mime_type: None,
            uri: None,
            text: Some("summary".into()),
        })
    );
    assert_eq!(
        envs[1].key,
        IdemKey::Task("a2a:task-1:artifact:a-mix:ui:1".into())
    );
}

#[test]
fn a_chunked_surface_is_emitted_once_and_matches_the_snapshot() {
    let mut m = StreamMapper::default();
    let first = art("a-c", Some("form"), vec![Part::text("intro")]);
    assert!(m.map(artifact_update(first, None, None)).is_empty());
    let more = art("a-c", None, vec![ui_part(surface_ops())]);
    let live = ok(m.map(artifact_update(more, Some(true), Some(true))));
    let snap = task_envelopes(&task(
        TaskState::Working,
        vec![
            art("a-c", Some("form"), vec![Part::text("intro")]),
            art("a-c", None, vec![ui_part(surface_ops())]),
        ],
        None,
    ));
    let keys = |v: &[AgentEnvelope]| v.iter().map(|e| e.key.clone()).collect::<Vec<_>>();
    assert_eq!(
        keys(&live),
        keys(&snap[..2]),
        "a poll and the stream collapse"
    );
}

#[test]
fn a_task_snapshot_carries_surfaces_of_artifacts_and_of_the_status_message() {
    let mut sm = msg("sm-9", Role::Agent, "pick");
    sm.parts.push(ui_part(surface_ops()));
    let t = task(
        TaskState::InputRequired,
        vec![art("a-1", None, vec![ui_part(surface_ops())])],
        Some(sm),
    );
    let envs = task_envelopes(&t);
    let kinds: Vec<&str> = envs
        .iter()
        .map(|e| match &e.update {
            Some(AgentUpdate::Ui { .. }) => "ui",
            Some(AgentUpdate::Status { .. }) => "status",
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(kinds, ["ui", "ui", "status"]);
    assert_eq!(snapshot(&t).unwrap().envelopes.len(), 3);
}

#[test]
fn a_part_that_fails_the_envelope_check_is_refused_and_never_passed_on() {
    let big = json!([{"version": "1.0", "updateDataModel": {
        "surfaceId": "s", "value": "x".repeat(orch_core::MAX_OPERATIONS_BYTES)}}]);
    let cases: Vec<(Part, &str)> = vec![
        (ui_part(json!({"version": "1.0"})), "not an array"),
        (ui_part(json!([])), "no A2UI messages"),
        (
            ui_part(json!([{"createSurface": {"surfaceId": "s"}}])),
            "no version",
        ),
        (
            ui_part(json!([{"version": "v0.9.1", "createSurface": {"surfaceId": "s"}}])),
            "unsupported version",
        ),
        (
            ui_part(json!([{"version": "0.9", "createSurface": {"surfaceId": "s"}}])),
            "unsupported version",
        ),
        (
            ui_part(json!([{"version": "1.0", "explode": {"surfaceId": "s"}}])),
            "unsupported operation",
        ),
        (ui_part(big), "more than the limit"),
        (
            {
                let mut p = Part::text("[]");
                p.metadata = Some(HashMap::from([(
                    "mimeType".to_owned(),
                    json!("application/a2ui+json"),
                )]));
                p
            },
            "must be a data part",
        ),
    ];
    for (part, why) in cases {
        let a = art("a-bad", Some("form"), vec![part]);
        let envs = ok(StreamMapper::default().map(artifact_update(a, None, Some(true))));
        assert_eq!(envs.len(), 1, "{why}: {envs:?}");
        let Some(AgentUpdate::UiRejected { reason }) = &envs[0].update else {
            panic!("{why}: {envs:?}");
        };
        assert!(reason.contains(why), "{why}: {reason}");
    }
}

#[test]
fn a_refusal_in_one_part_does_not_stop_the_next() {
    let mut m = msg("m-mix", Role::Agent, "two parts");
    m.task_id = Some(T.into());
    m.parts.push(ui_part(json!("bad")));
    m.parts.push(ui_part(surface_ops()));
    let envs = ok(StreamMapper::default().map(StreamResponse::Message(m)));
    assert_eq!(envs.len(), 3);
    assert!(matches!(
        envs[1].update,
        Some(AgentUpdate::UiRejected { .. })
    ));
    assert!(matches!(envs[2].update, Some(AgentUpdate::Ui { .. })));
}

#[test]
fn the_media_type_is_recognised_in_both_spellings_and_only_that() {
    // A2A 1.0 `mediaType`, with a parameter and other case.
    let by_media_type =
        Part::data(surface_ops()).with_media_type("Application/A2UI+JSON; charset=utf-8");
    assert!(claims_a2ui(&by_media_type));
    assert!(claims_a2ui(&ui_part(surface_ops())));
    // Another JSON data part is an ordinary artifact, exactly as before.
    let other = Part::data(json!({"ok": true})).with_media_type("application/json");
    assert!(!claims_a2ui(&other));
    let mut wrong = Part::data(surface_ops());
    wrong.metadata = Some(HashMap::from([(
        "mimeType".to_owned(),
        json!("text/plain"),
    )]));
    assert!(!claims_a2ui(&wrong));
    let a = art("a-json", Some("data"), vec![other]);
    let envs = ok(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    assert!(matches!(envs[0].update, Some(AgentUpdate::Artifact { .. })));
    assert_eq!(envs.len(), 1);
    // A surface in a data part of another type is not relayed as UI.
    let a = art("a-x", None, vec![wrong]);
    let envs = ok(StreamMapper::default().map(artifact_update(a, None, Some(true))));
    assert!(matches!(envs[0].update, Some(AgentUpdate::Artifact { .. })));
}

fn approval_message(id: &str, asks: Vec<Value>) -> Message {
    let mut parts = vec![Part::text("Write notes.md?")];
    parts.extend(
        asks.into_iter()
            .map(|ask| Part::data(ask).with_media_type(orch_core::TOOL_APPROVAL_MEDIA_TYPE)),
    );
    let mut message = Message::new(Role::Agent, parts);
    message.message_id = id.into();
    message
}

fn an_ask() -> Value {
    json!({"callId": "call-1", "tool": "write_file", "question": "Write notes.md?",
        "arguments": {"path": "notes.md", "lines": 3.0}, "argumentsCut": false})
}

fn approvals_in(envs: &[AgentEnvelope]) -> Vec<(usize, &IdemKey, &orch_core::ToolApprovalAsked)> {
    envs.iter()
        .enumerate()
        .filter_map(|(at, e)| match &e.update {
            Some(AgentUpdate::ToolApprovalAsked(asked)) => Some((at, &e.key, asked)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_held_call_on_the_status_of_an_input_required_task_comes_before_the_status() {
    let message = approval_message("m-a1", vec![an_ask()]);
    let envs =
        ok(StreamMapper::default().map(status_update(TaskState::InputRequired, Some(message))));
    let found = approvals_in(&envs);
    let [(at, key, asked)] = found.as_slice() else {
        panic!("not one ask: {envs:?}");
    };
    // the call names it, not the message: a re-read of the task under another id is the same ask
    assert_eq!(**key, IdemKey::Task(format!("a2a:{T}:approval:call-1")));
    assert_eq!(asked.tool, "write_file");
    assert_eq!(
        asked.arguments.clone().map(Value::Object),
        Some(json!({"path": "notes.md", "lines": 3}))
    );
    let status = envs
        .iter()
        .position(|e| {
            matches!(&e.update, Some(AgentUpdate::Status { detail, .. })
                if detail.as_deref() == Some("Write notes.md?"))
        })
        .expect("the status, with the words an old client shows");
    assert!(*at < status);
}

#[test]
fn a_held_call_is_read_only_whole_alone_and_from_the_pause() {
    let refused = |state, asks| {
        let message = approval_message("m-a2", asks);
        let envs = ok(StreamMapper::default().map(status_update(state, Some(message))));
        assert!(approvals_in(&envs).is_empty(), "{envs:?}");
    };
    // a bound broken, a member missing
    let mut long = an_ask();
    long["callId"] = json!("c".repeat(129));
    refused(TaskState::InputRequired, vec![long]);
    refused(TaskState::InputRequired, vec![json!({"callId": "call-1"})]);
    // two asks: which one the words are about is unknown
    let mut other = an_ask();
    other["callId"] = json!("call-2");
    refused(TaskState::InputRequired, vec![an_ask(), other]);
    // not a pause
    refused(TaskState::Working, vec![an_ask()]);
    refused(TaskState::Completed, vec![an_ask()]);
}
