//! The kill switch (issue #295): off, it changes nothing; on, a person with a standing block is refused before
//! a thread, a message or a fork is written and no agent is called; only an operator switches it, with a reason
//! that is recorded; a lift lets the person back; a block stops the person's running jobs and their schedules
//! (owner decision of 2026-12-15) and a lift restores the schedules; a store that fails refuses; an operator is
//! never stopped; a blocked person cannot erase their account, and erasing it after a lift deletes their blocks.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orch_app::{
    AccountEraseSettings, AgentScope, AppConfig, AppError, BlockRefusal, Creation, ForkAt,
    ForkRequest, Inbound, KillSwitchSettings, NewSchedule, NewThread, Permission, Policy,
    Requester, RoleGrant, TimetableInput,
};
use orch_core::{AgentId, AgentTaskState, Classify, ErrorClass, ThreadId, UserId};
use orch_ports::ScheduleCall;
use orch_ports::memory::{Call, MemoryPersonBlocks};
use orch_ports::{OutboxKind, PersonBlocks as _, Principal, Role, ThreadListing, ThreadStore as _};
use support::*;
use uuid::Uuid;

fn grant(extra: &[Permission]) -> RoleGrant {
    RoleGrant {
        max_network_tier: None,
        permissions: BTreeSet::from([
            Permission::AgentRead,
            Permission::AgentInvoke,
            Permission::ThreadRead,
            Permission::ThreadWrite,
            Permission::AccountDelete,
        ])
        .into_iter()
        .chain(extra.iter().copied())
        .collect(),
        agents: AgentScope::All,
        max_tier: None,
        models: None,
    }
}

fn policy() -> Policy {
    Policy::new(
        BTreeMap::from([
            (Role::new("member"), grant(&[])),
            (Role::new("operator"), grant(&[Permission::Admin])),
            (Role::new("moderator"), grant(&[Permission::PersonBlock])),
        ]),
        Some(Role::new("member")),
    )
    .unwrap()
}

fn operator() -> Principal {
    Principal {
        roles: [Role::new("operator")].into(),
        ..Principal::of(UserId::new("operator@example.com"))
    }
}

fn second_operator() -> Principal {
    Principal {
        roles: [Role::new("operator")].into(),
        ..Principal::of(UserId::new("second@example.com"))
    }
}

fn app(w: &World, store: Option<&MemoryPersonBlocks>) -> Arc<TestApp> {
    w.app_with(AppConfig {
        policy: policy(),
        kill_switch: store.map(|s| KillSwitchSettings::new(s.clone())),
        account_erase: Some(
            AccountEraseSettings::new(
                90,
                "Delete it at the identity provider.",
                b"kill-switch-test-pseudonym-key-0123456789abcdef",
            )
            .unwrap(),
        ),
        ..AppConfig::default()
    })
}

async fn start(app: &TestApp, user: &impl Requester) -> Result<Creation, AppError> {
    app.create_thread_as(
        user,
        ThreadId(Uuid::now_v7()),
        NewThread {
            title: None,
            target: target("plain"),
            text: "hello".into(),
        },
        Inbound::default(),
    )
    .await
}

fn sends(w: &World) -> usize {
    w.agent
        .calls()
        .iter()
        .filter(|c| matches!(c, Call::Send(_)))
        .count()
}

fn blocked(err: &AppError) {
    assert!(
        matches!(err, AppError::Block(BlockRefusal::Blocked)),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Forbidden);
}

fn fork_after(seq: i64) -> ForkRequest {
    ForkRequest {
        at: ForkAt::AfterTurn { seq, first: None },
        target: None,
        id: None,
    }
}

fn fork_replacing(seq: i64) -> ForkRequest {
    ForkRequest {
        at: ForkAt::Replace {
            network_tier: None,
            seq,
            text: "edited".to_owned(),
            message_id: Some("m-edit".to_owned()),
            tier: None,
            locale: None,
            pick: None,
            signed_prompt: None,
        },
        target: None,
        id: None,
    }
}

