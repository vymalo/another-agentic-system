use super::*;

// ---- a run a safety check stopped (adam's `adam.stop` on the status message) ----

fn stopped(state: TaskState, stop: Value) -> Vec<AgentEnvelope> {
    let mut m = msg("m-stop", Role::Agent, "cpu_guard");
    m.metadata = Some(HashMap::from([("adam.stop".to_owned(), stop)]));
    StreamMapper::default()
        .map(status_update(state, Some(m)))
        .into_iter()
        .map(Result::unwrap)
        .collect()
}

fn stops(out: &[AgentEnvelope]) -> usize {
    out.iter()
        .filter(|e| matches!(e.update, Some(AgentUpdate::SafetyStopped { .. })))
        .count()
}

#[test]
fn a_cancelled_task_that_names_its_safety_check_says_so_before_its_end() {
    let out = stopped(TaskState::Canceled, json!("cpu_guard"));
    assert_eq!(out.len(), 2, "{out:?}");
    assert_eq!(
        out[0].update,
        Some(AgentUpdate::SafetyStopped {
            check: orch_core::SafetyCheck::CpuGuard
        })
    );
    assert_eq!(out[0].task_state, None, "the stop itself ends nothing");
    // once for the task: a replay and a poll have the same key
    assert_eq!(
        out[0].key,
        IdemKey::Task("a2a:task-1:safety-stop:cpu_guard".into())
    );
    assert!(matches!(
        out[1].update,
        Some(AgentUpdate::Status {
            state: AgentTaskState::Canceled,
            ..
        })
    ));
}

#[test]
fn an_unknown_word_or_another_state_is_no_safety_stop() {
    for word in [json!("something_else"), json!(true), json!(""), json!(null)] {
        let out = stopped(TaskState::Canceled, word.clone());
        assert_eq!(stops(&out), 0, "{word}");
        assert_eq!(out.len(), 1, "the end is still the end: {word}");
    }
    for state in [TaskState::Working, TaskState::Completed, TaskState::Failed] {
        assert_eq!(stops(&stopped(state, json!("cpu_guard"))), 0);
    }
}
