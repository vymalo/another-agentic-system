//! The answer to a held tool call (`approvals/v1`, ADR 0135), the pure half: the ask opens the
//! job's ledger, the answer closes it once and names who answered, text is refused while a call
//! waits, and every way out of the wait closes the ledger so that no message stays refused.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::*;
use serde_json::json;

fn user() -> UserId {
    UserId::new("me@example.com")
}

fn agent() -> AgentId {
    AgentId::new("coder")
}

fn message(text: &str, id: &str) -> Input {
    Input::UserMessage {
        parts: vec![],
        edge: None,
        user: user(),
        text: text.into(),
        message_id: Some(id.into()),
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
    }
}

fn stop_and_send(text: &str) -> Input {
    Input::StopAndSend {
        user: user(),
        text: text.into(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        edge: None,
    }
}

fn started() -> Snapshot {
    start_thread(GatePolicy::default(), &message("write the notes", "m-1"))
        .unwrap()
        .0
}

fn ask(call: &str) -> Input {
    Input::Agent {
        agent: agent(),
        revision: None,
        update: AgentUpdate::ToolApprovalAsked(
            ToolApprovalAsked::new(
                call,
                "write_file",
                "Write notes.md?",
                json!({"path": "notes.md"}).as_object().cloned(),
                false,
            )
            .unwrap(),
        ),
    }
}

fn status(state: AgentTaskState) -> Input {
    Input::Agent {
        agent: agent(),
        revision: None,
        update: AgentUpdate::Status {
            network_tier: None,
            state,
            detail: Some("Write notes.md?".into()),
            tier: None,
        },
    }
}

fn answer(call: &str, decision: ToolApprovalDecision) -> Input {
    Input::Approval {
        user: user(),
        call_id: call.into(),
        decision,
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
    }
}

/// The thread as the engine's pause leaves it: the ask logged, then `input_required`.
fn blocked_on(call: &str) -> Snapshot {
    let (s, _) = transition(&started(), &status(AgentTaskState::Working)).unwrap();
    let (s, _) = transition(&s, &ask(call)).unwrap();
    let (s, _) = transition(&s, &status(AgentTaskState::InputRequired)).unwrap();
    assert_eq!(s.state, ThreadState::Blocked);
    s
}

fn bodies(cmds: &[Command]) -> Vec<&EventBody> {
    cmds.iter()
        .filter_map(|c| match c {
            Command::Append(EventDraft { body, .. }) => Some(body),
            _ => None,
        })
        .collect()
}

#[test]
fn the_ask_opens_the_ledger_and_the_answer_closes_it_and_delegates_by_id() {
    let s = blocked_on("call-1");
    assert_eq!(s.job.approval.open.as_deref(), Some("call-1"));
    let (after, cmds) = transition(&s, &answer("call-1", ToolApprovalDecision::Allow)).unwrap();
    assert_eq!(after.state, ThreadState::Queued);
    assert_eq!(after.job.approval.open, None);
    assert_eq!(
        after.job.approval.answered,
        Some(AnsweredCall {
            call_id: "call-1".into(),
            by: ToolApprovalBy::Person
        })
    );
    // the log says who, and what: a person's allow
    assert!(matches!(
        bodies(&cmds).as_slice(),
        [EventBody::ToolApprovalAnswered(a)]
            if a.call_id == "call-1"
                && a.decision == ToolApprovalDecision::Allow
                && a.by == ToolApprovalBy::Person
    ));
    // and the agent is sent the decision by the call's id, never words
    assert!(cmds.iter().any(|c| matches!(
        c,
        Command::DelegateApproval { call_id, decision: ToolApprovalDecision::Allow, .. }
            if call_id == "call-1"
    )));
    assert!(
        !cmds.iter().any(|c| matches!(
            c,
            Command::Delegate { .. } | Command::Steer { .. } | Command::DelegateAction { .. }
        )),
        "an answer is no message"
    );
}

/// Guard 2: the answer counts once. The loser of two presses, a retry and the other device are
/// refused with who answered, and nothing is delegated twice.
#[test]
fn a_second_answer_is_refused_naming_who_answered() {
    let s = blocked_on("call-1");
    let (after, _) = transition(&s, &answer("call-1", ToolApprovalDecision::Allow)).unwrap();
    let err = transition(
        &after,
        &answer("call-1", ToolApprovalDecision::Refuse { reason: None }),
    )
    .unwrap_err();
    assert_eq!(
        err,
        TransitionError::ApprovalNotOpen {
            call_id: "call-1".into(),
            answered_by: Some(ToolApprovalBy::Person)
        }
    );
    assert_eq!(err.class(), ErrorClass::Rejected, "a 409");
    // and the refusal is also what a press on a call that never waited gets, with no one named
    let err = transition(&s, &answer("call-9", ToolApprovalDecision::Allow)).unwrap_err();
    assert_eq!(
        err,
        TransitionError::ApprovalNotOpen {
            call_id: "call-9".into(),
            answered_by: None
        }
    );
}

/// Guard 3: text is never read as an approval once the client showed it as one.
#[test]
fn a_message_a_steer_and_a_stop_and_send_are_refused_while_a_call_waits() {
    let s = blocked_on("call-1");
    for input in [message("yes", "m-2"), stop_and_send("yes")] {
        let err = transition(&s, &input).unwrap_err();
        assert_eq!(
            err,
            TransitionError::ApprovalPending {
                call_id: "call-1".into()
            }
        );
        assert_eq!(err.class(), ErrorClass::Rejected, "a 409");
    }
    // the same while the thread still works (the ask is logged before the pause: a steer)
    let (working, _) = transition(&started(), &status(AgentTaskState::Working)).unwrap();
    let (working, _) = transition(&working, &ask("call-1")).unwrap();
    assert_eq!(working.state, ThreadState::Working);
    assert!(matches!(
        transition(&working, &message("yes", "m-2")),
        Err(TransitionError::ApprovalPending { .. })
    ));
}

/// The words stay for an agent that holds no ask in data: nothing opened the ledger.
#[test]
fn without_an_ask_a_message_answers_a_blocked_thread_as_it_always_did() {
    let (s, _) = transition(&started(), &status(AgentTaskState::Working)).unwrap();
    let (s, _) = transition(&s, &status(AgentTaskState::InputRequired)).unwrap();
    assert_eq!(s.state, ThreadState::Blocked);
    let (after, cmds) = transition(&s, &message("yes", "m-2")).unwrap();
    assert_eq!(after.state, ThreadState::Queued);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::Delegate { text, .. } if text == "yes"))
    );
}

