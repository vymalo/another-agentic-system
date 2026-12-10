use super::*;

// ---- child-sessions/v1 (ADR 0072)

fn sessions_metadata(entry: Value) -> Metadata {
    Some(HashMap::from([(
        orch_core::CHILD_SESSIONS_EXTENSION.to_owned(),
        entry,
    )]))
}

fn parent_listing() -> Value {
    json!({"sessions": [{
        "session": "s1", "contextId": "k1", "agent": "planner", "description": "Plan it",
        "keepOpen": true, "state": "idle",
        "round": {"number": 1, "taskId": "r1", "state": "TASK_STATE_COMPLETED"}
    }]})
}

fn news_of(env: &AgentEnvelope) -> &orch_core::SessionNews {
    match &env.update {
        Some(AgentUpdate::ChildSessions(news)) => news,
        other => panic!("not sessions news: {other:?}"),
    }
}

#[test]
fn a_task_frame_that_lists_sessions_says_them_before_its_status() {
    let mut parent = task(TaskState::Working, vec![], None);
    parent.metadata = sessions_metadata(parent_listing());
    let out: Vec<_> = StreamMapper::default()
        .map(StreamResponse::Task(parent))
        .into_iter()
        .map(Result::unwrap)
        .collect();
    assert_eq!(out.len(), 2, "{out:?}");
    let orch_core::SessionNews::Listed(listed) = news_of(&out[0]) else {
        panic!("{:?}", out[0])
    };
    assert_eq!(listed[0].session, "s1");
    assert_eq!(
        listed[0].round.as_ref().unwrap().state,
        Some(AgentTaskState::Completed)
    );
    assert!(matches!(out[0].key, IdemKey::Turn(ref k) if k.starts_with("task-1:sessions:")));
    assert_eq!(out[0].task_state, None);
    assert!(matches!(out[1].update, Some(AgentUpdate::Status { .. })));
    // the same listing is the same key, a changed one is not
    let mut again = task(TaskState::Working, vec![], None);
    again.metadata = sessions_metadata(parent_listing());
    let key_again = snapshot(&again).unwrap().envelopes[0].key.clone();
    assert_eq!(key_again, out[0].key);
    let mut changed = parent_listing();
    changed["sessions"][0]["state"] = json!("closed");
    again.metadata = sessions_metadata(changed);
    assert_ne!(snapshot(&again).unwrap().envelopes[0].key, out[0].key);
}

#[test]
fn an_event_on_a_status_update_is_the_news_and_nothing_else_when_it_has_no_message() {
    let event = json!({"event": "opened", "session": "s1", "contextId": "k1", "agent": "planner",
        "description": "d", "keepOpen": false, "by": "agent",
        "round": {"number": 1, "taskId": "r1", "state": "TASK_STATE_WORKING"}});
    let update = StreamResponse::StatusUpdate(TaskStatusUpdateEvent {
        task_id: T.into(),
        context_id: C.into(),
        status: status(TaskState::Working, None),
        metadata: sessions_metadata(event.clone()),
    });
    let env = only(StreamMapper::default().map(update));
    let orch_core::SessionNews::Event(kind, report) = news_of(&env) else {
        panic!("{env:?}")
    };
    assert_eq!(*kind, orch_core::SessionEvent::Opened);
    assert_eq!(report.state, orch_core::SessionState::Working);
    // an event is keyed by what it says, apart from the listings' counted keys
    assert!(
        matches!(&env.key, IdemKey::Turn(k) if k.starts_with("task-1:sessions-event:")),
        "{:?}",
        env.key
    );
    // with a message the status is still said, after the news
    let update = StreamResponse::StatusUpdate(TaskStatusUpdateEvent {
        task_id: T.into(),
        context_id: C.into(),
        status: status(TaskState::Working, Some(msg("m1", Role::Agent, "starting"))),
        metadata: sessions_metadata(event),
    });
    let out = StreamMapper::default().map(update);
    assert_eq!(out.len(), 2, "{out:?}");
    assert!(matches!(
        out[0].as_ref().unwrap().update,
        Some(AgentUpdate::ChildSessions(_))
    ));
}

