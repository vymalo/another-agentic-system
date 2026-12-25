use super::a2ui::{ok, surface_ops, ui_part};
use super::*;

// ---- steps (ADR 0025) ---------------------------------------------------------------

pub(super) fn step_message(id: &str, entry: Value) -> Message {
    let mut m = msg(id, Role::Agent, "npm test");
    m.metadata = Some(HashMap::from([(STEPS_EXTENSION.to_owned(), entry)]));
    m
}

pub(super) fn step_entry() -> Value {
    json!({"id": "acp:call_2:toolu_01", "parentId": "tool:call_2", "kind": "command",
           "label": "npm test", "state": "running", "icon": "execute",
           "detail": "12 passed, 1 failed"})
}

fn step_of_envelope(env: &AgentEnvelope) -> &StepReport {
    let Some(AgentUpdate::Step(step)) = &env.update else {
        panic!("not a step: {env:?}");
    };
    step
}

#[test]
fn a_working_status_with_a_step_is_a_step_with_ids_made_unique_by_the_task() {
    let m = step_message("sm-1", step_entry());
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    assert_eq!(env.task_state, Some(AgentTaskState::Working));
    assert_eq!(
        step_of_envelope(&env),
        &StepReport {
            id: "task-1/acp:call_2:toolu_01".into(),
            parent: Some("task-1/tool:call_2".into()),
            kind: StepKind::Command,
            label: "npm test".into(),
            state: StepState::Running,
            icon: Some("execute".into()),
            detail: Some("12 passed, 1 failed".into()),
            input: None,
            output: None,
        }
    );
    assert_eq!(
        env.key,
        IdemKey::Task("a2a:task-1:step:acp:call_2:toolu_01:sm-1".into()),
        "the key names the agent's id and the status message"
    );
}

#[test]
fn the_opencode_icon_of_a_step_that_hands_work_to_opencode_survives_the_door() {
    // adam-rs names the step that hands work to OpenCode over ACP `opencode` (ADR 0049)
    let mut entry = step_entry();
    entry["icon"] = json!("opencode");
    entry["label"] = json!("OpenCode: add the retry loop");
    let m = step_message("sm-9", entry);
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    let step = step_of_envelope(&env);
    assert_eq!(step.icon.as_deref(), Some("opencode"));
    let kept = step.sanitize(orch_core::StepSource::Agent).unwrap();
    assert_eq!(kept.icon.as_deref(), Some("opencode"));
    // a name that only starts like it is outside the vocabulary
    let mut near = step.clone();
    near.icon = Some("opencode-pro".into());
    assert_eq!(
        near.sanitize(orch_core::StepSource::Agent).unwrap().icon,
        None
    );
}

#[test]
fn a_steps_input_and_output_are_read_and_an_agent_that_sends_none_still_works() {
    // the members of ADR 0030, as an agent sends them
    let mut entry = step_entry();
    entry["input"] = json!({"query": "node 24", "limit": 3});
    entry["output"] =
        json!({"text": "two results", "truncated": true, "bytes": 90_000, "error": true});
    let m = step_message("sm-1", entry);
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    let step = step_of_envelope(&env);
    assert_eq!(
        step.input.as_ref().map(|i| Value::Object(i.clone())),
        Some(json!({"query": "node 24", "limit": 3}))
    );
    assert_eq!(
        step.output,
        Some(StepOutput {
            text: "two results".into(),
            truncated: true,
            bytes: Some(90_000),
            error: true,
        })
    );
    // an agent that sends neither (every agent before ADR 0030)
    let m = step_message("sm-2", step_entry());
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    let step = step_of_envelope(&env);
    assert_eq!((&step.input, &step.output), (&None, &None));
    // an output that only has its text
    let mut entry = step_entry();
    entry["output"] = json!({"text": "ok"});
    let m = step_message("sm-3", entry);
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    assert_eq!(
        step_of_envelope(&env).output,
        Some(StepOutput {
            text: "ok".into(),
            ..StepOutput::default()
        })
    );
}

