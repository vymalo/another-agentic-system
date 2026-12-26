use super::*;

// ---- a busy model (adam's `adam.wait` on the status message) ----

fn busy_message(wait: Value, secs: Option<Value>) -> Message {
    let mut m = msg("m-busy", Role::Agent, "busy, you're in the queue");
    let mut metadata = HashMap::from([("adam.wait".to_owned(), wait)]);
    if let Some(secs) = secs {
        metadata.insert("adam.retry_after_secs".to_owned(), secs);
    }
    m.metadata = Some(metadata);
    m
}

fn busy_of(out: &[Result<AgentEnvelope, AgentError>]) -> Vec<AgentEnvelope> {
    out.iter()
        .filter_map(|e| e.as_ref().ok())
        .filter(|e| matches!(e.update, Some(AgentUpdate::ModelBusy { .. })))
        .cloned()
        .collect()
}

#[test]
fn a_working_status_that_waits_on_a_busy_model_says_so_before_its_status() {
    let out = StreamMapper::default().map(status_update(
        TaskState::Working,
        Some(busy_message(json!("model_busy"), Some(json!(30)))),
    ));
    assert_eq!(out.len(), 2, "{out:?}");
    let busy = out[0].as_ref().unwrap();
    assert_eq!(
        busy.update,
        Some(AgentUpdate::ModelBusy {
            retry_after_secs: Some(30)
        })
    );
    // one wait for each turn: a replay, a poll and the next attempt of the same wait collapse
    assert_eq!(busy.key, IdemKey::Turn("task-1:model-busy".into()));
    assert_eq!(busy.task_state, None);
    // the status that carries the words is still there, after it
    assert!(matches!(
        out[1].as_ref().unwrap().update,
        Some(AgentUpdate::Status {
            state: AgentTaskState::Working,
            ..
        })
    ));
}

#[test]
fn a_wait_with_no_usable_seconds_is_busy_all_the_same() {
    for secs in [None, Some(json!("soon")), Some(json!(-1)), Some(json!(1.5))] {
        let out = StreamMapper::default().map(status_update(
            TaskState::Working,
            Some(busy_message(json!("model_busy"), secs.clone())),
        ));
        let busy = busy_of(&out);
        assert_eq!(busy.len(), 1, "{secs:?}");
        assert_eq!(
            busy[0].update,
            Some(AgentUpdate::ModelBusy {
                retry_after_secs: None
            }),
            "{secs:?}"
        );
    }
    // a wait past a day is cut to it
    let out = StreamMapper::default().map(status_update(
        TaskState::Working,
        Some(busy_message(json!("model_busy"), Some(json!(10_000_000)))),
    ));
    assert_eq!(
        busy_of(&out)[0].update,
        Some(AgentUpdate::ModelBusy {
            retry_after_secs: Some(86_400)
        })
    );
}

#[test]
fn only_the_busy_word_on_a_working_status_is_a_wait() {
    let busy = |state, wait| {
        busy_of(&StreamMapper::default().map(status_update(
            state,
            Some(busy_message(wait, Some(json!(5)))),
        )))
    };
    assert!(busy(TaskState::Working, json!("something_else")).is_empty());
    assert!(busy(TaskState::Working, json!(true)).is_empty());
    // gone once the model answers, so a status that ends the turn is never one
    assert!(busy(TaskState::Completed, json!("model_busy")).is_empty());
    assert!(busy(TaskState::Failed, json!("model_busy")).is_empty());
    // and a status with no message, or none of the kind, says nothing
    assert!(
        busy_of(&StreamMapper::default().map(status_update(TaskState::Working, None))).is_empty()
    );
    let plain = msg("m", Role::Agent, "reading the code");
    assert!(
        busy_of(&StreamMapper::default().map(status_update(TaskState::Working, Some(plain))))
            .is_empty()
    );
}

// ---- a limit of a shared project (adam's `adam.wait` on the `input-required` status message) ----

#[test]
fn a_run_a_projects_limit_stopped_says_which_each_time_it_stops() {
    use orch_core::ProjectStop;
    for (word, why) in [
        ("project_limit_reached", ProjectStop::Limit),
        ("project_person_limit_reached", ProjectStop::PersonLimit),
        ("project_owner_exhausted", ProjectStop::OwnerSpent),
        ("project_pledge_required", ProjectStop::PledgeMissing),
    ] {
        let out = StreamMapper::default().map(status_update(
            TaskState::InputRequired,
            Some(busy_message(json!(word), None)),
        ));
        assert_eq!(out.len(), 2, "{out:?}");
        let (stop, status) = (out[0].as_ref().unwrap(), out[1].as_ref().unwrap());
        assert_eq!(stop.update, Some(AgentUpdate::ProjectStopped { why }));
        assert_eq!(stop.task_state, None);
        assert_eq!(status.task_state, Some(AgentTaskState::InputRequired));
        // the message has the same id when the run stops again, and that must be heard
        for envelope in [stop, status] {
            assert!(matches!(envelope.key, IdemKey::Turn(_)), "{envelope:?}");
        }
    }
    for (state, word) in [
        (TaskState::InputRequired, json!("model_busy")),
        (TaskState::InputRequired, json!(7)),
        (TaskState::Working, json!("project_limit_reached")),
    ] {
        let out = StreamMapper::default().map(status_update(state, Some(busy_message(word, None))));
        let stops = |e: &Result<AgentEnvelope, AgentError>| {
            matches!(
                e.as_ref().unwrap().update,
                Some(AgentUpdate::ProjectStopped { .. })
            )
        };
        assert!(!out.iter().any(stops), "{out:?}");
        let status = out.last().unwrap().as_ref().unwrap();
        assert!(matches!(status.key, IdemKey::Task(_)), "{status:?}");
    }
}
