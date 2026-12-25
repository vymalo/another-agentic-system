//! What a limit does to a run that is accepted (`docs/api/limits.md`): a run deferred to the turn of its window
//! (`onExceed: pause`) and a run stopped mid-run at a safe point. The core decides from what the application read;
//! it never reads a clock or a store.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::*;

fn message(text: &str) -> Input {
    Input::UserMessage {
        parts: Vec::new(),
        edge: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        user: UserId::new("me@example.com"),
        text: text.into(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
    }
}

fn turn() -> Timestamp {
    "2027-01-01T00:00:00Z".parse().unwrap()
}

fn deferral() -> Deferral {
    Deferral {
        until: turn(),
        code: "over_limit".into(),
        limit: "tokens_per_month".into(),
        in_use: 150,
        max: 100,
    }
}

fn cap() -> TokenCap {
    TokenCap {
        max: 100,
        code: "over_limit".into(),
    }
}

fn with(terms: RunTerms, input: Input) -> Input {
    Input::WithTerms {
        terms,
        input: Box::new(input),
    }
}

fn limited(cmds: &[Command]) -> Vec<RunLimitedData> {
    cmds.iter()
        .filter_map(|c| match c {
            Command::Append(d) => match &d.body {
                EventBody::RunLimited(data) => Some(data.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn delegates(cmds: &[Command]) -> usize {
    cmds.iter()
        .filter(|c| matches!(c, Command::Delegate { .. }))
        .count()
}

#[test]
fn a_message_with_no_terms_is_decided_as_it_always_was() {
    for state in [
        ThreadState::Done,
        ThreadState::Cancelled,
        ThreadState::Blocked,
    ] {
        let plain = transition(&Snapshot::new(state), &message("hi")).unwrap();
        let wrapped = transition(
            &Snapshot::new(state),
            &with(RunTerms::default(), message("hi")),
        )
        .unwrap();
        assert_eq!(plain, wrapped, "{state:?}");
        assert_eq!(wrapped.0.job.deferred_until, None);
    }
}

#[test]
fn a_deferred_message_is_logged_delegated_and_held_until_the_window_turns() {
    for state in [
        ThreadState::Done,
        ThreadState::Failed,
        ThreadState::Cancelled,
    ] {
        let terms = RunTerms {
            unproven: None,
            sandbox: None,
            defer: Some(deferral()),
            token_cap: Some(cap()),
        };
        let (next, cmds) = transition(&Snapshot::new(state), &with(terms, message("hi"))).unwrap();
        // accepted now: the message is in the log and the thread is queued, not refused
        assert_eq!(next.state, ThreadState::Queued, "{state:?}");
        assert_eq!(delegates(&cmds), 1, "{state:?}");
        // held: the job says when it starts, and the log says why
        assert_eq!(next.job.deferred_until, Some(turn()));
        assert_eq!(next.job.token_cap, Some(cap()));
        let held = limited(&cmds);
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].action, RunLimitAction::Deferred);
        assert_eq!(held[0].limit, "tokens_per_month");
        assert_eq!((held[0].in_use, held[0].max), (150, 100));
        assert_eq!(held[0].until, Some(turn()));
        // the user's message comes first
        let kinds: Vec<_> = cmds
            .iter()
            .filter_map(|c| match c {
                Command::Append(d) => Some(d.body.kind()),
                _ => None,
            })
            .collect();
        let message_at = kinds.iter().position(|k| *k == EventKind::UserMessage);
        let held_at = kinds.iter().position(|k| *k == EventKind::RunLimited);
        assert!(message_at < held_at, "{kinds:?}");
    }
}

#[test]
fn a_first_message_of_a_thread_can_be_deferred() {
    let terms = RunTerms {
        unproven: None,
        sandbox: None,
        defer: Some(deferral()),
        token_cap: None,
    };
    let (snapshot, cmds) =
        start_thread(GatePolicy::default(), &with(terms, message("first"))).unwrap();
    assert_eq!(snapshot.state, ThreadState::Queued);
    assert_eq!(snapshot.job.deferred_until, Some(turn()));
    assert_eq!(delegates(&cmds), 1);
    assert_eq!(limited(&cmds).len(), 1);
}

#[test]
fn a_message_steered_into_a_running_job_has_nothing_to_defer() {
    // the application refuses such a message under `pause`; were one sent, the core holds nothing
    let terms = RunTerms {
        unproven: None,
        sandbox: None,
        defer: Some(deferral()),
        token_cap: None,
    };
    let (next, cmds) = transition(
        &Snapshot::new(ThreadState::Working),
        &with(terms, message("more")),
    )
    .unwrap();
    assert_eq!(next.state, ThreadState::Working);
    assert_eq!(next.job.deferred_until, None);
    assert!(limited(&cmds).is_empty());
}

#[test]
fn the_allowance_is_kept_on_the_job_and_goes_on_to_the_next_one() {
    let terms = RunTerms {
        unproven: None,
        sandbox: None,
        defer: None,
        token_cap: Some(cap()),
    };
    let (next, cmds) = transition(
        &Snapshot::new(ThreadState::Done),
        &with(terms, message("hi")),
    )
    .unwrap();
    assert_eq!(next.job.token_cap, Some(cap()));
    assert_eq!(next.job.deferred_until, None);
    assert!(limited(&cmds).is_empty());
    // a Stop & send starts the next job: it is held to the allowance as well
    assert_eq!(next.job.next().token_cap, Some(cap()));
    // a message that arrives without terms (no `limits` section now) clears nothing by itself: the job keeps
    // what the person's last message said
    assert_eq!(next.job.next().deferred_until, None);
    assert!(!next.job.next().limit_stopped);
}

fn running(job: Job) -> Snapshot {
    Snapshot {
        state: ThreadState::Working,
        job,
    }
}

fn facts() -> StopFacts {
    StopFacts {
        limit: "tokens_per_month".into(),
        in_use: 120,
        max: 100,
        code: "over_limit".into(),
        until: Some(turn()),
    }
}

#[test]
fn a_run_that_crossed_the_allowance_is_stopped_with_the_reason_in_the_log() {
    let job = Job {
        token_cap: Some(cap()),
        ..Job::default()
    };
    let (next, cmds) = transition(&running(job), &Input::LimitStopped(facts())).unwrap();
    // asked to stop as the person's Stop asks: the task is cancelled, then the thread ends `cancelled`
    assert_eq!(next.state, ThreadState::Working);
    assert!(next.job.limit_stopped);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::RequestCancel { job: 1 })),
        "{cmds:?}"
    );
    let held = limited(&cmds);
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].action, RunLimitAction::Stopped);
    assert_eq!(held[0].limit, "tokens_per_month");
    assert_eq!((held[0].in_use, held[0].max), (120, 100));
    assert_eq!(held[0].until, Some(turn()));
}

