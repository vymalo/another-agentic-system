//! The answer to a held tool call (`approvals/v1`, ADR 0135) through the application: who may give
//! it, that it counts once, that text is refused while a call waits, and that the decision reaches
//! the agent by the call's id and runs it at most once. The agent is the scripted one: its `approve`
//! script holds `call-1` as data and pauses, and `approval <call> <decision>` finishes the task.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::{
    AppConfig, AppError, ApplyOutcome, InboxConfig, InboxWorker, PublicView, ShareKeys,
    SharingMode, SharingSettings,
};
use orch_core::{
    AgentId, AgentTaskState, AgentUpdate, Classify as _, ErrorClass, EventBody, EventKind, Input,
    ShareLevel, ThreadId, ThreadState, ToolApprovalBy, ToolApprovalDecision,
};
use orch_ports::memory::Call;
use orch_ports::{OutboxPayload, ThreadStore as _};
use orch_ports::{Principal, Role};
use secrecy::SecretString;
use support::*;

fn press(who: &orch_core::UserId, call: &str, decision: ToolApprovalDecision) -> Input {
    Input::Approval {
        user: who.clone(),
        call_id: call.to_owned(),
        decision,
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
    }
}

fn allow() -> ToolApprovalDecision {
    ToolApprovalDecision::Allow
}

fn refuse() -> ToolApprovalDecision {
    ToolApprovalDecision::Refuse { reason: None }
}

/// A thread whose agent held `call-1` and paused, as the dispatcher records it, with the
/// dispatcher stopped so that what the commit wrote can be read.
async fn waiting(w: &World, app: &std::sync::Arc<TestApp>) -> ThreadId {
    let run = spawn_dispatcher(app, fast(), "d1");
    let t = create(app, &alice(), "plain", "approve the write").await;
    wait_state(app, &alice(), t.id, ThreadState::Blocked).await;
    run.shutdown().await;
    let log = events(app, &alice(), t.id).await;
    assert!(
        log.iter()
            .any(|e| matches!(&e.body, EventBody::ToolApprovalAsked(a) if a.call_id == "call-1")),
        "the ask is in the log: {:?}",
        kinds(&log)
    );
    assert_eq!(
        w.store
            .get_thread(None, t.id)
            .await
            .unwrap()
            .unwrap()
            .job
            .approval
            .open
            .as_deref(),
        Some("call-1"),
        "the job holds the call"
    );
    t.id
}

fn answers_of(events: &[orch_core::Event]) -> Vec<&orch_core::ToolApprovalAnswered> {
    events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::ToolApprovalAnswered(a) => Some(a),
            _ => None,
        })
        .collect()
}

fn blocked_code(err: &AppError) -> &'static str {
    match err {
        AppError::Blocked { code, .. } => code,
        other => panic!("not a 409 with a code: {other:?}"),
    }
}

#[tokio::test]
async fn the_answer_is_logged_by_the_person_before_it_returns_and_reaches_the_agent_by_id() {
    let w = World::new();
    let app = w.app();
    let id = waiting(&w, &app).await;

    let out = app
        .submit(&alice(), id, press(&alice(), "call-1", allow()), None)
        .await
        .unwrap();
    // the answer's event is in the log when the call returns, and says a person gave it
    let ApplyOutcome::Applied {
        events: written, ..
    } = out
    else {
        panic!("{out:?}")
    };
    let seq = written
        .iter()
        .find(|e| e.kind() == EventKind::ToolApprovalAnswered)
        .expect("the answer's event is in the commit")
        .seq;
    let log = events(&app, &alice(), id).await;
    let logged = log.iter().find(|e| e.seq == seq).expect("it is in the log");
    let EventBody::ToolApprovalAnswered(a) = &logged.body else {
        panic!("{logged:?}")
    };
    assert_eq!((a.call_id.as_str(), &a.decision), ("call-1", &allow()));
    assert_eq!(a.by, ToolApprovalBy::Person);

    // the row is a typed delegation, never words
    let open = w.store.list_open_outbox(id).await.unwrap();
    let rows: Vec<_> = open
        .iter()
        .filter_map(|r| match &r.payload {
            OutboxPayload::Approval {
                call_id, decision, ..
            } => Some((call_id, decision)),
            _ => None,
        })
        .collect();
    assert_eq!(rows, [(&"call-1".to_owned(), &allow())]);
    assert!(
        !open
            .iter()
            .any(|r| matches!(r.payload, OutboxPayload::Delegate { .. }))
    );
    // and it survives the JSON the Postgres store keeps it in
    let json = serde_json::to_value(&open[0].payload).unwrap();
    assert_eq!(
        serde_json::from_value::<OutboxPayload>(json).unwrap(),
        open[0].payload
    );

    // the dispatcher sends it into the waiting task, and the task finishes
    let run = spawn_dispatcher(&app, fast(), "d2");
    wait_state(&app, &alice(), id, ThreadState::Done).await;
    run.shutdown().await;
    let sends = w.agent.sends();
    let Call::Send(last) = sends.last().unwrap() else {
        unreachable!()
    };
    assert_eq!(
        last.text, "approval call-1 allow",
        "the agent was sent the typed decision"
    );
    assert!(last.task_id.is_some(), "into the task that waits");
    assert_eq!(
        sends.len(),
        2,
        "one send for the first message, one for the answer"
    );
}

