//! A person's schedules through the application (issue #414): what is refused, who sees what, and a
//! firing: the first makes the thread, the next ones go into it, a late one fires once, a deleted one
//! never fires.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use jiff::{SignedDuration, Timestamp};
use orch_app::{AppError, NewSchedule, TimetableInput};
use orch_core::{AgentId, EventBody, EventKind, Origin, ScheduleId, ThreadId};
use orch_ports::{Principal, ScheduleStore};
use support::*;

fn who(user: orch_core::UserId) -> Principal {
    Principal::of(user)
}

fn daily(agent: &str, prompt: &str) -> NewSchedule {
    NewSchedule {
        agent: AgentId::new(agent),
        prompt: prompt.to_owned(),
        timetable: TimetableInput::Cron {
            expr: "0 9 * * *".to_owned(),
            zone: "UTC".to_owned(),
        },
    }
}

fn refusal(e: AppError) -> &'static str {
    match e {
        AppError::Schedule(r) => r.code(),
        other => panic!("not a schedule refusal: {other:?}"),
    }
}

fn days(n: i64) -> SignedDuration {
    SignedDuration::from_hours(24 * n)
}

#[tokio::test]
async fn a_schedule_is_made_listed_and_deleted_by_its_owner_alone() {
    let w = World::new();
    let app = w.app();
    let me = who(alice());
    let s = app
        .create_schedule(&me, daily("coder", "news"))
        .await
        .unwrap();
    assert!(s.next_due.is_some());
    assert_eq!(s.source.as_str(), "orchestrator");

    assert_eq!(app.list_schedules(&me, None).await.unwrap().len(), 1);
    assert_eq!(
        app.list_schedules(&me, Some(&AgentId::new("plain")))
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(app.get_schedule(&me, &s.id).await.unwrap().id, s.id);

    // another person sees nothing, and cannot delete: the answer for an id that never existed
    let you = who(bob());
    assert!(app.list_schedules(&you, None).await.unwrap().is_empty());
    assert!(matches!(
        app.get_schedule(&you, &s.id).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        app.delete_schedule(&you, &s.id).await,
        Err(AppError::NotFound)
    ));

    app.delete_schedule(&me, &s.id).await.unwrap();
    assert!(matches!(
        app.delete_schedule(&me, &s.id).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn what_the_rules_refuse_is_a_coded_refusal() {
    let w = World::new();
    let app = w.app();
    let me = who(alice());
    let mut bad = daily("nobody", "x");
    assert_eq!(
        refusal(app.create_schedule(&me, bad.clone()).await.unwrap_err()),
        "unknown_agent"
    );
    bad = daily("coder", "   ");
    assert_eq!(
        refusal(app.create_schedule(&me, bad).await.unwrap_err()),
        "empty_prompt"
    );
    let long = daily("coder", &"x".repeat(100_001));
    assert_eq!(
        refusal(app.create_schedule(&me, long).await.unwrap_err()),
        "prompt_too_long"
    );
    for (expr, zone, code) in [
        ("* * * *", "UTC", "bad_cron"),
        ("61 * * * *", "UTC", "bad_cron"),
        ("0 0 30 2 *", "UTC", "never_fires"),
        ("* * * * *", "Mars/Base", "bad_zone"),
    ] {
        let req = NewSchedule {
            timetable: TimetableInput::Cron {
                expr: expr.to_owned(),
                zone: zone.to_owned(),
            },
            ..daily("coder", "x")
        };
        assert_eq!(
            refusal(app.create_schedule(&me, req).await.unwrap_err()),
            code,
            "{expr} {zone}"
        );
    }
    let past = NewSchedule {
        timetable: TimetableInput::At(Timestamp::now() - SignedDuration::from_secs(5)),
        ..daily("coder", "x")
    };
    assert_eq!(
        refusal(app.create_schedule(&me, past).await.unwrap_err()),
        "at_in_past"
    );
    // nothing was stored
    assert!(app.list_schedules(&me, None).await.unwrap().is_empty());
}

#[tokio::test]
async fn at_most_fifty_schedules_a_person() {
    let w = World::new();
    let app = w.app();
    let me = who(alice());
    for _ in 0..50 {
        app.create_schedule(&me, daily("coder", "x")).await.unwrap();
    }
    assert!(matches!(
        app.create_schedule(&me, daily("coder", "x")).await,
        Err(AppError::TooManySchedules { limit: 50 })
    ));
}

#[tokio::test]
async fn the_first_firing_makes_the_thread_and_the_next_go_into_it() {
    let w = World::new();
    let app = w.app();
    let me = who(alice());
    let s = app
        .create_schedule(&me, daily("coder", "summarise the news"))
        .await
        .unwrap();
    let first_due = s.next_due.unwrap();

    // not yet
    assert_eq!(
        app.fire_due_schedules(first_due - SignedDuration::from_secs(1), 10)
            .await,
        0
    );
    assert_eq!(app.fire_due_schedules(first_due, 10).await, 1);
    // once only: the same instant again finds it armed for tomorrow
    assert_eq!(app.fire_due_schedules(first_due, 10).await, 0);

    let now = app.get_schedule(&me, &s.id).await.unwrap();
    let thread = now.thread.expect("the thread of the firings");
    assert_eq!(now.last_fired, Some(first_due));
    assert_eq!(now.next_due, Some(first_due + days(1)));

    let log = events(&app, &alice(), thread).await;
    let msgs: Vec<_> = log
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::UserMessage(m) => Some((m.text.clone(), m.origin)),
            _ => None,
        })
        .collect();
    assert_eq!(
        msgs,
        vec![("summarise the news".to_owned(), Origin::Schedule)]
    );

    // the second firing is a message of the same thread
    assert_eq!(app.fire_due_schedules(first_due + days(1), 10).await, 1);
    let now2 = app.get_schedule(&me, &s.id).await.unwrap();
    assert_eq!(now2.thread, Some(thread));
    let log = events(&app, &alice(), thread).await;
    let n = log
        .iter()
        .filter(|e| e.kind() == EventKind::UserMessage)
        .count();
    assert_eq!(n, 2);
    // the thread is the person's own
    assert_eq!(app.get_thread(&me, thread).await.unwrap().owner, alice());
}

#[tokio::test]
async fn a_firing_that_comes_late_fires_once_and_arms_the_next_slot_after_now() {
    let w = World::new();
    let app = w.app();
    let me = who(alice());
    let s = app
        .create_schedule(&me, daily("coder", "news"))
        .await
        .unwrap();
    let first_due = s.next_due.unwrap();
    // the orchestrator was down for five days
    let back = first_due + days(5) + SignedDuration::from_hours(3);
    assert_eq!(app.fire_due_schedules(back, 10).await, 1);
    assert_eq!(app.fire_due_schedules(back, 10).await, 0);
    let after = app.get_schedule(&me, &s.id).await.unwrap();
    let next = after.next_due.unwrap();
    assert!(next > back && next <= back + days(1));
    let log = events(&app, &alice(), after.thread.unwrap()).await;
    assert_eq!(
        log.iter()
            .filter(|e| e.kind() == EventKind::UserMessage)
            .count(),
        1
    );
}

#[tokio::test]
async fn an_at_schedule_fires_once_and_is_spent() {
    let w = World::new();
    let app = w.app();
    let me = who(alice());
    let at = Timestamp::now() + SignedDuration::from_secs(30);
    let req = NewSchedule {
        timetable: TimetableInput::At(at),
        ..daily("coder", "remind me")
    };
    let s = app.create_schedule(&me, req).await.unwrap();
    assert_eq!(s.next_due, Some(at));
    assert_eq!(app.fire_due_schedules(at, 10).await, 1);
    let spent = app.get_schedule(&me, &s.id).await.unwrap();
    assert_eq!(spent.next_due, None);
    assert!(spent.thread.is_some());
    assert_eq!(app.fire_due_schedules(at + days(30), 10).await, 0);
    // still listed, and the person may delete it
    app.delete_schedule(&me, &s.id).await.unwrap();
}

#[tokio::test]
async fn a_deleted_schedule_never_fires() {
    let w = World::new();
    let app = w.app();
    let me = who(alice());
    let s = app
        .create_schedule(&me, daily("coder", "news"))
        .await
        .unwrap();
    app.delete_schedule(&me, &s.id).await.unwrap();
    assert_eq!(
        app.fire_due_schedules(s.next_due.unwrap() + days(1), 10)
            .await,
        0
    );
}

#[tokio::test]
async fn two_workers_firing_the_same_schedule_make_one_message() {
    let w = World::new();
    let app = w.app();
    let second = w.app();
    let me = who(alice());
    let s = app
        .create_schedule(&me, daily("coder", "news"))
        .await
        .unwrap();
    let at = s.next_due.unwrap();
    let (a, b) = tokio::join!(
        app.fire_due_schedules(at, 10),
        second.fire_due_schedules(at, 10)
    );
    assert_eq!(a + b, 1);
    let thread: ThreadId = app.get_schedule(&me, &s.id).await.unwrap().thread.unwrap();
    let log = events(&app, &alice(), thread).await;
    assert_eq!(
        log.iter()
            .filter(|e| e.kind() == EventKind::UserMessage)
            .count(),
        1
    );
}

#[tokio::test]
async fn the_store_is_the_apps_own_not_a_copy() {
    // an id that does not parse is never a schedule
    assert!(ScheduleId::parse("nope").is_err());
    let w = World::new();
    let me = who(alice());
    let s = w
        .app()
        .create_schedule(&me, daily("coder", "x"))
        .await
        .unwrap();
    // a second app instance on the same store sees it
    assert!(
        w.store
            .get_schedule(&alice(), &s.id)
            .await
            .unwrap()
            .is_some()
    );
}