#[test]
fn the_stop_is_asked_once_however_many_safe_points_follow() {
    let (next, _) = transition(&running(Job::default()), &Input::LimitStopped(facts())).unwrap();
    let (again, cmds) = transition(&next, &Input::LimitStopped(facts())).unwrap();
    assert_eq!(again, next);
    assert!(cmds.is_empty());
}

#[test]
fn a_stop_for_a_job_that_is_not_running_changes_nothing() {
    for state in [
        ThreadState::Blocked,
        ThreadState::Verifying,
        ThreadState::Done,
        ThreadState::Failed,
        ThreadState::Cancelled,
    ] {
        let (next, cmds) =
            transition(&Snapshot::new(state), &Input::LimitStopped(facts())).unwrap();
        assert_eq!(next.state, state);
        assert!(cmds.is_empty(), "{state:?}");
        assert!(!next.job.limit_stopped);
    }
}

#[test]
fn a_stopped_thread_is_resumable_as_any_stopped_thread_is() {
    let (stopping, _) =
        transition(&running(Job::default()), &Input::LimitStopped(facts())).unwrap();
    // the agent confirms the cancel (here: it never got the delegation), the thread is `cancelled`
    let (cancelled, _) = transition(&stopping, &Input::CancelledBeforeStart).unwrap();
    assert_eq!(cancelled.state, ThreadState::Cancelled);
    // the next message starts the next job; the stop of the old one is not carried over
    let (resumed, cmds) = transition(&cancelled, &message("go on")).unwrap();
    assert_eq!(resumed.state, ThreadState::Queued);
    assert_eq!(resumed.job.number, 2);
    assert!(!resumed.job.limit_stopped);
    assert_eq!(delegates(&cmds), 1);
}

#[test]
fn the_event_round_trips_and_is_worded_for_the_person() {
    let data = Deferral::event(&deferral());
    let body = EventBody::RunLimited(data.clone());
    assert_eq!(body.kind(), EventKind::RunLimited);
    assert_eq!(EventKind::RunLimited.as_str(), "run_limited");
    let json = body.data_value();
    assert_eq!(json["action"], "deferred");
    assert_eq!(json["inUse"], 150);
    assert_eq!(json["until"], "2027-01-01T00:00:00Z");
    assert_eq!(
        EventBody::from_parts(EventKind::RunLimited, json).unwrap(),
        body
    );
    assert!(run_limit_message(&data).contains("2027-01-01T00:00:00Z"));
    assert!(run_limit_message(&facts().event()).contains("120 of 100"));
}

// ---- a busy model: the run waits in the model's queue (`waiting`) ----

