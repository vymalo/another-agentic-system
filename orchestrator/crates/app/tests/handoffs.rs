//! A person answers a team's hand-off (ADR 0074 decision 10, amended 2026-12-12): who may, what is
//! written, and what is refused before anything is.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::AppError;
use orch_core::{
    AgentId, Event, EventBody, EventKind, HandoffDecision, Input, Member, MemberName, TeamEvent,
    ThreadId,
};
use support::*;

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(raw, AgentId::new("plain"), format!("the {raw}")).unwrap()
}

/// The team events the writer of T3d will write, put in the log the way a test can: as the person's
/// own input, which holds any team event (the transition's actor is not what is under test).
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

/// A thread of a lead and two coders, and the lead's hand-off to both that waits.
async fn waiting(app: &TestApp) -> ThreadId {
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
                member: name("lead"),
            },
            TeamEvent::HandoffProposed {
                from: name("lead"),
                to: vec![name("coder-a"), name("coder-b")],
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

#[tokio::test]
async fn the_owner_approves_and_the_log_says_who_and_what() {
    let w = World::new();
    let app = w.app();
    let thread = waiting(&app).await;
    let before = events(&app, &alice(), thread).await.len();

    let answered = app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap();
    assert_eq!(answered.proposal, 1);
    assert_eq!(answered.to, vec![name("coder-a"), name("coder-b")]);
    assert!(!answered.capped);

    let decided = of_kind(&app, thread, EventKind::HandoffDecided).await;
    assert_eq!(decided.len(), 1);
    assert_eq!(decided[0].actor, orch_core::Actor::user(&alice()));
    let EventBody::HandoffDecided(data) = &decided[0].body else {
        panic!("not a decision");
    };
    assert_eq!(data.decision, HandoffDecision::Approve);
    // the decision and a `turn_started` for each of the two members it goes to
    assert_eq!(events(&app, &alice(), thread).await.len(), before + 3);
    assert_eq!(of_kind(&app, thread, EventKind::TurnStarted).await.len(), 3);
}

#[tokio::test]
async fn a_refusal_is_logged_as_a_stop_and_names_nobody() {
    let w = World::new();
    let app = w.app();
    let thread = waiting(&app).await;
    let answered = app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Stop)
        .await
        .unwrap();
    assert!(answered.to.is_empty());
    let decided = of_kind(&app, thread, EventKind::HandoffDecided).await;
    let EventBody::HandoffDecided(data) = &decided[0].body else {
        panic!("not a decision");
    };
    assert_eq!(data.decision, HandoffDecision::Stop);
}

#[tokio::test]
async fn an_edit_and_a_redirect_carry_what_the_person_wrote() {
    let w = World::new();
    let app = w.app();
    let thread = waiting(&app).await;
    let answered = app
        .decide_handoff(
            &alice(),
            thread,
            1,
            HandoffDecision::Redirect {
                to: vec![name("coder-b")],
            },
        )
        .await
        .unwrap();
    assert_eq!(answered.to, vec![name("coder-b")]);

    let edited = waiting(&app).await;
    app.decide_handoff(
        &alice(),
        edited,
        1,
        HandoffDecision::Edit {
            note: "only the parser".into(),
        },
    )
    .await
    .unwrap();
    let decided = of_kind(&app, edited, EventKind::HandoffDecided).await;
    let EventBody::HandoffDecided(data) = &decided[0].body else {
        panic!("not a decision");
    };
    assert_eq!(
        data.decision,
        HandoffDecision::Edit {
            note: "only the parser".into()
        }
    );
}

#[tokio::test]
async fn nobody_but_the_owner_may_answer_and_a_stranger_cannot_tell_the_thread_is_there() {
    let w = World::new();
    let app = w.app();
    let thread = waiting(&app).await;
    for other in [bob(), bob_sub()] {
        let err = app
            .decide_handoff(&other, thread, 1, HandoffDecision::Approve)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::NotFound), "{err:?}");
    }
    let err = app
        .decide_handoff(
            &alice(),
            ThreadId(uuid::Uuid::from_u128(7)),
            1,
            HandoffDecision::Approve,
        )
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound), "{err:?}");
    assert!(
        of_kind(&app, thread, EventKind::HandoffDecided)
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn a_stale_or_repeated_answer_is_a_409_and_writes_nothing() {
    let w = World::new();
    let app = w.app();
    let thread = waiting(&app).await;
    let err = app
        .decide_handoff(&alice(), thread, 2, HandoffDecision::Approve)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Blocked { code, .. } if *code == "stale_handoff"),
        "{err:?}"
    );
    app.decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap();
    let err = app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Stop)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Blocked { code, .. } if *code == "no_pending_handoff"),
        "{err:?}"
    );
    assert_eq!(
        of_kind(&app, thread, EventKind::HandoffDecided).await.len(),
        1
    );
}