#[tokio::test]
async fn with_no_kill_switch_nothing_changes_and_the_procedures_say_so() {
    let w = World::new();
    let app = app(&w, None);
    assert!(!app.kill_switch_on());
    assert!(matches!(
        start(&app, &alice()).await,
        Ok(Creation::Created { .. })
    ));
    let error = app
        .block_person(&operator(), "alice@example.com", "why")
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::Block(BlockRefusal::Disabled)));
    assert_eq!(error.class(), ErrorClass::NotFound);
    assert!(app.list_blocks(&operator()).await.is_err());
    assert!(
        app.unblock_person(&operator(), "alice@example.com", "why")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_blocked_person_starts_no_thread_message_or_fork_and_no_agent_is_asked() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    // alice has a thread from before she was blocked, and so has bob
    let Creation::Created { thread: record, .. } = start(&on, &alice()).await.unwrap() else {
        panic!("created");
    };
    let thread = record.id;
    assert!(start(&on, &bob()).await.is_ok());
    on.block_person(&operator(), " Alice@Example.COM ", "farming the compute")
        .await
        .unwrap();
    let sent = sends(&w);
    let threads_before = on
        .list_threads(&alice(), ThreadListing::recent(None, 50, false))
        .await
        .unwrap()
        .len();

    blocked(&start(&on, &alice()).await.unwrap_err());
    blocked(
        &on.post_message(&alice(), thread, "again".into(), None)
            .await
            .unwrap_err(),
    );
    blocked(
        &on.fork_thread(&alice(), thread, fork_after(1))
            .await
            .unwrap_err(),
    );
    blocked(
        &on.fork_thread(&alice(), thread, fork_replacing(1))
            .await
            .unwrap_err(),
    );
    assert_eq!(sends(&w), sent, "no agent was asked");
    assert_eq!(
        on.list_threads(&alice(), ThreadListing::recent(None, 50, false))
            .await
            .unwrap()
            .len(),
        threads_before,
        "no thread or fork was written"
    );
    let log = events(&on, &alice(), thread).await;
    assert_eq!(
        log.iter()
            .filter(|e| matches!(e.body, orch_core::EventBody::UserMessage(_)))
            .count(),
        1,
        "nothing was written for the refused message"
    );
    // the person still reads their own threads, and somebody else is not stopped
    assert!(on.get_thread(&alice(), thread).await.is_ok());
    assert!(start(&on, &bob()).await.is_ok());
}