/// Guard 4: a refusal with no reason is a whole answer, and the run goes on.
#[test]
fn a_refusal_without_a_reason_is_enough() {
    let s = blocked_on("call-1");
    let (after, cmds) = transition(
        &s,
        &answer("call-1", ToolApprovalDecision::Refuse { reason: None }),
    )
    .unwrap();
    assert_eq!(after.state, ThreadState::Queued, "the job goes on");
    assert!(matches!(
        bodies(&cmds).as_slice(),
        [EventBody::ToolApprovalAnswered(a)]
            if a.decision == ToolApprovalDecision::Refuse { reason: None }
    ));
    assert!(cmds.iter().any(|c| matches!(
        c,
        Command::DelegateApproval {
            decision: ToolApprovalDecision::Refuse { reason: None },
            ..
        }
    )));
}

/// An answer is valid on a thread that waits: before the pause is committed the agent does not wait
/// for it yet.
#[test]
fn an_answer_before_the_pause_is_committed_is_refused_and_leaves_the_call_open() {
    let (working, _) = transition(&started(), &status(AgentTaskState::Working)).unwrap();
    let (working, _) = transition(&working, &ask("call-1")).unwrap();
    let err = transition(&working, &answer("call-1", ToolApprovalDecision::Allow)).unwrap_err();
    assert!(
        matches!(err, TransitionError::InvalidInState { .. }),
        "{err}"
    );
    assert_eq!(working.job.approval.open.as_deref(), Some("call-1"));
}

