//! The end of a team member's turn is written (ADR 0074, amended 2026-12-13): the writer of
//! `handoff_proposed`, what it refuses, and that the person's answer then works on what it wrote.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::AppError;
use orch_core::{
    AgentId, Event, EventBody, EventKind, HandoffDecision, HandoffFate, Input, Member, MemberName,
    TeamCommand, TeamEvent, ThreadId, ThreadState, TurnEnd, TurnOutcome,
};
use support::*;

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(raw, AgentId::new("plain"), format!("the {raw}")).unwrap()
}

fn ends(who: &str, message: &str) -> TurnEnd {
    TurnEnd {
        member: name(who),
        outcome: TurnOutcome::Completed,
        final_message: message.to_owned(),
        tool_handoffs: Vec::new(),
        reason: None,
    }
}

/// A team thread whose lead's turn runs.
async fn running(app: &TestApp) -> ThreadId {
    let thread = create(app, &alice(), "plain", "build it").await.id;
    app.apply(
        thread,
        Input::TeamDecided {
            user: alice(),
            events: vec![
                TeamEvent::Formed {
                    lead: name("lead"),
                    members: vec![member("lead"), member("coder-a"), member("coder-b")],
                },
                TeamEvent::TurnStarted {
                    member: name("lead"),
                },
            ],
        },
        None,
        None,
        None,
    )
    .await
    .unwrap();
    thread
}

async fn of_kind(app: &TestApp, thread: ThreadId, kind: EventKind) -> Vec<Event> {
    events(app, &alice(), thread)
        .await
        .into_iter()
        .filter(|e| e.kind() == kind)
        .collect()
}

#[tokio::test]
async fn a_hand_off_is_proposed_blocks_the_thread_and_the_person_can_answer_it() {
    let w = World::new();
    let app = w.app();
    let thread = running(&app).await;
    let written = app
        .end_team_turn(
            thread,
            "task-1",
            ends("lead", "split it\n@coder-a @coder-b one each"),
        )
        .await
        .unwrap();
    assert_eq!(written.fate, HandoffFate::Proposed(1));
    assert!(written.waits);
    assert!(matches!(
        written.command,
        Some(TeamCommand::ArmHandoff { proposal: 1, .. })
    ));

    let proposed = of_kind(&app, thread, EventKind::HandoffProposed).await;
    assert_eq!(proposed.len(), 1);
    let EventBody::HandoffProposed(d) = &proposed[0].body else {
        panic!("a proposal");
    };
    assert_eq!(d.proposal, 1);
    assert_eq!(d.note.as_deref(), Some("one each"));
    assert_eq!(d.to, [name("coder-a"), name("coder-b")]);
    // the member's agent wrote it, never a person
    assert_ne!(proposed[0].actor.r#type, orch_core::ActorType::User);
    assert_eq!(
        of_kind(&app, thread, EventKind::TurnFinished).await.len(),
        1
    );

    let states: Vec<ThreadState> = of_kind(&app, thread, EventKind::ThreadState)
        .await
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::ThreadState(s) => Some(s.state),
            _ => None,
        })
        .collect();
    assert_eq!(states.last(), Some(&ThreadState::Blocked));

    // the owner's answer finds the hand-off the writer wrote
    let answered = app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap();
    assert_eq!(answered.to, vec![name("coder-a"), name("coder-b")]);
}

#[tokio::test]
async fn the_same_turn_is_written_once() {
    let w = World::new();
    let app = w.app();
    let thread = running(&app).await;
    app.end_team_turn(thread, "task-1", ends("lead", "@coder-a go"))
        .await
        .unwrap();
    let again = app
        .end_team_turn(thread, "task-1", ends("lead", "@coder-a go"))
        .await
        .unwrap_err();
    assert!(
        matches!(&again, AppError::Blocked { code, .. } if *code == "turn_not_running"),
        "{again:?}"
    );
    assert_eq!(
        of_kind(&app, thread, EventKind::HandoffProposed)
            .await
            .len(),
        1
    );
    assert_eq!(
        of_kind(&app, thread, EventKind::TurnFinished).await.len(),
        1
    );
}

#[tokio::test]
async fn what_it_refuses_writes_nothing() {
    let w = World::new();
    let app = w.app();
    let plain = create(&app, &alice(), "plain", "no team").await.id;
    let thread = running(&app).await;
    let before = events(&app, &alice(), thread).await.len();

    let e = app
        .end_team_turn(plain, "t", ends("lead", "x"))
        .await
        .unwrap_err();
    assert!(
        matches!(&e, AppError::Arrangement { code, .. } if *code == "not_team_thread"),
        "{e:?}"
    );
    let e = app
        .end_team_turn(thread, "t", ends("ghost", "x"))
        .await
        .unwrap_err();
    assert!(
        matches!(&e, AppError::Arrangement { code, .. } if *code == "not_team_member"),
        "{e:?}"
    );
    // a member whose turn does not run proposes nothing
    let e = app
        .end_team_turn(thread, "t", ends("coder-a", "@lead go"))
        .await
        .unwrap_err();
    assert!(
        matches!(&e, AppError::Blocked { code, .. } if *code == "turn_not_running"),
        "{e:?}"
    );
    for bad in ["", "a\nb", &"x".repeat(129)] {
        let e = app
            .end_team_turn(thread, bad, ends("lead", "x"))
            .await
            .unwrap_err();
        assert!(matches!(e, AppError::Invalid(_)), "{bad:?}");
    }
    let e = app
        .end_team_turn(ThreadId(uuid::Uuid::now_v7()), "t", ends("lead", "x"))
        .await
        .unwrap_err();
    assert!(matches!(e, AppError::NotFound));
    assert_eq!(events(&app, &alice(), thread).await.len(), before);
}

#[tokio::test]
async fn the_seventh_hand_off_of_one_message_is_capped() {
    let w = World::new();
    let app = w.app();
    let thread = running(&app).await;
    // six hand-offs are the cap; each is answered, and the lead's next turn starts
    for n in 1..=6_u32 {
        app.end_team_turn(thread, &format!("t{n}"), ends("lead", "@coder-a go"))
            .await
            .unwrap();
        app.decide_handoff(&alice(), thread, n, HandoffDecision::Approve)
            .await
            .unwrap();
        app.apply(
            thread,
            Input::TeamDecided {
                user: alice(),
                events: vec![
                    TeamEvent::TurnFinished {
                        member: name("coder-a"),
                        outcome: TurnOutcome::Completed,
                    },
                    TeamEvent::TurnStarted {
                        member: name("lead"),
                    },
                ],
            },
            None,
            None,
            None,
        )
        .await
        .unwrap();
    }
    let capped = app
        .end_team_turn(thread, "t7", ends("lead", "@coder-a go"))
        .await
        .unwrap();
    assert_eq!(capped.fate, HandoffFate::Capped);
    assert!(!capped.waits);
    assert_eq!(of_kind(&app, thread, EventKind::TeamCapped).await.len(), 1);
}
