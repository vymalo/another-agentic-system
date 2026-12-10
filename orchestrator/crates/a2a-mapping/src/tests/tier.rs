use super::*;

// ---- access-tier/v1 (ADR 0061): the echo ----

fn echoing(value: Value) -> Metadata {
    Some(HashMap::from([(ACCESS_TIER_EXTENSION.to_owned(), value)]))
}

fn task_echoing(state: TaskState, value: Value) -> Task {
    Task {
        metadata: echoing(value),
        ..task(state, vec![], None)
    }
}

fn update_echoing(state: TaskState, value: Value) -> StreamResponse {
    StreamResponse::StatusUpdate(TaskStatusUpdateEvent {
        task_id: T.into(),
        context_id: C.into(),
        status: status(state, None),
        metadata: echoing(value),
    })
}

fn tier_of_status(env: &AgentEnvelope) -> Option<AccessTier> {
    match &env.update {
        Some(AgentUpdate::Status { tier, .. }) => *tier,
        other => panic!("not a status: {other:?}"),
    }
}

fn rejected(v: &[Result<AgentEnvelope, AgentError>]) -> usize {
    v.iter()
        .filter(|e| {
            matches!(
                e,
                Ok(AgentEnvelope {
                    update: Some(AgentUpdate::TierRejected),
                    ..
                })
            )
        })
        .count()
}

#[test]
fn the_tier_a_working_task_echoes_is_on_its_status_and_has_a_key_of_its_own() {
    let mut mapper = StreamMapper::default();
    let out = mapper.map(StreamResponse::Task(task_echoing(
        TaskState::Working,
        json!({"tier": "plan"}),
    )));
    let env = only(out);
    assert_eq!(tier_of_status(&env), Some(AccessTier::Plan));
    assert_eq!(
        env.key,
        IdemKey::Turn("task-1:status:working:tier:plan".into()),
        "a status that says the tier is not the one before it that did not"
    );
}

#[test]
fn a_tier_is_carried_once_and_again_after_it_changes() {
    let mut mapper = StreamMapper::default();
    let first = only(mapper.map(update_echoing(TaskState::Working, json!({"tier": "edits"}))));
    assert_eq!(tier_of_status(&first), Some(AccessTier::Edits));
    // the same tier says nothing new
    let again = only(mapper.map(update_echoing(TaskState::Working, json!({"tier": "edits"}))));
    assert_eq!(tier_of_status(&again), None);
    assert_eq!(again.key, IdemKey::Turn("task-1:status:working".into()));
    let silent = only(mapper.map(status_update(TaskState::Working, None)));
    assert_eq!(tier_of_status(&silent), None);
    // a change is news
    let changed = only(mapper.map(update_echoing(TaskState::Working, json!({"tier": "auto"}))));
    assert_eq!(tier_of_status(&changed), Some(AccessTier::Auto));
    assert_eq!(
        changed.key,
        IdemKey::Turn("task-1:status:working:tier:auto:2".into())
    );
}

#[test]
fn a_change_back_to_an_earlier_tier_has_a_key_of_its_own() {
    let mut mapper = StreamMapper::default();
    let mut keys = Vec::new();
    for word in ["edits", "auto", "edits", "auto"] {
        let env = only(mapper.map(update_echoing(TaskState::Working, json!({"tier": word}))));
        assert_eq!(tier_of_status(&env), AccessTier::parse(word));
        keys.push(env.key);
    }
    let named: Vec<IdemKey> = [
        "task-1:status:working:tier:edits",
        "task-1:status:working:tier:auto:2",
        "task-1:status:working:tier:edits:3",
        "task-1:status:working:tier:auto:4",
    ]
    .into_iter()
    .map(|key| IdemKey::Turn(key.into()))
    .collect();
    assert_eq!(keys, named, "A, B, A, B is four statuses, never two");
    // a poll says the tier the task has now, with the bare key of the first report
    let polled = task_envelopes(&task_echoing(TaskState::Working, json!({"tier": "edits"})));
    let polled = polled.last().expect("a status");
    assert_eq!(
        polled.key, named[0],
        "a poll and a stream's first report collapse"
    );
}

