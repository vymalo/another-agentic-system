//! A member asks for a checkpoint and the person answers it (ADR 0074 decision 11, amended
//! 2026-12-13): who may, what is written, and what is refused before anything is.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::AppError;
use orch_core::{
    Actor, AgentId, CheckpointDecision, Event, EventBody, EventKind, Input, Member, MemberName,
    TeamEvent, ThreadId, TurnEnd, TurnOutcome,
};
use support::*;

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(
        raw,
        AgentId::new(format!("agent-{raw}")),
        format!("the {raw}"),
    )
    .unwrap()
}

async fn write(app: &TestApp, thread: ThreadId, events: Vec<TeamEvent>) {
    app.apply(
        thread,
        Input::TeamDecided {
            user: alice(),
            events,
        },
        None,
        None,
        None,
    )
    .await
    .unwrap();
}

/// A thread of a lead and two coders, each its own agent, and the coder-a turn running.
async fn running(app: &TestApp) -> ThreadId {
    let thread = create(app, &alice(), "plain", "build it").await.id;
    write(
        app,
        thread,
        vec![
            TeamEvent::Formed {
                lead: name("lead"),
                members: vec![member("lead"), member("coder-a"), member("coder-b")],
            },
            TeamEvent::TurnStarted {
                member: name("coder-a"),
            },
        ],
    )
    .await;
    thread
}

async fn of_kind(app: &TestApp, thread: ThreadId, kind: EventKind) -> Vec<Event> {
    events(app, &alice(), thread)
        .await
        .into_iter()
        .filter(|e| e.kind() == kind)
        .collect()
}

fn agent(raw: &str) -> AgentId {
    AgentId::new(format!("agent-{raw}"))
}

#[tokio::test]
async fn the_tool_writes_one_checkpoint_by_the_members_agent_and_a_repeat_writes_none() {
    let w = World::new();
    let app = w.app();
    let thread = running(&app).await;
    let asked = app
        .ask_checkpoint(thread, &agent("coder-a"), "m1", "  look at the schema ")
        .await
        .unwrap();
    assert_eq!(
        (asked.member.clone(), asked.checkpoint),
        (name("coder-a"), 1)
    );
    let written = of_kind(&app, thread, EventKind::TeamCheckpoint).await;
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].actor.r#type, orch_core::ActorType::Agent);
    let EventBody::TeamCheckpoint(d) = &written[0].body else {
        panic!("a checkpoint");
    };
    assert_eq!(
        (d.reason.as_deref(), d.checkpoint, d.decision),
        (Some("look at the schema"), 1, None)
    );
    // the same call again is the same checkpoint
    let again = app
        .ask_checkpoint(thread, &agent("coder-a"), "m1", "look at the schema")
        .await
        .unwrap();
    assert_eq!(again.checkpoint, 1);
    assert_eq!(
        of_kind(&app, thread, EventKind::TeamCheckpoint).await.len(),
        1
    );
}

#[tokio::test]
async fn the_tool_is_refused_for_a_turn_that_does_not_run_a_blank_reason_and_a_plain_thread() {
    let w = World::new();
    let app = w.app();
    let thread = running(&app).await;
    // coder-b has no turn running
    let err = app
        .ask_checkpoint(thread, &agent("coder-b"), "m1", "x")
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Blocked { code, .. } if *code == "turn_not_running"),
        "{err:?}"
    );
    let err = app
        .ask_checkpoint(thread, &agent("coder-a"), "m1", " \n")
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Invalid(_)), "{err:?}");
    let err = app
        .ask_checkpoint(thread, &agent("coder-a"), "", "x")
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Invalid(_)), "{err:?}");
    let plain = create(&app, &alice(), "plain", "hi").await.id;
    let err = app
        .ask_checkpoint(plain, &agent("coder-a"), "m1", "x")
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Arrangement { code, .. } if *code == "not_team_thread"),
        "{err:?}"
    );
    assert!(
        of_kind(&app, thread, EventKind::TeamCheckpoint)
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn two_running_members_of_one_agent_are_refused_not_guessed() {
    let w = World::new();
    let app = w.app();
    let thread = create(&app, &alice(), "plain", "build it").await.id;
    let twin = |raw: &str| Member::new(raw, AgentId::new("agent-twin"), "the twin").unwrap();
    write(
        &app,
        thread,
        vec![
            TeamEvent::Formed {
                lead: name("twin-a"),
                members: vec![twin("twin-a"), twin("twin-b")],
            },
            TeamEvent::TurnStarted {
                member: name("twin-a"),
            },
            TeamEvent::TurnStarted {
                member: name("twin-b"),
            },
        ],
    )
    .await;
    let err = app
        .ask_checkpoint(thread, &AgentId::new("agent-twin"), "m1", "x")
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Blocked { code, .. } if *code == "member_ambiguous"),
        "{err:?}"
    );
}