#[test]
fn a_bad_input_or_output_drops_only_that_member_and_never_the_step() {
    let cases = [
        ("input", json!("npm test")),
        ("input", json!(["npm", "test"])),
        ("input", json!(null)),
        ("input", json!(7)),
        ("output", json!("two results")),
        ("output", json!(["two results"])),
        ("output", json!({"text": 5})),
        ("output", json!({"text": null})),
        ("output", json!({"truncated": true})),
        ("output", json!(null)),
    ];
    for (member, value) in cases {
        let mut entry = step_entry();
        entry[member] = value.clone();
        let m = step_message("sm-1", entry);
        let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
        let step = step_of_envelope(&env);
        assert_eq!(step.label, "npm test", "{member} {value}: the step stays");
        assert_eq!(step.detail.as_deref(), Some("12 passed, 1 failed"));
        assert!(
            step.input.is_none() && step.output.is_none(),
            "{member} {value}: dropped"
        );
    }
    // a bad input does not take a good output with it, and the other way round
    let mut entry = step_entry();
    entry["input"] = json!("npm test");
    entry["output"] = json!({"text": "fine"});
    let env = only(StreamMapper::default().map(status_update(
        TaskState::Working,
        Some(step_message("sm-1", entry)),
    )));
    let step = step_of_envelope(&env);
    assert!(step.input.is_none());
    assert_eq!(step.output.as_ref().map(|o| o.text.as_str()), Some("fine"));
    // an optional member of an output that has the wrong type is read as absent
    let mut entry = step_entry();
    entry["output"] = json!({"text": "fine", "truncated": "yes", "bytes": -1, "error": 1});
    let env = only(StreamMapper::default().map(status_update(
        TaskState::Working,
        Some(step_message("sm-2", entry)),
    )));
    assert_eq!(
        step_of_envelope(&env).output,
        Some(StepOutput {
            text: "fine".into(),
            ..StepOutput::default()
        })
    );
}

#[test]
fn the_status_text_of_a_step_is_not_a_status_of_its_own() {
    let m = step_message("sm-1", step_entry());
    let envs = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    assert_eq!(
        envs.len(),
        1,
        "the label is the step's, not a second `working`"
    );
}

#[test]
fn only_the_required_members_are_required_and_a_kind_that_is_unknown_is_a_tool() {
    let m = step_message(
        "sm-1",
        json!({"id": "a", "label": "x", "state": "waiting", "kind": "robot"}),
    );
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    let step = step_of_envelope(&env);
    assert_eq!(
        (
            step.kind,
            step.state,
            &step.parent,
            &step.icon,
            &step.detail
        ),
        (StepKind::Tool, StepState::Waiting, &None, &None, &None)
    );
    // no kind at all is a tool too
    let m = step_message(
        "sm-2",
        json!({"id": "a", "label": "x", "state": "completed"}),
    );
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    assert_eq!(step_of_envelope(&env).kind, StepKind::Tool);
    // `null` for an optional member is absent
    let m = step_message(
        "sm-3",
        json!({"id": "a", "label": "x", "state": "failed", "parentId": null, "icon": null, "detail": null}),
    );
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    assert_eq!(step_of_envelope(&env).parent, None);
}

#[test]
fn an_entry_that_does_not_validate_is_read_as_a_plain_status() {
    let valid = step_entry();
    let broken = |f: &dyn Fn(&mut serde_json::Map<String, Value>)| {
        let mut entry = valid.as_object().unwrap().clone();
        f(&mut entry);
        Value::Object(entry)
    };
    let cases = [
        broken(&|e| {
            e.remove("id");
        }),
        broken(&|e| {
            e.remove("label");
        }),
        broken(&|e| {
            e.remove("state");
        }),
        broken(&|e| {
            e.insert("id".into(), json!(""));
        }),
        broken(&|e| {
            e.insert("id".into(), json!("x".repeat(129)));
        }),
        broken(&|e| {
            e.insert("id".into(), json!("a\nb"));
        }),
        broken(&|e| {
            e.insert("id".into(), json!(7));
        }),
        broken(&|e| {
            e.insert("label".into(), json!("   "));
        }),
        broken(&|e| {
            e.insert("label".into(), json!(["npm", "test"]));
        }),
        broken(&|e| {
            e.insert("state".into(), json!("paused"));
        }),
        broken(&|e| {
            e.insert("state".into(), json!("Running"));
        }),
        broken(&|e| {
            e.insert("kind".into(), json!(3));
        }),
        broken(&|e| {
            e.insert("parentId".into(), json!({"id": "x"}));
        }),
        broken(&|e| {
            e.insert("icon".into(), json!(true));
        }),
        broken(&|e| {
            e.insert("detail".into(), json!(1.5));
        }),
        json!("a string, not an entry"),
        json!(["id"]),
    ];
    for entry in cases {
        let m = step_message("sm-1", entry.clone());
        let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
        assert_eq!(
            env.update,
            Some(AgentUpdate::Status {
                network_tier: None,
                state: AgentTaskState::Working,
                detail: Some("npm test".into()),
                tier: None,
            }),
            "{entry}"
        );
        assert_eq!(env.key, IdemKey::Task("a2a:task-1:status-msg:sm-1".into()));
    }
}