#[tokio::test]
async fn a_lift_lets_the_person_back_and_the_person_may_still_cancel_a_run() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let Creation::Created { thread: record, .. } = start(&on, &alice()).await.unwrap() else {
        panic!("created");
    };
    let thread = record.id;
    on.block_person(&operator(), "alice@example.com", "r")
        .await
        .unwrap();
    // cancelling the work already running is not new work: a blocked person may still do it
    on.cancel(&alice(), thread).await.unwrap();
    blocked(&start(&on, &alice()).await.unwrap_err());
    on.unblock_person(&second_operator(), "alice@example.com", "reviewed")
        .await
        .unwrap();
    assert!(start(&on, &alice()).await.is_ok());
    assert!(
        on.post_message(&alice(), thread, "back".into(), None)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn only_an_operator_switches_and_a_bad_key_or_reason_writes_nothing() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    for who in [alice(), bob()] {
        assert!(matches!(
            on.block_person(&who, "carol@example.com", "x")
                .await
                .unwrap_err(),
            AppError::Forbidden {
                permission: Permission::PersonBlock,
                ..
            }
        ));
        assert!(matches!(
            on.unblock_person(&who, "carol@example.com", "x")
                .await
                .unwrap_err(),
            AppError::Forbidden { .. }
        ));
        assert!(matches!(
            on.list_blocks(&who).await.unwrap_err(),
            AppError::Forbidden { .. }
        ));
    }
    for (person, reason) in [
        ("", "r"),
        ("  ", "r"),
        ("carol@example.com", ""),
        ("carol@example.com", "  "),
        ("carol@example.com", "two\nlines"),
        ("carol@example.com", &"x".repeat(501)),
        ("a\u{7}b", "r"),
        // an operator cannot block themselves
        ("operator@example.com", "r"),
        (" Operator@Example.com ", "r"),
    ] {
        assert!(
            matches!(
                on.block_person(&operator(), person, reason)
                    .await
                    .unwrap_err(),
                AppError::Invalid(_)
            ),
            "{person:?} {reason:?}"
        );
    }
    assert!(on.list_blocks(&operator()).await.unwrap().is_empty());
    assert!(store.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn every_switch_is_recorded_with_who_when_and_why_and_a_second_block_is_refused() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    on.block_person(&operator(), "alice@example.com", "mining")
        .await
        .unwrap();
    let again = on
        .block_person(&second_operator(), "alice@example.com", "again")
        .await
        .unwrap_err();
    assert!(matches!(
        again,
        AppError::Block(BlockRefusal::AlreadyBlocked)
    ));
    assert_eq!(again.class(), ErrorClass::Rejected);
    on.unblock_person(&second_operator(), "alice@example.com", "reviewed")
        .await
        .unwrap();
    // a lift with nothing standing is a not found
    assert!(matches!(
        on.unblock_person(&second_operator(), "alice@example.com", "again")
            .await
            .unwrap_err(),
        AppError::NotFound
    ));
    let listed = on.list_blocks(&operator()).await.unwrap();
    assert_eq!(listed.len(), 1);
    let block = &listed[0];
    assert_eq!(block.person.as_str(), "alice@example.com");
    assert_eq!(block.reason, "mining");
    assert_eq!(block.blocked_by.as_str(), "operator@example.com");
    let lift = block.lifted.as_ref().unwrap();
    assert_eq!(lift.by.as_str(), "second@example.com");
    assert_eq!(lift.reason, "reviewed");
    assert!(lift.at >= block.blocked_at);
}

#[tokio::test]
async fn an_operator_is_never_stopped_and_a_store_that_fails_refuses_everybody_else() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    // the operators cannot lock each other out: a block of an operator does not stop them, and they
    // can still lift it and list
    on.block_person(&operator(), "second@example.com", "r")
        .await
        .unwrap();
    assert!(start(&on, &second_operator()).await.is_ok());
    assert!(on.list_blocks(&second_operator()).await.is_ok());
    on.unblock_person(&second_operator(), "second@example.com", "r")
        .await
        .unwrap();
    // a store that cannot answer refuses a person who is not an operator, with a 503 class
    store.set_down(true);
    let error = start(&on, &alice()).await.unwrap_err();
    assert!(matches!(error, AppError::Block(BlockRefusal::Unavailable)));
    assert_eq!(error.class(), ErrorClass::Transient);
    assert!(
        on.post_message(&alice(), ThreadId(Uuid::now_v7()), "x".into(), None)
            .await
            .is_err()
    );
    // an operator is not asked, so a store that is down does not lock them out of starting work
    assert!(start(&on, &operator()).await.is_ok());
    // but the switch's own procedures fail closed too
    assert!(matches!(
        on.list_blocks(&operator()).await.unwrap_err(),
        AppError::Block(BlockRefusal::Unavailable)
    ));
}

#[tokio::test]
async fn erasing_an_account_deletes_the_blocks_that_name_the_person() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let ana = Principal {
        roles: [Role::new("member")].into(),
        ..Principal::of(UserId::new("ana@example.test"))
    };
    on.block_person(&operator(), "ana@example.test", "first")
        .await
        .unwrap();
    on.unblock_person(&operator(), "ana@example.test", "ok")
        .await
        .unwrap();
    on.block_person(&operator(), "ana@example.test", "second")
        .await
        .unwrap();
    on.block_person(&operator(), "ben@example.test", "other")
        .await
        .unwrap();
    // a block refuses the erasure; the lift lets it through and it deletes the person's rows
    blocked(
        &on.erase_account(&ana, "ana@example.test", "ana@example.test")
            .await
            .unwrap_err(),
    );
    on.unblock_person(&operator(), "ana@example.test", "reviewed")
        .await
        .unwrap();
    on.erase_account(&ana, "ana@example.test", "ana@example.test")
        .await
        .unwrap();
    let left = store.list().await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].person.as_str(), "ben@example.test");
    assert!(
        !store
            .is_blocked(&UserId::new("ana@example.test"))
            .await
            .unwrap()
    );
}