#[test]
fn an_out_of_bounds_answer_is_refused_and_writes_nothing() {
    let s = blocked_on("call-1");
    let long = ToolApprovalDecision::Refuse {
        reason: Some("x".repeat(501)),
    };
    assert!(matches!(
        transition(&s, &answer("call-1", long)),
        Err(TransitionError::ApprovalInvalid(_))
    ));
}

/// Guard 5 (the core's half): a helper's thread takes no answer from the thread of its parent.
#[test]
fn an_answer_on_a_helper_sessions_thread_is_refused() {
    let mut s = blocked_on("call-1");
    s.job.child = Some(ChildLedger {
        session: "s-1".into(),
        agent: "planner".into(),
        keep_open: true,
        state: SessionState::Idle,
        closing: false,
        followed: 1,
        started: 1,
        refollow: false,
        close_asked: false,
        close_cancel: false,
        track: RoundTrack::default(),
    });
    assert_eq!(
        transition(&s, &answer("call-1", ToolApprovalDecision::Allow)).unwrap_err(),
        TransitionError::ApprovalOfHelper
    );
}

/// Every way out of the wait closes the ledger, or a message would stay refused for good.
#[test]
fn cancel_a_failed_delivery_the_end_of_the_task_and_the_next_job_close_the_ledger() {
    let s = blocked_on("call-1");
    for input in [
        Input::Cancel { user: user() },
        Input::DeliveryFailed {
            reason: "gone".into(),
            retryable: false,
        },
        Input::CancelledBeforeStart,
        status(AgentTaskState::Working),
        status(AgentTaskState::Completed),
        status(AgentTaskState::Failed),
        status(AgentTaskState::Canceled),
    ] {
        let (after, _) = transition(&s, &input).unwrap();
        assert_eq!(after.job.approval.open, None, "{}", input.name());
    }
    // a message after the thread ended starts the next job, which knows nothing of the call
    let (done, _) = transition(&s, &status(AgentTaskState::Completed)).unwrap();
    let (next, _) = transition(&done, &message("again", "m-3")).unwrap();
    assert!(next.job.approval.is_empty());
}

/// A replayed ask of a call that was answered does not reopen it.
#[test]
fn an_ask_replayed_after_its_answer_does_not_reopen_the_call() {
    let s = blocked_on("call-1");
    let (answered, _) = transition(&s, &answer("call-1", ToolApprovalDecision::Allow)).unwrap();
    let (replayed, _) = transition(&answered, &ask("call-1")).unwrap();
    assert_eq!(replayed.job.approval.open, None);
    // another call of the same run opens its own
    let (next, _) = transition(&answered, &ask("call-2")).unwrap();
    assert_eq!(next.job.approval.open.as_deref(), Some("call-2"));
}

/// The ledger is stored with the job: it survives a restart between the ask and the answer.
#[test]
fn the_ledger_round_trips_with_the_job() {
    let s = blocked_on("call-1");
    let json = serde_json::to_value(&s.job).unwrap();
    assert_eq!(json["approval"], json!({"open": "call-1", "asks": 1}));
    let back: Job = serde_json::from_value(json).unwrap();
    assert_eq!(back.approval.open.as_deref(), Some("call-1"));
    // a job stored before the field has none, and says nothing of it
    let none = serde_json::to_value(Job::default()).unwrap();
    assert!(none.get("approval").is_none());
}

fn expiry() -> jiff::Timestamp {
    "2027-01-02T00:00:00Z".parse().unwrap()
}

/// The ask of a call the agent stops waiting for at [`expiry`].
fn ask_until(call: &str) -> Input {
    let Input::Agent {
        agent,
        revision,
        update: AgentUpdate::ToolApprovalAsked(asked),
    } = ask(call)
    else {
        unreachable!()
    };
    Input::Agent {
        agent,
        revision,
        update: AgentUpdate::ToolApprovalAsked(asked.with_expiry(expiry())),
    }
}