#[test]
fn a_step_on_a_status_that_is_not_working_is_ignored() {
    for state in [
        TaskState::InputRequired,
        TaskState::AuthRequired,
        TaskState::Completed,
        TaskState::Failed,
        TaskState::Canceled,
        TaskState::Rejected,
        TaskState::Submitted,
    ] {
        let m = step_message("sm-1", step_entry());
        let env = only(StreamMapper::default().map(status_update(state.clone(), Some(m))));
        assert!(
            !matches!(env.update, Some(AgentUpdate::Step(_))),
            "{state:?}: the state ends or pauses the turn, a step cannot say that"
        );
    }
}

#[test]
fn only_the_exact_uri_counts() {
    for near in [
        "https://agents.vymalo.com/a2a/extensions/steps/v2",
        "https://agents.vymalo.com/a2a/extensions/steps/v1/",
        "http://agents.vymalo.com/a2a/extensions/steps/v1",
        "https://agents.vymalo.com/a2a/extensions/Steps/v1",
    ] {
        let mut m = msg("sm-1", Role::Agent, "npm test");
        m.metadata = Some(HashMap::from([(near.to_owned(), step_entry())]));
        let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
        assert!(
            matches!(env.update, Some(AgentUpdate::Status { .. })),
            "{near}"
        );
    }
}

#[test]
fn a_status_message_without_an_id_uses_a_turn_key_that_names_the_step_and_its_state() {
    let mut m = step_message("", step_entry());
    m.message_id.clear();
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    assert_eq!(
        env.key,
        IdemKey::Turn("task-1:step:acp:call_2:toolu_01:running".into())
    );
}

#[test]
fn a_surface_in_the_message_of_a_step_comes_first_and_the_step_after() {
    let mut m = step_message("sm-1", step_entry());
    m.parts.push(ui_part(surface_ops()));
    let envs = ok(StreamMapper::default().map(status_update(TaskState::Working, Some(m))));
    assert_eq!(envs.len(), 2);
    assert!(matches!(envs[0].update, Some(AgentUpdate::Ui { .. })));
    assert!(matches!(envs[1].update, Some(AgentUpdate::Step(_))));
}

#[test]
fn a_poll_maps_a_step_to_the_keys_of_the_stream() {
    let m = step_message("sm-1", step_entry());
    let live =
        only(StreamMapper::default().map(status_update(TaskState::Working, Some(m.clone()))));
    let snap = snapshot(&task(TaskState::Working, vec![], Some(m))).unwrap();
    let last = snap.envelopes.last().unwrap();
    assert_eq!(last.key, live.key);
    assert_eq!(last.update, live.update);
    assert_eq!(snap.state, AgentTaskState::Working);
}

#[test]
fn the_revision_of_the_event_goes_with_the_step() {
    let m = step_message("sm-1", step_entry());
    let mut event = status_update(TaskState::Working, Some(m));
    if let StreamResponse::StatusUpdate(u) = &mut event {
        u.metadata = Some(HashMap::from([(
            RELEASE_CHANNELS_URI.to_owned(),
            json!({"requested": "stable", "revision": "rev-9"}),
        )]));
    }
    let env = only(StreamMapper::default().map(event));
    assert_eq!(env.revision.as_deref(), Some("rev-9"));
    assert!(matches!(env.update, Some(AgentUpdate::Step(_))));
}
