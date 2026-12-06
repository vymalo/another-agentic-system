//! A person's schedules through the application (issue #414): what is refused, who sees what, and a
//! firing: the first makes the thread, the next ones go into it, a late one fires once, a deleted one
//! never fires.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use jiff::{SignedDuration, Timestamp};
use orch_app::{AppError, NewSchedule, TimetableInput};
use orch_core::{
    AgentId, AgentTaskState, EventBody, EventKind, KnownExtension, Origin, ScheduleId,
    ScheduleSource, ThreadId, ThreadState,
};
use orch_ports::memory::Call;
use orch_ports::{Principal, ScheduleStore, ScheduledFiring};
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
        source: None,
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

// ------------------------------------------------------------------ schedules the agent keeps

fn agent_daily() -> NewSchedule {
    daily("coder", "summarise the news")
}

fn firing(
    remote: &str,
    due: &str,
    task: &str,
    state: AgentTaskState,
    answer: &str,
) -> ScheduledFiring {
    ScheduledFiring {
        remote_id: remote.to_owned(),
        due: due.to_owned(),
        task_id: task.to_owned(),
        state,
        answer: answer.to_owned(),
    }
}

#[tokio::test]
async fn an_agent_that_offers_schedules_keeps_the_schedule_and_the_row_points_at_it() {
    let w = World::new();
    w.agent.keep_schedules("coder", None);
    let app = w.app();
    let me = who(alice());
    let s = app.create_schedule(&me, agent_daily()).await.unwrap();
    assert_eq!(s.source, ScheduleSource::Agent);
    assert_eq!(s.remote.as_deref(), Some("r-1"));
    assert_eq!(s.next_due, None);
    // the agent got the operation, with the prompt; the orchestrator armed nothing
    assert_eq!(w.agent.kept_schedule_ids("coder"), vec!["r-1"]);
    assert_eq!(
        w.agent.kept_schedule_prompt("coder", "r-1").as_deref(),
        Some("summarise the news")
    );
    let row = w
        .store
        .get_schedule(&alice(), &s.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (row.source, row.remote.as_deref()),
        (ScheduleSource::Agent, Some("r-1"))
    );
    assert_eq!(
        app.fire_due_schedules(Timestamp::now() + days(400), 10)
            .await,
        0
    );

    // the same API lists and reads it, and only for its owner
    assert_eq!(app.list_schedules(&me, None).await.unwrap().len(), 1);
    assert_eq!(app.get_schedule(&me, &s.id).await.unwrap().id, s.id);
    assert!(
        app.list_schedules(&who(bob()), None)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        app.delete_schedule(&who(bob()), &s.id).await,
        Err(AppError::NotFound)
    ));
    assert_eq!(w.agent.kept_schedule_ids("coder"), vec!["r-1"]);

    app.delete_schedule(&me, &s.id).await.unwrap();
    assert!(w.agent.kept_schedule_ids("coder").is_empty());
    assert!(matches!(
        app.get_schedule(&me, &s.id).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn the_person_may_keep_it_in_the_orchestrator_even_when_the_agent_offers() {
    let w = World::new();
    w.agent.keep_schedules("coder", None);
    let app = w.app();
    let me = who(alice());
    let s = app
        .create_schedule(
            &me,
            NewSchedule {
                source: Some(ScheduleSource::Orchestrator),
                ..agent_daily()
            },
        )
        .await
        .unwrap();
    assert_eq!(s.source, ScheduleSource::Orchestrator);
    assert!(s.next_due.is_some() && s.remote.is_none());
    assert!(w.agent.kept_schedule_ids("coder").is_empty());
}

#[tokio::test]
async fn a_card_without_the_extension_is_plain_and_asking_for_the_agent_is_refused() {
    let w = World::new();
    let app = w.app();
    let me = who(alice());
    let s = app.create_schedule(&me, agent_daily()).await.unwrap();
    assert_eq!(s.source, ScheduleSource::Orchestrator);
    let asked = NewSchedule {
        source: Some(ScheduleSource::Agent),
        ..agent_daily()
    };
    assert_eq!(
        refusal(app.create_schedule(&me, asked.clone()).await.unwrap_err()),
        "agent_schedules_not_offered"
    );
    // other extensions do not count, and nothing was sent or stored for the refusal
    w.agent.set_extensions("coder", &[KnownExtension::Steer]);
    assert_eq!(
        refusal(app.create_schedule(&me, asked).await.unwrap_err()),
        "agent_schedules_not_offered"
    );
    assert_eq!(app.list_schedules(&me, None).await.unwrap().len(), 1);
    assert!(
        !w.agent
            .calls()
            .iter()
            .any(|c| matches!(c, Call::Schedule { .. }))
    );
}

#[tokio::test]
async fn the_card_is_read_on_each_call_so_a_withdrawn_extension_keeps_the_row_on_delete() {
    let w = World::new();
    w.agent.keep_schedules("coder", None);
    let app = w.app();
    let me = who(alice());
    let s = app.create_schedule(&me, agent_daily()).await.unwrap();
    // the agent is redeployed without the extension
    w.agent.set_extensions("coder", &[]);
    assert_eq!(
        refusal(app.delete_schedule(&me, &s.id).await.unwrap_err()),
        "agent_schedules_not_offered"
    );
    assert!(app.get_schedule(&me, &s.id).await.is_ok(), "the row stays");
    // a new schedule is plain now
    let later = app.create_schedule(&me, agent_daily()).await.unwrap();
    assert_eq!(later.source, ScheduleSource::Orchestrator);
    // back again: the delete goes through
    w.agent.keep_schedules("coder", None);
    app.delete_schedule(&me, &s.id).await.unwrap();
    assert!(w.agent.kept_schedule_ids("coder").is_empty());
}

#[tokio::test]
async fn an_agent_that_is_down_keeps_the_row_and_does_not_fail_a_listing() {
    let w = World::new();
    w.agent.keep_schedules("coder", None);
    let app = w.app();
    let me = who(alice());
    let s = app.create_schedule(&me, agent_daily()).await.unwrap();
    w.agent.set_card_down("coder", true);
    assert_eq!(app.list_schedules(&me, None).await.unwrap().len(), 1);
    assert!(matches!(
        app.delete_schedule(&me, &s.id).await,
        Err(AppError::Upstream { .. })
    ));
    assert!(app.get_schedule(&me, &s.id).await.is_ok());
}

#[tokio::test]
async fn the_agents_refusals_map_to_the_codes_and_leave_nothing_behind() {
    let w = World::new();
    w.agent.keep_schedules("coder", Some(1));
    let app = w.app();
    let me = who(alice());
    w.agent
        .refuse_next_schedule("coder", "the interval is shorter than 60 seconds");
    assert_eq!(
        refusal(app.create_schedule(&me, agent_daily()).await.unwrap_err()),
        "agent_refused"
    );
    assert!(app.list_schedules(&me, None).await.unwrap().is_empty());
    app.create_schedule(&me, agent_daily()).await.unwrap();
    // the agent's cap
    assert!(matches!(
        app.create_schedule(&me, agent_daily()).await,
        Err(AppError::TooManySchedules { .. })
    ));
    assert_eq!(app.list_schedules(&me, None).await.unwrap().len(), 1);
    // the person's own rules are checked before the agent is asked
    let bad = NewSchedule {
        timetable: TimetableInput::Cron {
            expr: "* * * *".to_owned(),
            zone: "UTC".to_owned(),
        },
        ..agent_daily()
    };
    assert_eq!(
        refusal(app.create_schedule(&me, bad).await.unwrap_err()),
        "bad_cron"
    );
}

#[tokio::test]
async fn a_firing_the_agent_ran_is_told_to_the_thread_and_starts_no_job() {
    let w = World::new();
    w.agent.keep_schedules("coder", None);
    let app = w.app();
    let me = who(alice());
    let s = app.create_schedule(&me, agent_daily()).await.unwrap();
    let other = app.create_schedule(&me, agent_daily()).await.unwrap();
    assert_ne!(s.remote, other.remote);
    let since = Timestamp::now() - SignedDuration::from_hours(1);

    // nothing yet
    assert_eq!(app.import_agent_firings(since, 100).await, 0);

    w.agent.set_firings(
        "coder",
        vec![
            firing(
                "r-1",
                "2026-12-06T09:00:00Z",
                "t1",
                AgentTaskState::Completed,
                "ten headlines",
            ),
            // still running: told when it ends
            firing(
                "r-1",
                "2026-12-07T09:00:00Z",
                "t2",
                AgentTaskState::Working,
                "",
            ),
            // not a schedule of ours
            firing(
                "r-99",
                "2026-12-06T09:00:00Z",
                "t3",
                AgentTaskState::Completed,
                "x",
            ),
        ],
    );
    assert_eq!(app.import_agent_firings(since, 100).await, 1);
    // a repeat of the same read changes nothing
    assert_eq!(app.import_agent_firings(since, 100).await, 0);

    let row = app.get_schedule(&me, &s.id).await.unwrap();
    let thread = row.thread.expect("the thread of the firings");
    assert_eq!(
        app.get_thread(&me, thread).await.unwrap().state,
        ThreadState::Done
    );
    let log = events(&app, &alice(), thread).await;
    let said: Vec<_> = log
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::UserMessage(m) => Some((m.text.clone(), m.origin)),
            EventBody::AgentMessage(m) => Some((m.text.clone(), Origin::Agui)),
            _ => None,
        })
        .collect();
    assert_eq!(
        said,
        vec![
            ("summarise the news".to_owned(), Origin::Schedule),
            ("ten headlines".to_owned(), Origin::Agui),
        ]
    );
    // the agent ran it already: nothing was delegated to it
    assert!(!w.agent.calls().iter().any(|c| matches!(c, Call::Send(_))));

    // the second firing goes into the same thread once it has ended
    w.agent.set_firings(
        "coder",
        vec![
            firing(
                "r-1",
                "2026-12-06T09:00:00Z",
                "t1",
                AgentTaskState::Completed,
                "ten headlines",
            ),
            firing(
                "r-1",
                "2026-12-07T09:00:00Z",
                "t2",
                AgentTaskState::Completed,
                "eleven headlines",
            ),
            firing(
                "r-1",
                "2026-12-08T09:00:00Z",
                "t4",
                AgentTaskState::Failed,
                "",
            ),
        ],
    );
    assert_eq!(app.import_agent_firings(since, 100).await, 2);
    assert_eq!(
        app.get_schedule(&me, &s.id).await.unwrap().thread,
        Some(thread)
    );
    let log = events(&app, &alice(), thread).await;
    assert_eq!(
        log.iter()
            .filter(|e| e.kind() == EventKind::UserMessage)
            .count(),
        3
    );
    // the thread is the person's own, and nobody else's
    assert!(app.get_thread(&who(bob()), thread).await.is_err());
}

#[tokio::test]
async fn two_workers_reading_the_same_firing_make_one_thread_and_one_record() {
    let w = World::new();
    w.agent.keep_schedules("coder", None);
    let app = w.app();
    let second = w.app();
    let me = who(alice());
    let s = app.create_schedule(&me, agent_daily()).await.unwrap();
    w.agent.set_firings(
        "coder",
        vec![firing(
            "r-1",
            "2026-12-06T09:00:00Z",
            "t1",
            AgentTaskState::Completed,
            "done",
        )],
    );
    let since = Timestamp::now() - SignedDuration::from_hours(1);
    let (a, b) = tokio::join!(
        app.import_agent_firings(since, 100),
        second.import_agent_firings(since, 100)
    );
    assert!(a + b >= 1);
    let thread = app.get_schedule(&me, &s.id).await.unwrap().thread.unwrap();
    let log = events(&app, &alice(), thread).await;
    assert_eq!(
        log.iter()
            .filter(|e| e.kind() == EventKind::UserMessage)
            .count(),
        1
    );
    assert_eq!(
        log.iter()
            .filter(|e| e.kind() == EventKind::AgentMessage)
            .count(),
        1
    );
}