/// Guard 2: the answer counts once. The second press, and the two devices, are refused with who
/// answered; one row, one event, one send.
#[tokio::test]
async fn a_second_press_is_refused_naming_who_answered_and_the_call_is_sent_once() {
    let w = World::new();
    let app = w.app();
    let id = waiting(&w, &app).await;

    app.submit(&alice(), id, press(&alice(), "call-1", allow()), None)
        .await
        .unwrap();
    let err = app
        .submit(&alice(), id, press(&alice(), "call-1", refuse()), None)
        .await
        .unwrap_err();
    assert_eq!(blocked_code(&err), "approval_answered");
    assert!(err.to_string().contains("answered already"), "{err}");
    assert_eq!(err.class(), ErrorClass::Rejected, "a 409");

    let log = events(&app, &alice(), id).await;
    assert_eq!(answers_of(&log).len(), 1, "one answer in the log");
    assert_eq!(answers_of(&log)[0].decision, allow(), "the first press won");
    let rows = w
        .store
        .list_open_outbox(id)
        .await
        .unwrap()
        .into_iter()
        .filter(|r| matches!(r.payload, OutboxPayload::Approval { .. }))
        .count();
    assert_eq!(rows, 1, "one delegation");

    // a call that never waited gets a refusal with no one named
    let err = app
        .submit(&alice(), id, press(&alice(), "call-9", allow()), None)
        .await
        .unwrap_err();
    assert_eq!(blocked_code(&err), "approval_not_waiting");
}

/// Two devices at once: whatever the interleaving, exactly one commit wins.
#[tokio::test]
async fn two_devices_at_once_decide_the_call_once() {
    let w = World::new();
    let app = w.app();
    let id = waiting(&w, &app).await;
    let (me, you) = (alice(), alice());
    let (a, b) = tokio::join!(
        app.submit(&me, id, press(&me, "call-1", allow()), None),
        app.submit(&you, id, press(&you, "call-1", refuse()), None),
    );
    let won = [a.is_ok(), b.is_ok()];
    assert_eq!(won.iter().filter(|w| **w).count(), 1, "{a:?} / {b:?}");
    let loser = a.err().or(b.err()).unwrap();
    assert_eq!(blocked_code(&loser), "approval_answered");
    let log = events(&app, &alice(), id).await;
    assert_eq!(answers_of(&log).len(), 1);
}

/// Guard 3: while a call waits, a message, a steer and a Stop & send are refused (409) and write
/// nothing; the person answers the call instead, and then messages are taken again.
#[tokio::test]
async fn text_is_refused_while_a_call_waits_and_taken_again_once_it_is_answered() {
    let w = World::new();
    let app = w.app();
    let id = waiting(&w, &app).await;
    let before = events(&app, &alice(), id).await.len();
    let rows_before = w.store.list_open_outbox(id).await.unwrap().len();

    for err in [
        app.post_message(&alice(), id, "yes".into(), None)
            .await
            .unwrap_err(),
        app.stop_and_send(&alice(), id, "yes".into(), None)
            .await
            .unwrap_err(),
    ] {
        assert_eq!(blocked_code(&err), "approval_pending", "{err}");
        assert_eq!(err.class(), ErrorClass::Rejected, "a 409");
    }
    assert_eq!(
        events(&app, &alice(), id).await.len(),
        before,
        "nothing logged"
    );
    assert_eq!(
        w.store.list_open_outbox(id).await.unwrap().len(),
        rows_before,
        "nothing queued"
    );

    app.submit(&alice(), id, press(&alice(), "call-1", refuse()), None)
        .await
        .unwrap();
    // answered: the task goes on, then a message of the next turn is taken
    let run = spawn_dispatcher(&app, fast(), "d2");
    wait_state(&app, &alice(), id, ThreadState::Done).await;
    run.shutdown().await;
    app.post_message(&alice(), id, "thanks".into(), None)
        .await
        .unwrap();
}