fn member(user: &str) -> Principal {
    Principal {
        roles: [Role::new("member")].into(),
        ..Principal::of(UserId::new(user))
    }
}

async fn daily_for(on: &TestApp, who: &Principal) -> Result<orch_core::Schedule, AppError> {
    on.create_schedule(
        who,
        NewSchedule {
            agent: AgentId::new("plain"),
            prompt: "morning".to_owned(),
            timetable: TimetableInput::Cron {
                expr: "0 9 * * *".to_owned(),
                zone: "UTC".to_owned(),
            },
            source: None,
        },
    )
    .await
}

async fn stop_rows(w: &World, thread: ThreadId) -> usize {
    w.store
        .list_open_outbox(thread)
        .await
        .unwrap()
        .iter()
        .filter(|r| r.kind == OutboxKind::Cancel)
        .count()
}

#[tokio::test]
async fn a_block_cancels_the_running_jobs_of_the_person_and_no_one_elses() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let Creation::Created { thread: ana1, .. } =
        start(&on, &member("ana@example.test")).await.unwrap()
    else {
        panic!("created");
    };
    let Creation::Created { thread: ana2, .. } =
        start(&on, &member("ana@example.test")).await.unwrap()
    else {
        panic!("created");
    };
    let Creation::Created { thread: ben, .. } =
        start(&on, &member("ben@example.test")).await.unwrap()
    else {
        panic!("created");
    };
    assert_eq!(stop_rows(&w, ana1.id).await, 0);
    on.block_person(&operator(), "ana@example.test", "mining")
        .await
        .unwrap();
    // each job is asked to stop through the log and the commit, as the person's own Stop does
    assert_eq!(stop_rows(&w, ana1.id).await, 1);
    assert_eq!(stop_rows(&w, ana2.id).await, 1);
    assert_eq!(
        stop_rows(&w, ben.id).await,
        0,
        "another person's job runs on"
    );
    // a repeat finishes the sweep and says the block stands
    assert!(matches!(
        on.block_person(&operator(), "ana@example.test", "again")
            .await
            .unwrap_err(),
        AppError::Block(BlockRefusal::AlreadyBlocked)
    ));
}

#[tokio::test]
async fn a_schedule_does_not_fire_while_its_owner_is_blocked_and_fires_after_the_lift() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let ana = member("ana@example.test");
    let ben = member("ben@example.test");
    let hers = daily_for(&on, &ana).await.unwrap();
    let his = daily_for(&on, &ben).await.unwrap();
    let due = hers.next_due.unwrap();
    on.block_person(&operator(), "ana@example.test", "mining")
        .await
        .unwrap();
    // only ben's fires; ana's stays armed, nothing claimed, no thread made
    assert_eq!(on.fire_due_schedules(due, 10).await, 1);
    let kept = on.get_schedule(&ana, &hers.id).await.unwrap();
    assert_eq!(kept.next_due, Some(due));
    assert_eq!(kept.thread, None);
    // the schedule stays active and says why the slot waits
    assert_eq!(kept.state, orch_core::ScheduleState::Active);
    assert_eq!(
        kept.last_refusal.map(|r| r.reason),
        Some(orch_core::FiringRefusal::Blocked)
    );
    assert!(
        on.get_schedule(&ben, &his.id)
            .await
            .unwrap()
            .thread
            .is_some()
    );
    assert_eq!(on.fire_due_schedules(due, 10).await, 0);
    on.unblock_person(&operator(), "ana@example.test", "reviewed")
        .await
        .unwrap();
    assert_eq!(on.fire_due_schedules(due, 10).await, 1);
    let fired = on.get_schedule(&ana, &hers.id).await.unwrap();
    assert!(fired.thread.is_some());
    assert_ne!(fired.next_due, Some(due));
}