fn timers(cmds: &[Command]) -> Vec<(jiff::Timestamp, Timer)> {
    cmds.iter()
        .filter_map(|c| match c {
            Command::ScheduleBefore { at, timer } => Some((*at, *timer)),
            _ => None,
        })
        .collect()
}

/// The thread that waits for `call-1` until [`expiry`], and the timer its ask armed.
fn blocked_until() -> (Snapshot, Timer) {
    let (s, _) = transition(&started(), &status(AgentTaskState::Working)).unwrap();
    let (s, cmds) = transition(&s, &ask_until("call-1")).unwrap();
    let armed = timers(&cmds);
    assert_eq!(armed.len(), 1);
    assert_eq!(armed[0].0, expiry());
    // the same ask again (a replay under another key) arms nothing new
    let (s, again) = transition(&s, &ask_until("call-1")).unwrap();
    assert_eq!(timers(&again), []);
    let (s, _) = transition(&s, &status(AgentTaskState::InputRequired)).unwrap();
    (s, armed[0].1)
}

/// Nobody answered: the timer refuses the call as the system, by id, and says that nobody did.
#[test]
fn the_expiry_refuses_the_call_for_nobody_and_a_later_press_is_told_so() {
    let (s, timer) = blocked_until();
    let (after, cmds) = transition(&s, &Input::TimerFired(timer)).unwrap();
    assert_eq!(after.state, ThreadState::Queued);
    let Command::Append(EventDraft { actor, .. }) = &cmds[0] else {
        panic!("{cmds:?}")
    };
    assert_eq!(actor.r#type, ActorType::System);
    let logged = bodies(&cmds);
    let [EventBody::ToolApprovalAnswered(a)] = logged.as_slice() else {
        panic!("{logged:?}")
    };
    assert_eq!(
        (a.call_id.as_str(), &a.by),
        ("call-1", &ToolApprovalBy::Expiry)
    );
    assert_eq!(serde_json::to_value(&a.by).unwrap(), json!("expiry"));
    assert!(matches!(a.decision, ToolApprovalDecision::Refuse { .. }));
    assert!(cmds.iter().any(|c| matches!(
        c,
        Command::DelegateApproval { call_id, decision: ToolApprovalDecision::Refuse { .. }, .. }
            if call_id == "call-1"
    )));

    let err = transition(&after, &answer("call-1", ToolApprovalDecision::Allow)).unwrap_err();
    assert!(err.to_string().contains("nobody answered in time"), "{err}");
    // and the timer fires once
    let (same, none) = transition(&after, &Input::TimerFired(timer)).unwrap();
    assert_eq!((same.state, none.len()), (ThreadState::Queued, 0));
}

/// The timer is stale once the person answered, and never refuses the job's next call.
#[test]
fn the_expiry_is_stale_after_an_answer_and_for_a_later_call() {
    let (s, timer) = blocked_until();
    let (s, _) = transition(&s, &answer("call-1", ToolApprovalDecision::Allow)).unwrap();
    let (s, _) = transition(&s, &status(AgentTaskState::Working)).unwrap();
    let (s, cmds) = transition(&s, &ask_until("call-2")).unwrap();
    assert_ne!(timers(&cmds)[0].1, timer, "each ask has its own timer");
    let (s, _) = transition(&s, &status(AgentTaskState::InputRequired)).unwrap();
    let (after, cmds) = transition(&s, &Input::TimerFired(timer)).unwrap();
    assert!(cmds.is_empty(), "{cmds:?}");
    assert_eq!(after.job.approval.open.as_deref(), Some("call-2"));
}

/// An agent that says no time waits as long as it takes.
#[test]
fn an_ask_without_an_expiry_arms_no_timer() {
    let (_, cmds) = transition(&started(), &ask("call-1")).unwrap();
    assert_eq!(timers(&cmds), []);
}
