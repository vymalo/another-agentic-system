//! A member of a team reads its thread, or a child thread of it (ADR 0074 decision 9, amended
//! 2026-12-13): who may read what, and what is refused before anything is read.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::AppError;
use orch_core::{
    AgentId, EventKind, Input, MAX_STEPS_PAGE_BYTES, Member, MemberName, ReadInclude, SessionBy,
    SessionNews, SessionReport, SessionState, TeamEvent, ThreadId,
};
use orch_ports::ThreadStore;
use support::*;

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn agent(raw: &str) -> AgentId {
    AgentId::new(format!("agent-{raw}"))
}

fn member(raw: &str) -> Member {
    Member::new(raw, agent(raw), format!("the {raw}")).unwrap()
}

async fn team(app: &TestApp, text: &str) -> ThreadId {
    let thread = create(app, &alice(), "plain", text).await.id;
    app.apply(
        thread,
        Input::TeamDecided {
            user: alice(),
            events: vec![
                TeamEvent::Formed {
                    lead: name("lead"),
                    members: vec![member("lead"), member("coder")],
                },
                TeamEvent::TurnStarted {
                    member: name("coder"),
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

fn session(id: &str) -> SessionReport {
    SessionReport {
        session: id.into(),
        context_id: format!("ctx-1/s/{id}"),
        agent: "planner".into(),
        description: "Plan".into(),
        parent_context_id: None,
        keep_open: true,
        by: Some(SessionBy::Agent),
        state: SessionState::Idle,
        closing: false,
        round: None,
    }
}

async fn child_of(w: &World, app: &TestApp, parent: ThreadId, id: &str) -> ThreadId {
    app.child_sessions_news(parent, None, SessionNews::Listed(vec![session(id)]))
        .await
        .unwrap();
    w.store
        .child_threads(&alice(), parent)
        .await
        .unwrap()
        .into_iter()
        .find(|t| t.child_of.as_ref().is_some_and(|c| c.session == id))
        .unwrap()
        .id
}

fn blocked(error: &AppError) -> &'static str {
    match error {
        AppError::Blocked { code, .. } => code,
        other => panic!("{other:?}"),
    }
}

async fn read(
    app: &TestApp,
    thread: ThreadId,
    who: &str,
    target: Option<ThreadId>,
    cursor: Option<&str>,
) -> Result<orch_app::ThreadRead, AppError> {
    app.read_thread(thread, &agent(who), target, ReadInclude::Steps, cursor)
        .await
}

#[tokio::test]
async fn a_member_reads_its_own_thread_labelled_by_author_and_writes_nothing() {
    let w = World::new();
    let app = w.app();
    let thread = team(&app, "build it").await;
    app.ask_checkpoint(thread, &agent("coder"), "m1", "look at the plan")
        .await
        .unwrap();
    let before = events(&app, &alice(), thread).await.len();
    let got = read(&app, thread, "lead", None, None).await.unwrap();
    assert_eq!(got.thread, thread);
    let texts: Vec<_> = got.page.pieces.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(
        texts,
        ["person: build it", "@coder [checkpoint]: look at the plan"]
    );
    assert!(got.page.next.is_none());
    // the same thread named by its id is the same read
    let named = read(&app, thread, "coder", Some(thread), None)
        .await
        .unwrap();
    assert_eq!(named, got);
    // reading writes nothing
    assert_eq!(events(&app, &alice(), thread).await.len(), before);
}

#[tokio::test]
async fn a_thread_that_is_no_team_s_and_an_agent_that_is_no_member_read_nothing() {
    let w = World::new();
    let app = w.app();
    let plain = create(&app, &alice(), "plain", "hi").await.id;
    let err = read(&app, plain, "lead", None, None).await.unwrap_err();
    assert!(
        matches!(
            err,
            AppError::Arrangement {
                code: "not_team_thread",
                ..
            }
        ),
        "{err:?}"
    );
    assert!(
        !app.read_thread_offered(plain, &agent("lead"))
            .await
            .unwrap()
    );

    let thread = team(&app, "build it").await;
    let err = read(&app, thread, "stranger", None, None)
        .await
        .unwrap_err();
    assert_eq!(blocked(&err), "not_a_member");
    assert!(
        !app.read_thread_offered(thread, &agent("stranger"))
            .await
            .unwrap()
    );
    assert!(
        app.read_thread_offered(thread, &agent("lead"))
            .await
            .unwrap()
    );

    // a member that was removed reads nothing more
    app.apply(
        thread,
        Input::TeamDecided {
            user: alice(),
            events: vec![TeamEvent::MemberRemoved {
                name: name("coder"),
            }],
        },
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let err = read(&app, thread, "coder", None, None).await.unwrap_err();
    assert_eq!(blocked(&err), "not_a_member");
}

#[tokio::test]
async fn a_child_thread_is_read_by_its_own_team_and_nobody_s_else() {
    let w = World::new();
    let app = w.app();
    let thread = team(&app, "build it").await;
    let child = child_of(&w, &app, thread, "s1").await;
    let got = read(&app, thread, "lead", Some(child), None).await.unwrap();
    assert_eq!(got.thread, child);

    // another team's child thread: the same person, and another person
    let other = team(&app, "other").await;
    let other_child = child_of(&w, &app, other, "s9").await;
    let bob_thread = create(&app, &bob(), "plain", "bob's").await.id;
    let reasons = [other_child, other, bob_thread, ThreadId(uuid::Uuid::nil())];
    for target in reasons {
        let err = read(&app, thread, "lead", Some(target), None)
            .await
            .unwrap_err();
        assert_eq!(blocked(&err), "not_readable", "{target}");
    }
    // a child cannot read its parent through its own team (it is no team)
    let err = read(&app, child, "lead", Some(thread), None)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Arrangement { .. }), "{err:?}");
}

#[tokio::test]
async fn a_cursor_pages_and_a_cursor_that_points_nowhere_is_refused() {
    let w = World::new();
    let app = w.app();
    let long = "x".repeat(MAX_STEPS_PAGE_BYTES * 2 + 100);
    let thread = team(&app, &long).await;
    let first = read(&app, thread, "lead", None, None).await.unwrap();
    assert!(first.page.pieces[0].continues);
    let mut joined = String::new();
    let mut page = first.page;
    loop {
        for p in &page.pieces {
            joined.push_str(&p.text);
        }
        let Some(next) = page.next else { break };
        page = read(&app, thread, "lead", None, Some(&next.to_string()))
            .await
            .unwrap()
            .page;
    }
    assert_eq!(joined, format!("person: {long}"));
    for bad in ["", "x", "0.99999", "7.0", "0.1.2", "-1.0"] {
        let err = read(&app, thread, "lead", None, Some(bad))
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Invalid(_)), "{bad}: {err:?}");
    }
}

#[tokio::test]
async fn a_thread_over_the_bound_is_refused_whole_and_never_read_in_part() {
    let w = World::new();
    let app = w.app();
    let thread = team(&app, "build it").await;
    let events = events(&app, &alice(), thread).await;
    assert!(events.iter().any(|e| e.kind() == EventKind::TeamFormed));
    let err = app
        .read_thread_within(thread, &agent("lead"), None, ReadInclude::Steps, None, 1)
        .await
        .unwrap_err();
    assert_eq!(blocked(&err), "thread_too_long");
}