#[tokio::test]
async fn a_schedule_of_an_operator_fires_whatever_blocks_name_the_key() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let op = operator();
    let s = daily_for(&on, &op).await.unwrap();
    // a block that names an operator (a row written by hand, as `block_person` refuses it)
    store
        .block(&orch_ports::NewBlock {
            id: orch_ports::BlockId(Uuid::now_v7()),
            person: op.user.clone(),
            by: UserId::new("second@example.com"),
            at: jiff::Timestamp::now(),
            reason: "r".to_owned(),
        })
        .await
        .unwrap();
    assert_eq!(on.fire_due_schedules(s.next_due.unwrap(), 10).await, 1);
}

#[tokio::test]
async fn the_firings_an_agent_ran_are_not_told_to_a_blocked_persons_thread_until_the_lift() {
    let w = World::new();
    w.agent.keep_schedules("plain", None);
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let ana = member("ana@example.test");
    let s = daily_for(&on, &ana).await.unwrap();
    let remote = s.remote.clone().expect("the agent keeps it");
    w.agent.set_firings(
        "plain",
        vec![orch_ports::ScheduledFiring {
            remote_id: remote,
            due: "2026-12-06T09:00:00Z".parse().unwrap(),
            task_id: "t1".to_owned(),
            state: AgentTaskState::Completed,
            answer: "done".to_owned(),
        }],
    );
    let since = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(1);
    on.block_person(&operator(), "ana@example.test", "mining")
        .await
        .unwrap();
    assert_eq!(on.import_agent_firings(since, 100).await, 0);
    assert_eq!(on.get_schedule(&ana, &s.id).await.unwrap().thread, None);
    on.unblock_person(&operator(), "ana@example.test", "reviewed")
        .await
        .unwrap();
    assert_eq!(on.import_agent_firings(since, 100).await, 1);
    assert!(on.get_schedule(&ana, &s.id).await.unwrap().thread.is_some());
}

#[tokio::test]
async fn a_blocked_person_cannot_erase_their_account_until_the_lift() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let ana = member("ana@example.test");
    on.block_person(&operator(), "ana@example.test", "mining")
        .await
        .unwrap();
    // the refusal is 403 `person_blocked`, asked before anything is touched
    blocked(
        &on.erase_account(&ana, "ana@example.test", "ana@example.test")
            .await
            .unwrap_err(),
    );
    assert!(store.is_blocked(&ana.user).await.unwrap());
    on.unblock_person(&operator(), "ana@example.test", "reviewed")
        .await
        .unwrap();
    on.erase_account(&ana, "ana@example.test", "ana@example.test")
        .await
        .unwrap();
}

/// Deletion must not hide abuse: the service that erases accounts gets the same refusal.
#[tokio::test]
async fn a_service_cannot_erase_a_blocked_person_until_the_lift() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let person = member("sub-blocked");
    on.block_person(&operator(), "sub-blocked", "abuse")
        .await
        .unwrap();
    let account = orch_core::AccountId::of_user(&person.user).unwrap();
    blocked(&on.erase_account_for_service(&account).await.unwrap_err());
    on.unblock_person(&operator(), "sub-blocked", "reviewed")
        .await
        .unwrap();
    on.erase_account_for_service(&account).await.unwrap();
}

#[tokio::test]
async fn an_operator_is_not_stopped_from_erasing_their_account() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let op = operator();
    store
        .block(&orch_ports::NewBlock {
            id: orch_ports::BlockId(Uuid::now_v7()),
            person: op.user.clone(),
            by: UserId::new("second@example.com"),
            at: jiff::Timestamp::now(),
            reason: "r".to_owned(),
        })
        .await
        .unwrap();
    // the check passes whatever block names them
    let answer = on
        .erase_account(&op, op.user.as_str(), op.user.as_str())
        .await;
    assert!(answer.is_ok(), "{answer:?}");
}

/// A block and its lift written by hand at the instants given, as a store that holds history does.
async fn blocked_between(
    store: &MemoryPersonBlocks,
    person: &str,
    from: jiff::Timestamp,
    to: Option<jiff::Timestamp>,
) {
    store
        .block(&orch_ports::NewBlock {
            id: orch_ports::BlockId(Uuid::now_v7()),
            person: UserId::new(person),
            by: UserId::new("second@example.com"),
            at: from,
            reason: "r".to_owned(),
        })
        .await
        .unwrap();
    if let Some(to) = to {
        store
            .lift(
                &UserId::new(person),
                &UserId::new("second@example.com"),
                to,
                "ok",
            )
            .await
            .unwrap();
    }
}