#[tokio::test]
async fn the_owner_continues_and_the_log_says_who_and_what_and_no_turn_starts() {
    let w = World::new();
    let app = w.app();
    let thread = running(&app).await;
    app.ask_checkpoint(thread, &agent("coder-a"), "m1", "look")
        .await
        .unwrap();
    let before = events(&app, &alice(), thread).await.len();
    let answered = app
        .decide_checkpoint(&alice(), thread, 1, CheckpointDecision::Continue)
        .await
        .unwrap();
    assert_eq!(answered.checkpoint, 1);
    let all = events(&app, &alice(), thread).await;
    assert_eq!(all.len(), before + 1);
    let last = all.last().unwrap();
    assert_eq!(last.actor, Actor::user(&alice()));
    let EventBody::TeamCheckpoint(d) = &last.body else {
        panic!("an answer");
    };
    assert_eq!(d.decision, Some(CheckpointDecision::Continue));
    assert_eq!(d.member, name("coder-a"));
    // the turn of coder-a is the only one started
    assert_eq!(of_kind(&app, thread, EventKind::TurnStarted).await.len(), 1);
}

#[tokio::test]
async fn nobody_but_the_owner_may_answer_and_a_stranger_cannot_tell_the_thread_is_there() {
    let w = World::new();
    let app = w.app();
    let thread = running(&app).await;
    app.ask_checkpoint(thread, &agent("coder-a"), "m1", "look")
        .await
        .unwrap();
    for other in [bob(), bob_sub()] {
        let err = app
            .decide_checkpoint(&other, thread, 1, CheckpointDecision::Continue)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::NotFound), "{err:?}");
    }
    let err = app
        .decide_checkpoint(
            &alice(),
            ThreadId(uuid::Uuid::from_u128(7)),
            1,
            CheckpointDecision::Continue,
        )
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound), "{err:?}");
    assert_eq!(
        of_kind(&app, thread, EventKind::TeamCheckpoint).await.len(),
        1,
        "only the checkpoint itself"
    );
}

#[tokio::test]
async fn a_stale_or_repeated_answer_is_a_409_and_a_plain_thread_is_a_422() {
    let w = World::new();
    let app = w.app();
    let thread = running(&app).await;
    // nothing waits
    let err = app
        .decide_checkpoint(&alice(), thread, 1, CheckpointDecision::Continue)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Blocked { code, .. } if *code == "no_pending_checkpoint"),
        "{err:?}"
    );
    app.ask_checkpoint(thread, &agent("coder-a"), "m1", "look")
        .await
        .unwrap();
    let err = app
        .decide_checkpoint(&alice(), thread, 2, CheckpointDecision::Continue)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Blocked { code, .. } if *code == "stale_checkpoint"),
        "{err:?}"
    );
    app.decide_checkpoint(&alice(), thread, 1, CheckpointDecision::Continue)
        .await
        .unwrap();
    let err = app
        .decide_checkpoint(&alice(), thread, 1, CheckpointDecision::Continue)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Blocked { code, .. } if *code == "no_pending_checkpoint"),
        "{err:?}"
    );
    let plain = create(&app, &alice(), "plain", "hi").await.id;
    let err = app
        .decide_checkpoint(&alice(), plain, 1, CheckpointDecision::Continue)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Arrangement { code, .. } if *code == "not_team_thread"),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_message_of_the_person_ends_the_checkpoint_that_waited() {
    let w = World::new();
    let app = w.app();
    let thread = running(&app).await;
    app.ask_checkpoint(thread, &agent("coder-a"), "m1", "look")
        .await
        .unwrap();
    app.post_message(&alice(), thread, "go on".to_owned(), None)
        .await
        .unwrap();
    let err = app
        .decide_checkpoint(&alice(), thread, 1, CheckpointDecision::Continue)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Blocked { code, .. } if *code == "no_pending_checkpoint"),
        "{err:?}"
    );
}

#[tokio::test]
async fn the_end_of_a_turn_with_a_line_writes_a_checkpoint_and_blocks_the_thread() {
    let w = World::new();
    let app = w.app();
    let thread = running(&app).await;
    let written = app
        .end_team_turn(
            thread,
            "t1",
            TurnEnd {
                member: name("coder-a"),
                outcome: TurnOutcome::Completed,
                final_message: "done\n[checkpoint: check the diff]".into(),
                tool_handoffs: Vec::new(),
                reason: None,
            },
        )
        .await
        .unwrap();
    assert!(written.waits);
    assert_eq!(written.checkpoint, Some(1));
    assert_eq!(
        of_kind(&app, thread, EventKind::TeamCheckpoint).await.len(),
        1
    );
    // the person answers it
    app.decide_checkpoint(&alice(), thread, 1, CheckpointDecision::Continue)
        .await
        .unwrap();
}