#[tokio::test]
async fn a_decision_a_timer_wrote_first_wins_the_race() {
    // The same key is written by whoever decides the hand-off: the second writer is refused as stale.
    let w = World::new();
    let app = w.app();
    let thread = waiting(&app).await;
    app.apply(
        thread,
        Input::TeamDecided {
            user: alice(),
            events: vec![TeamEvent::HandoffDecided {
                decision: HandoffDecision::Expired,
            }],
        },
        Some("handoff-decided:1".to_owned()),
        None,
        None,
    )
    .await
    .unwrap();
    let err = app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Blocked { .. }), "{err:?}");
    assert_eq!(
        of_kind(&app, thread, EventKind::HandoffDecided).await.len(),
        1
    );
}

#[tokio::test]
async fn a_thread_that_is_no_team_and_a_bad_answer_are_refused_before_a_write() {
    let w = World::new();
    let app = w.app();
    let plain = create(&app, &alice(), "plain", "hi").await.id;
    let err = app
        .decide_handoff(&alice(), plain, 1, HandoffDecision::Approve)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Arrangement { code, .. } if *code == "not_team_thread"),
        "{err:?}"
    );

    let thread = waiting(&app).await;
    let bad = [
        HandoffDecision::Edit { note: " ".into() },
        HandoffDecision::Auto,
        HandoffDecision::Expired,
    ];
    for decision in bad {
        let err = app
            .decide_handoff(&alice(), thread, 1, decision)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Invalid(_)), "{err:?}");
    }
    for to in [vec![], vec![name("lead")], vec![name("ghost")]] {
        let err = app
            .decide_handoff(&alice(), thread, 1, HandoffDecision::Redirect { to })
            .await
            .unwrap_err();
        assert!(
            matches!(&err, AppError::Arrangement { code, .. } if *code == "bad_redirect"),
            "{err:?}"
        );
    }
    assert!(
        of_kind(&app, thread, EventKind::HandoffDecided)
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn a_message_of_the_person_ends_the_hand_off_that_waited() {
    // Decision 4: the person's message always wins. It is no team event, so the log says it as a
    // `user_message` after the proposal, and the answer that comes late is refused.
    let w = World::new();
    let app = w.app();
    let thread = waiting(&app).await;
    app.post_message(&alice(), thread, "never mind, I will".to_owned(), None)
        .await
        .unwrap();
    let err = app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, AppError::Blocked { code, .. } if *code == "no_pending_handoff"),
        "{err:?}"
    );
    assert!(
        of_kind(&app, thread, EventKind::HandoffDecided)
            .await
            .is_empty()
    );
}

/// An approval starts an agent's work, so the kill switch holds it as it holds a message. A stop starts nothing.
#[tokio::test]
async fn a_blocked_person_may_only_stop_a_hand_off() {
    use orch_app::{AppConfig, BlockRefusal, KillSwitchSettings};
    use orch_ports::PersonBlocks as _;

    let w = World::new();
    let blocks = orch_ports::memory::MemoryPersonBlocks::new();
    let app = w.app_with(AppConfig {
        kill_switch: Some(KillSwitchSettings::new(blocks.clone())),
        ..AppConfig::default()
    });
    let thread = waiting(&app).await;
    blocks
        .block(&orch_ports::NewBlock {
            id: orch_ports::BlockId(uuid::Uuid::now_v7()),
            person: alice(),
            by: bob(),
            at: jiff::Timestamp::now(),
            reason: "spam".to_owned(),
        })
        .await
        .unwrap();
    let refused = app
        .decide_handoff(&alice(), thread, 1, HandoffDecision::Approve)
        .await
        .unwrap_err();
    assert!(
        matches!(refused, AppError::Block(BlockRefusal::Blocked)),
        "{refused:?}"
    );
    app.decide_handoff(&alice(), thread, 1, HandoffDecision::Stop)
        .await
        .unwrap();
}