async fn orchestrator_kept(on: &TestApp, who: &Principal, prompt: &str) -> orch_core::Schedule {
    on.create_schedule(
        who,
        NewSchedule {
            agent: AgentId::new("plain"),
            prompt: prompt.to_owned(),
            timetable: TimetableInput::Cron {
                expr: "0 9 * * *".to_owned(),
                zone: "UTC".to_owned(),
            },
            source: Some(orch_core::ScheduleSource::Orchestrator),
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn a_slot_that_came_due_while_blocked_is_not_fired_late_after_the_lift() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let ana = member("ana@example.test");
    let ben = member("ben@example.test");
    let hers = orchestrator_kept(&on, &ana, "morning").await;
    let his = orchestrator_kept(&on, &ben, "morning").await;
    let due = hers.next_due.unwrap();
    let hour = jiff::SignedDuration::from_hours(1);
    // ana was blocked from an hour before the slot to an hour after it; ben was never blocked
    blocked_between(&store, "ana@example.test", due - hour, Some(due + hour)).await;
    let now = due + hour + hour;
    // ben's slot fires; ana's is skipped: nothing is sent, no thread is made, `lastFired` stays
    assert_eq!(on.fire_due_schedules(now, 10).await, 1);
    assert!(
        on.get_schedule(&ben, &his.id)
            .await
            .unwrap()
            .thread
            .is_some()
    );
    let skipped = on.get_schedule(&ana, &hers.id).await.unwrap();
    assert_eq!((skipped.thread, skipped.last_fired), (None, None));
    let next = skipped.next_due.unwrap();
    assert!(next > now, "the schedule waits for its next slot");
    assert_eq!(on.fire_due_schedules(now, 10).await, 0);
    // the next slot is not in a block: it fires
    assert_eq!(on.fire_due_schedules(next, 10).await, 2);
    assert!(
        on.get_schedule(&ana, &hers.id)
            .await
            .unwrap()
            .thread
            .is_some()
    );
}

#[tokio::test]
async fn a_slot_before_the_block_still_fires_once_late_and_a_one_time_slot_in_a_block_is_missed() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let ana = member("ana@example.test");
    let s = orchestrator_kept(&on, &ana, "morning").await;
    let due = s.next_due.unwrap();
    let hour = jiff::SignedDuration::from_hours(1);
    // the block began after the slot came due and ended before the worker looked: a late firing, once
    blocked_between(
        &store,
        "ana@example.test",
        due + hour,
        Some(due + hour + hour),
    )
    .await;
    assert_eq!(on.fire_due_schedules(due + hour * 3, 10).await, 1);
    assert!(on.get_schedule(&ana, &s.id).await.unwrap().thread.is_some());

    let ben = member("ben@example.test");
    let at = jiff::Timestamp::now() + jiff::SignedDuration::from_hours(24);
    let once = on
        .create_schedule(
            &ben,
            NewSchedule {
                agent: AgentId::new("plain"),
                prompt: "once".to_owned(),
                timetable: TimetableInput::At(at),
                source: Some(orch_core::ScheduleSource::Orchestrator),
            },
        )
        .await
        .unwrap();
    blocked_between(&store, "ben@example.test", at - hour, Some(at + hour)).await;
    // (ana's next daily slot fires here too; only ben's is looked at)
    on.fire_due_schedules(at + hour * 2, 10).await;
    let spent = on.get_schedule(&ben, &once.id).await.unwrap();
    assert_eq!((spent.next_due, spent.thread), (None, None));
    // and it says why it never ran
    assert!(
        matches!(
            spent.state,
            orch_core::ScheduleState::Stopped {
                reason: orch_core::StoppedReason::Missed,
                ..
            }
        ),
        "{:?}",
        spent.state
    );
}

/// How many `pause` and how many `resume` calls reached the agent.
fn pauses(w: &World) -> (usize, usize) {
    let calls = w.agent.calls();
    let count = |want_pause: bool| {
        calls
            .iter()
            .filter(|c| match c {
                Call::Schedule { call, .. } => matches!(
                    (call, want_pause),
                    (ScheduleCall::Pause { .. }, true) | (ScheduleCall::Resume { .. }, false)
                ),
                _ => false,
            })
            .count()
    };
    (count(true), count(false))
}

#[tokio::test]
async fn a_block_pauses_the_schedules_an_agent_keeps_and_the_lift_resumes_them() {
    let w = World::new();
    w.agent.keep_schedules("plain", None);
    w.agent.keep_schedules_with_pause("plain");
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let ana = member("ana@example.test");
    let ben = member("ben@example.test");
    let hers = daily_for(&on, &ana).await.unwrap().remote.unwrap();
    let his = daily_for(&on, &ben).await.unwrap().remote.unwrap();
    on.block_person(&operator(), "ana@example.test", "mining")
        .await
        .unwrap();
    assert_eq!(w.agent.paused_schedule_ids("plain"), vec![hers.clone()]);
    // a pass of the worker finds the agent and the switch agreeing and calls nothing more
    let since = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(1);
    on.import_agent_firings(since, 100).await;
    assert_eq!(pauses(&w), (1, 0));
    on.unblock_person(&operator(), "ana@example.test", "reviewed")
        .await
        .unwrap();
    assert!(w.agent.paused_schedule_ids("plain").is_empty());
    assert_eq!(pauses(&w), (1, 1));
    assert_ne!(hers, his);
}

#[tokio::test]
async fn a_pass_of_the_worker_repeats_a_pause_or_a_resume_that_did_not_happen() {
    let w = World::new();
    w.agent.keep_schedules("plain", None);
    w.agent.keep_schedules_with_pause("plain");
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let ana = member("ana@example.test");
    let s = daily_for(&on, &ana).await.unwrap();
    let since = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(1);
    // a block written behind the application's back (a call that failed, a restart): the pass catches up
    blocked_between(&store, "ana@example.test", jiff::Timestamp::now(), None).await;
    on.import_agent_firings(since, 100).await;
    assert_eq!(
        w.agent.paused_schedule_ids("plain"),
        vec![s.remote.clone().unwrap()]
    );
    store
        .lift(
            &UserId::new("ana@example.test"),
            &UserId::new("second@example.com"),
            jiff::Timestamp::now(),
            "ok",
        )
        .await
        .unwrap();
    on.import_agent_firings(since, 100).await;
    assert!(w.agent.paused_schedule_ids("plain").is_empty());
}

#[tokio::test]
async fn an_agent_without_pause_is_sent_neither_call_and_its_firings_in_a_block_are_withheld() {
    let w = World::new();
    w.agent.keep_schedules("plain", None);
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let ana = member("ana@example.test");
    let s = daily_for(&on, &ana).await.unwrap();
    let remote = s.remote.clone().unwrap();
    let t0: jiff::Timestamp = "2026-12-06T00:00:00Z".parse().unwrap();
    let hour = jiff::SignedDuration::from_hours(1);
    // blocked from 08:00 to 10:00; the agent fired at 07:00, 09:00 and 11:00
    blocked_between(
        &store,
        "ana@example.test",
        t0 + hour * 8,
        Some(t0 + hour * 10),
    )
    .await;
    let firing = |at: i32, task: &str| orch_ports::ScheduledFiring {
        remote_id: remote.clone(),
        due: (t0 + hour * at).to_string(),
        task_id: task.to_owned(),
        state: AgentTaskState::Completed,
        answer: "done".to_owned(),
    };
    w.agent.set_firings(
        "plain",
        vec![firing(7, "t7"), firing(9, "t9"), firing(11, "t11")],
    );
    assert_eq!(
        on.import_agent_firings(t0 - hour, 100).await,
        2,
        "07:00 and 11:00, not 09:00"
    );
    assert_eq!(pauses(&w), (0, 0));
}

/// Somebody who may use the switch and is no administrator.
fn moderator(name: &str) -> Principal {
    Principal {
        roles: [Role::new("moderator")].into(),
        ..Principal::of(UserId::new(name))
    }
}

#[tokio::test]
async fn person_block_gives_the_switch_and_nothing_else_of_admin() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let mod_a = moderator("a@example.com");
    on.block_person(&mod_a, "alice@example.com", "mining")
        .await
        .unwrap();
    blocked(&start(&on, &alice()).await.unwrap_err());
    assert_eq!(on.list_blocks(&mod_a).await.unwrap().len(), 1);
    on.unblock_person(&mod_a, "alice@example.com", "reviewed")
        .await
        .unwrap();
    assert!(start(&on, &alice()).await.is_ok());
    assert!(!on.access(&mod_a).has(Permission::Admin));
}