/// Guard 1: only the person who may run the thread answers. A reader of a shared thread, another
/// person and the person who has no right to invoke its agent write nothing, and the call stays
/// open for its owner.
#[tokio::test]
async fn only_the_person_who_runs_the_thread_answers() {
    let w = World::new();
    let app = w.app();
    let id = waiting(&w, &app).await;
    // a reader of the shared thread: they read it, and they do not answer for its owner
    let shared = w.app_with(AppConfig {
        sharing: SharingSettings::new(
            SharingMode::Public,
            Some(
                ShareKeys::new(
                    SecretString::from("0123456789abcdef0123456789abcdef".to_owned()),
                    None,
                )
                .unwrap(),
            ),
            PublicView::default(),
        )
        .unwrap(),
        ..AppConfig::default()
    });
    shared
        .share_thread(&alice(), id, ShareLevel::Internal)
        .await
        .unwrap();
    let reader = Principal {
        subject: None,
        roles: [Role::new("user")].into(),
        ..Principal::of(bob())
    };
    // (a link reads the thread without being its owner; no role of a reader writes to it, ADR 0039)
    let err = shared
        .submit(&reader, id, press(&bob(), "call-1", allow()), None)
        .await
        .unwrap_err();
    assert!(
        matches!(err, AppError::NotFound | AppError::Forbidden { .. }),
        "{err:?}"
    );

    // another person, who has no access at all
    let err = app
        .submit(&bob(), id, press(&bob(), "call-1", allow()), None)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound), "{err:?}");

    let log = events(&app, &alice(), id).await;
    assert!(answers_of(&log).is_empty(), "nothing was answered");
    assert_eq!(
        w.store
            .get_thread(None, id)
            .await
            .unwrap()
            .unwrap()
            .job
            .approval
            .open
            .as_deref(),
        Some("call-1"),
        "the call is still open for its owner"
    );
    assert!(
        !w.store
            .list_open_outbox(id)
            .await
            .unwrap()
            .iter()
            .any(|r| matches!(r.payload, OutboxPayload::Approval { .. }))
    );
}

/// The ask, the pause, and what the agent's own later words do: a status that is not the pause
/// closes the call (the agent went on by itself), so no message stays refused for good.
#[tokio::test]
async fn a_run_that_goes_on_without_the_answer_stops_refusing_messages() {
    let w = World::new();
    let app = w.app();
    let id = waiting(&w, &app).await;
    app.apply(
        id,
        Input::Agent {
            agent: AgentId::new("plain"),
            revision: None,
            update: AgentUpdate::Status {
                network_tier: None,
                state: AgentTaskState::Working,
                detail: None,
                tier: None,
            },
        },
        Some("test:working".into()),
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        w.store
            .get_thread(None, id)
            .await
            .unwrap()
            .unwrap()
            .job
            .approval
            .open,
        None
    );
    app.post_message(&alice(), id, "carry on".into(), None)
        .await
        .unwrap();
}

/// The person stops the job while a call waits: the call closes with the stop (nothing is left to
/// answer), and a late press is refused rather than sent to a task being cancelled.
#[tokio::test]
async fn a_stop_closes_the_call() {
    let w = World::new();
    let app = w.app();
    let id = waiting(&w, &app).await;
    app.cancel(&alice(), id).await.unwrap();
    let err = app
        .submit(&alice(), id, press(&alice(), "call-1", allow()), None)
        .await
        .unwrap_err();
    assert_eq!(blocked_code(&err), "approval_not_waiting");
}

/// Runs the inbox until the thread has its answer, as the timer gives it.
async fn expire(app: &std::sync::Arc<TestApp>, id: ThreadId) {
    let worker = InboxWorker::new(std::sync::Arc::clone(app), InboxConfig::default(), "w1");
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while answers_of(&events(app, &alice(), id).await).is_empty() {
            worker.tick().await;
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the timer answers");
}

/// A thread whose agent waits for `call-1` for two seconds more, the dispatcher stopped.
async fn waiting_briefly(app: &std::sync::Arc<TestApp>) -> ThreadId {
    let until = jiff::Timestamp::now() + jiff::SignedDuration::from_secs(2);
    let run = spawn_dispatcher(app, fast(), "d1");
    let t = create(app, &alice(), "plain", &format!("approve-until {until}")).await;
    wait_state(app, &alice(), t.id, ThreadState::Blocked).await;
    run.shutdown().await;
    t.id
}

/// Nobody answers: just before the agent stops waiting the call is refused, the agent is told by
/// the call's id, and the run goes on.
#[tokio::test]
async fn a_call_nobody_answers_is_refused_in_time_and_the_run_goes_on() {
    let w = World::new();
    let app = w.app();
    let id = waiting_briefly(&app).await;
    expire(&app, id).await;
    let log = events(&app, &alice(), id).await;
    assert_eq!(answers_of(&log)[0].by, ToolApprovalBy::Expiry);

    let run = spawn_dispatcher(&app, fast(), "d2");
    wait_state(&app, &alice(), id, ThreadState::Done).await;
    run.shutdown().await;
    let sends = w.agent.sends();
    let Call::Send(last) = sends.last().unwrap() else {
        unreachable!()
    };
    assert!(
        last.text.starts_with("approval call-1 refuse"),
        "{}",
        last.text
    );
}

/// The answer came after the agent's own limit: it refuses the answer, and the thread reads what
/// the task did meanwhile instead of failing.
#[tokio::test]
async fn an_answer_the_agent_waits_for_no_more_follows_its_task() {
    let w = World::new();
    let app = w.app();
    let id = waiting_briefly(&app).await;
    w.agent.release_gate();
    expire(&app, id).await;
    w.agent.fail_next_sends(1, || {
        orch_ports::AgentError::Rejected("the task does not wait for an answer to this call".into())
    });
    let run = spawn_dispatcher(&app, fast(), "d2");
    wait_state(&app, &alice(), id, ThreadState::Done).await;
    run.shutdown().await;
    assert_eq!(answers_of(&events(&app, &alice(), id).await).len(), 1);
}