#[test]
fn a_round_snapshot_says_its_session_first_with_the_tasks_own_state() {
    let mut round = task(
        TaskState::Completed,
        vec![art("a1", Some("result"), vec![Part::text("x")])],
        None,
    );
    round.id = "r1".into();
    round.context_id = "k1".into();
    round.metadata = sessions_metadata(json!({
        "session": "s1", "parentContextId": "c0", "agent": "planner", "description": "d",
        "keepOpen": true, "round": 1, "by": "agent", "state": "idle", "closing": false
    }));
    let snap = snapshot(&round).unwrap();
    let first = &snap.envelopes[0];
    let orch_core::SessionNews::OfRound(report) = news_of(first) else {
        panic!("{first:?}")
    };
    assert_eq!(report.context_id, "k1");
    let r = report.round.as_ref().unwrap();
    assert_eq!(
        (r.number, r.task_id.as_deref(), r.state),
        (1, Some("r1"), Some(AgentTaskState::Completed))
    );
    assert!(snap.envelopes.len() > 1);
    // the stream says it the same way: first on the Task frame
    let out = StreamMapper::default().map(StreamResponse::Task(round));
    assert_eq!(out[0].as_ref().unwrap().key, first.key);
    // the object on the update that ends the round is read with that update's state
    let ending = StreamResponse::StatusUpdate(TaskStatusUpdateEvent {
        task_id: "r1".into(),
        context_id: "k1".into(),
        status: status(TaskState::Failed, None),
        metadata: sessions_metadata(json!({
            "session": "s1", "parentContextId": "c0", "agent": "planner", "keepOpen": false,
            "round": 1, "state": "closed", "closing": true
        })),
    });
    let out = StreamMapper::default().map(ending);
    let orch_core::SessionNews::OfRound(report) = news_of(out[0].as_ref().unwrap()) else {
        panic!("{out:?}")
    };
    assert_eq!(
        report.round.as_ref().unwrap().state,
        Some(AgentTaskState::Failed)
    );
    assert_eq!(report.state, orch_core::SessionState::Closed);
}

#[test]
fn a_malformed_entry_is_rejected_without_a_value_and_the_status_still_follows() {
    let mut parent = task(TaskState::Working, vec![], None);
    parent.metadata = sessions_metadata(json!({"sessions": [{"session": "", "contextId": "k"}]}));
    let out: Vec<_> = StreamMapper::default()
        .map(StreamResponse::Task(parent.clone()))
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let Some(AgentUpdate::ChildSessionsRejected(why)) = &out[0].update else {
        panic!("{out:?}")
    };
    assert!(!why.is_empty());
    assert_eq!(out[0].key, IdemKey::Turn("task-1:sessions-rejected".into()));
    assert!(matches!(out[1].update, Some(AgentUpdate::Status { .. })));
    let polled = snapshot(&parent).unwrap();
    assert_eq!(polled.envelopes[0].key, out[0].key);
    // not an object at all
    parent.metadata = sessions_metadata(json!("sessions"));
    assert!(matches!(
        snapshot(&parent).unwrap().envelopes[0].update,
        Some(AgentUpdate::ChildSessionsRejected(_))
    ));
}

#[test]
fn a_task_that_says_nothing_of_sessions_maps_as_it_always_did() {
    let polled = snapshot(&task(TaskState::Working, vec![], None)).unwrap();
    assert!(polled.envelopes.iter().all(|e| !matches!(
        e.update,
        Some(AgentUpdate::ChildSessions(_) | AgentUpdate::ChildSessionsRejected(_))
    )));
    let mut other = task(TaskState::Working, vec![], None);
    other.metadata = sessions_metadata(json!({"unknown": true}));
    assert_eq!(
        snapshot(&other).unwrap().envelopes.len(),
        polled.envelopes.len()
    );
}

#[test]
fn sessions_news_reads_a_task_and_a_status_that_ends_the_turn_asks_for_the_read() {
    let mut parent = task(TaskState::Completed, vec![], None);
    parent.metadata = sessions_metadata(parent_listing());
    let env = sessions_news(&parent).unwrap();
    assert!(matches!(
        news_of(&env),
        orch_core::SessionNews::Listed(l) if l.len() == 1
    ));
    assert_eq!(
        sessions_news(&task(TaskState::Completed, vec![], None)),
        None
    );
    assert_eq!(
        wants_task_read(&status_update(TaskState::Completed, None)),
        Some(T)
    );
    assert_eq!(
        wants_task_read(&status_update(TaskState::Working, None)),
        None
    );
}