#[test]
fn an_echo_on_the_first_task_waits_for_the_first_status_that_is_not_submitted() {
    let mut mapper = StreamMapper::default();
    // the first Task of the stream, still `submitted`: there is no status to put it on yet
    let first = mapper.map(StreamResponse::Task(task_echoing(
        TaskState::Submitted,
        json!({"tier": "bypass"}),
    )));
    let first = only(first);
    assert_eq!(first.update, None, "a submitted task has no status update");
    // and the agent's next status, which says nothing of it, carries what it said
    let next = only(mapper.map(status_update(TaskState::Working, None)));
    assert_eq!(tier_of_status(&next), Some(AccessTier::Bypass));
    let after = only(mapper.map(status_update(TaskState::Completed, None)));
    assert_eq!(tier_of_status(&after), None, "once");
}

#[test]
fn an_echo_that_is_not_one_of_the_four_tiers_is_rejected_and_never_a_failure() {
    for bad in [
        json!({"tier": "yolo"}),
        json!({"tier": "Plan"}),
        json!({"tier": 3}),
        json!({"tier": null}),
        json!({"tier": ["plan"]}),
        json!("plan"),
        json!(["plan"]),
        json!(5),
    ] {
        let mut mapper = StreamMapper::default();
        let out = mapper.map(update_echoing(TaskState::Working, bad.clone()));
        assert_eq!(rejected(&out), 1, "{bad}");
        let status = out
            .into_iter()
            .filter_map(Result::ok)
            .find(|e| matches!(e.update, Some(AgentUpdate::Status { .. })))
            .unwrap_or_else(|| panic!("the status goes on: {bad}"));
        assert_eq!(tier_of_status(&status), None, "{bad}");
        assert_eq!(status.key, IdemKey::Turn("task-1:status:working".into()));
        // and a task that says it is as rejected, whatever its state
        let out = StreamMapper::default().map(StreamResponse::Task(task_echoing(
            TaskState::Working,
            bad.clone(),
        )));
        assert_eq!(rejected(&out), 1, "{bad}");
    }
}

#[test]
fn an_entry_that_echoes_no_tier_is_not_an_echo() {
    for entry in [json!({}), json!({"note": "x"})] {
        let mut mapper = StreamMapper::default();
        let out = mapper.map(update_echoing(TaskState::Working, entry));
        assert_eq!(rejected(&out), 0);
        assert_eq!(tier_of_status(&only(out)), None);
    }
}

#[test]
fn a_poll_reads_the_tier_from_the_task_each_time_under_the_same_key_as_the_stream() {
    let task = task_echoing(TaskState::Working, json!({"tier": "plan"}));
    let polled = snapshot(&task).unwrap();
    let status = polled
        .envelopes
        .iter()
        .find(|e| matches!(e.update, Some(AgentUpdate::Status { .. })))
        .unwrap();
    assert_eq!(tier_of_status(status), Some(AccessTier::Plan));
    let streamed = only(
        StreamMapper::default().map(StreamResponse::Task(task_echoing(
            TaskState::Working,
            json!({"tier": "plan"}),
        ))),
    );
    assert_eq!(status.key, streamed.key, "a poll and the stream collapse");
    // a poll with a bad echo says so too
    let bad = snapshot(&task_echoing(TaskState::Working, json!({"tier": "x"}))).unwrap();
    assert!(
        bad.envelopes
            .iter()
            .any(|e| e.update == Some(AgentUpdate::TierRejected))
    );
}

#[test]
fn a_task_that_says_nothing_of_a_tier_maps_as_it_always_did() {
    let polled = snapshot(&task(TaskState::Working, vec![], None)).unwrap();
    assert!(
        polled
            .envelopes
            .iter()
            .all(|e| matches!(e.update, Some(AgentUpdate::Status { tier: None, .. })))
    );
    let env = only(StreamMapper::default().map(status_update(TaskState::Working, None)));
    assert_eq!(env.key, IdemKey::Turn("task-1:status:working".into()));
}