#[tokio::test]
async fn a_blocked_moderator_cannot_use_the_switch_and_an_operator_still_can() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let (mod_a, mod_b) = (moderator("a@example.com"), moderator("b@example.com"));
    on.block_person(&mod_a, "b@example.com", "misuse")
        .await
        .unwrap();
    blocked(
        &on.unblock_person(&mod_b, "b@example.com", "me again")
            .await
            .unwrap_err(),
    );
    blocked(
        &on.block_person(&mod_b, "a@example.com", "revenge")
            .await
            .unwrap_err(),
    );
    blocked(&on.list_blocks(&mod_b).await.unwrap_err());
    // nor read the runs a safety check stopped
    blocked(&on.list_safety_stops(&mod_b).await.unwrap_err());
    // an operator who is named is not stopped, and lifts what stands
    on.block_person(&mod_a, "operator@example.com", "a try")
        .await
        .unwrap();
    on.unblock_person(&operator(), "b@example.com", "reviewed")
        .await
        .unwrap();
    assert!(on.list_blocks(&mod_b).await.is_ok());
    assert!(on.list_safety_stops(&mod_b).await.is_ok());
}

/// The service that staff use holds no role: it blocks and lifts, the record names the staff member, and a repeat
/// is a success that changed nothing.
#[tokio::test]
async fn a_service_blocks_and_lifts_for_a_staff_member_and_may_ask_again() {
    let w = World::new();
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    let person = member("sub-ana");
    let account = orch_core::AccountId::of_user(&person.user).unwrap();
    let staff = UserId::new("sub-staff");
    let Creation::Created { thread, .. } = start(&on, &person).await.unwrap() else {
        panic!("created");
    };
    for changed in [true, false] {
        assert_eq!(
            on.block_person_for_service(&staff, &account, "mining")
                .await
                .unwrap(),
            changed
        );
    }
    assert!(stop_rows(&w, thread.id).await >= 1, "the job is stopped");
    blocked(&start(&on, &person).await.unwrap_err());
    let rows = store.list().await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].blocked_by, staff);
    for changed in [true, false] {
        assert_eq!(
            on.unblock_person_for_service(&staff, &account, "reviewed")
                .await
                .unwrap(),
            changed
        );
    }
    assert_eq!(
        store.list().await.unwrap()[0].lifted.as_ref().unwrap().by,
        staff
    );
    start(&on, &person).await.unwrap();
}

#[tokio::test]
async fn a_service_is_refused_without_the_switch_a_reason_or_somebody_else_to_block() {
    let w = World::new();
    let ana = UserId::new("sub-ana");
    let account = orch_core::AccountId::of_user(&ana).unwrap();
    let staff = UserId::new("sub-staff");
    let off = app(&w, None);
    for refused in [
        off.block_person_for_service(&staff, &account, "x").await,
        off.unblock_person_for_service(&staff, &account, "x").await,
    ] {
        assert!(matches!(
            refused.unwrap_err(),
            AppError::Block(BlockRefusal::Disabled)
        ));
    }
    let store = MemoryPersonBlocks::new();
    let on = app(&w, Some(&store));
    for (by, reason) in [(&staff, " "), (&ana, "mine")] {
        assert!(matches!(
            on.block_person_for_service(by, &account, reason)
                .await
                .unwrap_err(),
            AppError::Invalid(_)
        ));
    }
    assert!(store.list().await.unwrap().is_empty());
}