fn busy(secs: Option<u32>) -> Input {
    Input::Agent {
        agent: AgentId::new("coder"),
        revision: None,
        update: AgentUpdate::ModelBusy {
            retry_after_secs: secs,
        },
    }
}

#[test]
fn a_busy_model_is_logged_as_a_wait_and_changes_nothing_else() {
    for state in [ThreadState::Queued, ThreadState::Working] {
        let before = Snapshot {
            state,
            job: Job::default(),
        };
        let (next, cmds) = transition(&before, &busy(Some(30))).unwrap();
        assert_eq!(next, before, "the wait moves neither the state nor the job");
        let held = limited(&cmds);
        assert_eq!(held.len(), 1, "{cmds:?}");
        assert_eq!(held[0].action, RunLimitAction::Waiting);
        assert_eq!(
            (held[0].code.as_str(), held[0].limit.as_str()),
            ("model_busy", "model_busy")
        );
        assert_eq!((held[0].in_use, held[0].max, held[0].until), (0, 0, None));
        assert_eq!(held[0].retry_after_secs, Some(30));
        assert_eq!(cmds.len(), 1, "nothing else is asked: {cmds:?}");
    }
}

#[test]
fn a_safety_stop_is_logged_once_before_the_end_and_worded_without_a_number() {
    let stopped = Input::Agent {
        agent: AgentId::new("coder"),
        revision: None,
        update: AgentUpdate::SafetyStopped {
            check: SafetyCheck::CpuGuard,
        },
    };
    for state in [ThreadState::Queued, ThreadState::Working] {
        let before = Snapshot {
            state,
            job: Job::default(),
        };
        let (next, cmds) = transition(&before, &stopped).unwrap();
        assert_eq!(next, before, "the status that follows ends the run");
        assert_eq!(cmds.len(), 1, "nothing else is asked: {cmds:?}");
        let held = limited(&cmds);
        assert_eq!(held[0], RunLimitedData::safety_stop(SafetyCheck::CpuGuard));
        assert_eq!(held[0].action, RunLimitAction::Stopped);
        assert_eq!(
            (held[0].code.as_str(), held[0].limit.as_str()),
            ("safety_stop", "cpu_guard")
        );
        let words = run_limit_message(&held[0]);
        assert!(
            words.starts_with("A safety check stopped this run."),
            "{words}"
        );
        assert!(
            !words.contains("limit") && !words.contains("cpu") && !words.contains('0'),
            "{words}"
        );
    }
    let blocked = Snapshot::new(ThreadState::Blocked);
    if let Ok((_, cmds)) = transition(&blocked, &stopped) {
        assert!(limited(&cmds).is_empty(), "{cmds:?}");
    }
}

#[test]
fn a_busy_model_of_a_job_that_is_not_running_says_nothing() {
    for state in [
        ThreadState::Blocked,
        ThreadState::Verifying,
        ThreadState::Idle,
        ThreadState::Done,
        ThreadState::Failed,
        ThreadState::Cancelled,
    ] {
        // a thread that is over takes no update of an agent (an error), and one that waits for the
        // person takes it and says nothing: either way no wait is logged
        match transition(&Snapshot::new(state), &busy(Some(30))) {
            Ok((next, cmds)) => {
                assert_eq!(next.state, state);
                assert!(limited(&cmds).is_empty(), "{state:?}: {cmds:?}");
            }
            Err(TransitionError::InvalidInState { .. }) => {}
            Err(other) => panic!("{state:?}: {other:?}"),
        }
    }
}

#[test]
fn the_wait_round_trips_and_is_worded_for_the_person() {
    let waiting = |secs| RunLimitedData {
        action: RunLimitAction::Waiting,
        code: "model_busy".into(),
        limit: "model_busy".into(),
        in_use: 0,
        max: 0,
        until: None,
        retry_after_secs: secs,
    };
    let body = EventBody::RunLimited(waiting(Some(30)));
    let json = body.data_value();
    assert_eq!(json["action"], "waiting");
    assert_eq!(json["retryAfterSecs"], 30);
    assert!(json.get("until").is_none());
    assert_eq!(
        EventBody::from_parts(EventKind::RunLimited, json).unwrap(),
        body
    );
    // an event written before the field is read as it was
    let old = serde_json::json!({"action":"deferred","code":"over_limit","limit":"tokens_per_month","inUse":1,"max":2});
    let EventBody::RunLimited(old) = EventBody::from_parts(EventKind::RunLimited, old).unwrap()
    else {
        panic!("not a limit");
    };
    assert_eq!(old.retry_after_secs, None);
    assert_eq!(
        run_limit_message(&waiting(Some(30))),
        "Busy, you're in the queue: the model answers again in about 30 seconds."
    );
    assert_eq!(
        run_limit_message(&waiting(None)),
        "Busy, you're in the queue."
    );
}