fn listing_in(round_state: &str) -> Value {
    json!({"sessions": [{
        "session": "s1", "contextId": "k1", "agent": "planner", "keepOpen": true,
        "state": "working", "round": {"number": 1, "taskId": "r1", "state": round_state}
    }]})
}

fn frame_listing(entry: Value) -> StreamResponse {
    let mut parent = task(TaskState::Working, vec![], None);
    parent.metadata = sessions_metadata(entry);
    StreamResponse::Task(parent)
}

fn news_keys(out: Vec<Result<AgentEnvelope, AgentError>>) -> Vec<IdemKey> {
    out.into_iter()
        .map(Result::unwrap)
        .filter(|e| matches!(e.update, Some(AgentUpdate::ChildSessions(_))))
        .map(|e| e.key)
        .collect()
}

#[test]
fn a_listing_that_returns_to_an_earlier_state_is_not_taken_for_the_one_before() {
    let mut mapper = StreamMapper::default();
    let first = news_keys(mapper.map(frame_listing(listing_in("TASK_STATE_WORKING"))));
    let second = news_keys(mapper.map(frame_listing(listing_in("TASK_STATE_INPUT_REQUIRED"))));
    let third = news_keys(mapper.map(frame_listing(listing_in("TASK_STATE_WORKING"))));
    assert_eq!((first.len(), second.len(), third.len()), (1, 1, 1));
    assert_ne!(
        first, third,
        "the same payload again, after another one, is news"
    );
    assert_ne!(first, second);
    assert_ne!(second, third);
    // a repeat of what was just said is not
    let again = news_keys(mapper.map(frame_listing(listing_in("TASK_STATE_WORKING"))));
    assert!(again.is_empty(), "{again:?}");
    // a snapshot, which has no history, says it under the key a stream's first says it
    let mut parent = task(TaskState::Working, vec![], None);
    parent.metadata = sessions_metadata(listing_in("TASK_STATE_WORKING"));
    assert_eq!(snapshot(&parent).unwrap().envelopes[0].key, first[0]);
}

#[test]
fn what_a_read_of_the_task_says_goes_through_the_same_count_and_a_forced_repeat_is_kept() {
    let mut mapper = StreamMapper::default();
    let mut parent = task(TaskState::Working, vec![], None);
    parent.metadata = sessions_metadata(listing_in("TASK_STATE_WORKING"));
    let read = sessions_news(&parent).unwrap();
    let first = mapper
        .sessions_read(read.clone(), false)
        .expect("the first is news");
    assert_eq!(
        mapper.sessions_read(read.clone(), false),
        None,
        "a repeat is skipped"
    );
    let forced = mapper
        .sessions_read(read.clone(), true)
        .expect("a forced read stays");
    assert_eq!(
        forced.key, first.key,
        "and collapses with the one it repeats"
    );
    let mut input = task(TaskState::Working, vec![], None);
    input.metadata = sessions_metadata(listing_in("TASK_STATE_INPUT_REQUIRED"));
    let changed = mapper
        .sessions_read(sessions_news(&input).unwrap(), false)
        .expect("a change is news");
    assert_ne!(changed.key, first.key);
    // a read that is not about sessions passes as it is
    let other = StreamMapper::default()
        .map(status_update(TaskState::Working, None))
        .remove(0)
        .unwrap();
    assert_eq!(
        StreamMapper::default().sessions_read(other.clone(), false),
        Some(other)
    );
}

#[test]
fn a_stream_that_has_carried_an_event_says_so() {
    let mut mapper = StreamMapper::default();
    assert!(!mapper.has_session_events());
    mapper.map(frame_listing(listing_in("TASK_STATE_WORKING")));
    assert!(!mapper.has_session_events(), "a listing is not an event");
    let event = json!({"event": "opened", "session": "s1", "contextId": "k1", "agent": "planner",
        "keepOpen": true, "round": {"number": 1}});
    mapper.map(StreamResponse::StatusUpdate(TaskStatusUpdateEvent {
        task_id: T.into(),
        context_id: C.into(),
        status: status(TaskState::Working, None),
        metadata: sessions_metadata(event),
    }));
    assert!(mapper.has_session_events());
}
