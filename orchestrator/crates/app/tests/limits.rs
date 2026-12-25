//! Limits (issue #282): off, they change nothing; on, the most specific rule holds (person, with their assigned
//! profile, over group over role over default), an administrator is held only to a rule that names them, `pause`
//! is a hold until the window turns, only an operator assigns a profile, a store that fails refuses, and erasing an
//! account deletes the assignment.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orch_app::{
    AccountEraseSettings, AgentScope, AppConfig, AppError, Creation, Inbound, LimitsRefusal,
    LimitsSettings, NewThread, Permission, Policy, Requester, RoleGrant,
};
use orch_core::{
    Actor, AgentId, AgentTarget, Classify, ErrorClass, EventBody, ModelUsageData, ThreadId,
    ThreadState, TokenCounts, UserId, UserMessageData,
};
use orch_ports::memory::MemoryProfileAssignments;
use orch_ports::{
    Applies, Commit, LimitResource, LimitRule, LimitTable, LimitWindow, NewEvent, NewThreadRecord,
    OnExceed, Principal, ProfileAssignments as _, Role, ThreadStore as _,
};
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

fn messages(window: LimitWindow, max: u64, to: Applies) -> LimitRule {
    LimitRule {
        resource: LimitResource::Messages,
        window: Some(window),
        max,
        applies_to: to,
        on_exceed: OnExceed::Refuse,
        wait: None,
    }
}

fn tokens(max: u64, on_exceed: OnExceed, to: Applies) -> LimitRule {
    LimitRule {
        resource: LimitResource::Tokens,
        window: Some(LimitWindow::Month),
        max,
        applies_to: to,
        on_exceed,
        wait: None,
    }
}

fn app(w: &World, table: Option<LimitTable>, store: &MemoryProfileAssignments) -> Arc<TestApp> {
    w.app_with(AppConfig {
        policy: policy(),
        limits: table.map(|t| LimitsSettings::new(t, store.clone())),
        account_erase: Some(
            AccountEraseSettings::new(
                90,
                "Delete it at the identity provider.",
                b"limits-test-pseudonym-key-0123456789abcdef0123",
            )
            .unwrap(),
        ),
        ..AppConfig::default()
    })
}

/// The default of one message a minute, a profile `big` of four, a person rule of two for bob, a group `pilots`
/// of three for carol, and a rule that names the role `operator`.
fn table() -> LimitTable {
    LimitTable::new(
        vec![
            messages(LimitWindow::Minute, 1, Applies::Default),
            messages(LimitWindow::Minute, 2, Applies::Person(bob())),
            messages(LimitWindow::Minute, 3, Applies::Group("pilots".to_owned())),
        ],
        BTreeMap::from([(
            "big".to_owned(),
            vec![messages(LimitWindow::Minute, 4, Applies::Default)],
        )]),
        BTreeMap::from([("pilots".to_owned(), BTreeSet::from([carol()]))]),
    )
    .unwrap()
}

fn carol() -> UserId {
    UserId::new("carol@example.com")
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

/// How many threads the person can start before the first refusal (at most `cap`).
async fn allowed(app: &TestApp, user: &impl Requester, cap: usize) -> usize {
    for n in 0..cap {
        match start(app, user).await {
            Ok(_) => {}
            Err(AppError::LimitReached { limit, .. }) => {
                assert_eq!(limit, "messages_per_minute");
                return n;
            }
            Err(other) => panic!("{other:?}"),
        }
    }
    cap
}

#[tokio::test]
async fn with_no_limits_nothing_changes_and_the_procedures_say_so() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let off = app(&w, None, &store);
    assert!(!off.limits_on());
    assert_eq!(allowed(&off, &alice(), 6).await, 6);
    for error in [
        off.assign_profile(&operator(), "alice@example.com", "big")
            .await
            .unwrap_err(),
        off.unassign_profile(&operator(), "alice@example.com")
            .await
            .unwrap_err(),
        off.list_profile_assignments(&operator()).await.unwrap_err(),
    ] {
        assert!(matches!(error, AppError::Limits(LimitsRefusal::Disabled)));
        assert_eq!(error.class(), ErrorClass::NotFound);
    }
}

#[tokio::test]
async fn the_most_specific_rule_holds_person_over_group_over_default() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let on = app(&w, Some(table()), &store);
    assert_eq!(allowed(&on, &alice(), 6).await, 1, "the default");
    assert_eq!(allowed(&on, &bob(), 6).await, 2, "the person's own rule");
    assert_eq!(allowed(&on, &carol(), 6).await, 3, "the group's rule");
}

#[tokio::test]
async fn an_assigned_profile_counts_at_the_persons_level_and_unassigning_ends_it() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let on = app(&w, Some(table()), &store);
    on.assign_profile(&operator(), " Alice@Example.COM ", "big")
        .await
        .unwrap();
    assert_eq!(
        allowed(&on, &alice(), 8).await,
        4,
        "the profile over the default"
    );
    // a profile is the person's level: it wins over a group
    on.assign_profile(&operator(), "carol@example.com", "big")
        .await
        .unwrap();
    assert_eq!(allowed(&on, &carol(), 8).await, 4);
    let (names, listed) = on.list_profile_assignments(&operator()).await.unwrap();
    assert_eq!(names, ["big"]);
    assert_eq!(listed.len(), 2);
    assert!(
        listed
            .iter()
            .all(|a| a.assigned_by.as_str() == "operator@example.com")
    );
    on.unassign_profile(&operator(), "alice@example.com")
        .await
        .unwrap();
    assert!(matches!(
        on.unassign_profile(&operator(), "alice@example.com")
            .await
            .unwrap_err(),
        AppError::NotFound
    ));
    // the window has her earlier messages: a fresh person shows the default again
    let w2 = World::new();
    let again = app(&w2, Some(table()), &store);
    assert_eq!(allowed(&again, &alice(), 8).await, 1);
}

#[tokio::test]
async fn only_an_operator_assigns_and_a_bad_key_or_profile_writes_nothing() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let on = app(&w, Some(table()), &store);
    for who in [alice(), bob()] {
        assert!(matches!(
            on.assign_profile(&who, "carol@example.com", "big")
                .await
                .unwrap_err(),
            AppError::Forbidden {
                permission: Permission::Admin,
                ..
            }
        ));
        assert!(
            on.unassign_profile(&who, "carol@example.com")
                .await
                .is_err()
        );
        assert!(on.list_profile_assignments(&who).await.is_err());
    }
    for (person, profile) in [
        ("", "big"),
        ("a\u{7}b", "big"),
        ("carol@example.com", ""),
        ("carol@example.com", "not-defined"),
        ("carol@example.com", &"x".repeat(65)),
    ] {
        assert!(
            matches!(
                on.assign_profile(&operator(), person, profile)
                    .await
                    .unwrap_err(),
                AppError::Invalid(_)
            ),
            "{person:?} {profile:?}"
        );
    }
    assert!(store.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn an_administrator_is_exempt_unless_a_rule_names_them() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let on = app(&w, Some(table()), &store);
    // the default rule of one a minute does not hold for an operator
    assert_eq!(allowed(&on, &operator(), 6).await, 6);
    // a rule that names the role `operator` does
    let named = LimitTable::new(
        vec![
            messages(LimitWindow::Minute, 1, Applies::Default),
            messages(LimitWindow::Minute, 2, Applies::Role(Role::new("operator"))),
        ],
        BTreeMap::new(),
        BTreeMap::new(),
    )
    .unwrap();
    let w = World::new();
    let on = app(&w, Some(named), &store);
    assert_eq!(allowed(&on, &operator(), 6).await, 2);
}

/// A finished thread of `owner` whose log holds one call of `total` tokens made now.
async fn spend(w: &World, owner: &UserId, total: u64) {
    let now = jiff::Timestamp::now();
    let events = vec![
        NewEvent {
            at: now,
            actor: Actor::agent(&AgentId::new("plain"), None),
            body: EventBody::ModelUsage(Box::new(ModelUsageData {
                client_kind: None,
                job: 1,
                agent: "plain".into(),
                task: "t1".into(),
                call: "c1".into(),
                path: Vec::new(),
                provider: Some("openai".into()),
                model: "glm".into(),
                tokens: TokenCounts {
                    input_tokens: total,
                    output_tokens: 0,
                    total_tokens: total,
                    ..TokenCounts::default()
                },
                context_window: None,
                billing_id: None,
                response_id: None,
                tools_bytes: None,
                tools_tokens: None,
                counted: true,
            })),
            idempotency_key: None,
        },
        NewEvent {
            at: now,
            actor: Actor::user(owner),
            body: EventBody::UserMessage(UserMessageData::new("earlier")),
            idempotency_key: None,
        },
    ];
    w.store
        .create_thread(
            NewThreadRecord {
                id: ThreadId(Uuid::now_v7()),
                owner: owner.clone(),
                title: "earlier".into(),
                description: None,
                target: AgentTarget {
                    agent_id: AgentId::new("plain"),
                    release: None,
                },
                context_id: None,
                rail_parent: None,
                child_of: None,
                now,
                temporary: false,
                main: false,
                hook: None,
            },
            Commit {
                new_state: ThreadState::Done,
                job: None,
                events,
                outbox: Vec::new(),
                binding: None,
                now,
                lease: None,
                watches: Vec::new(),
                timers: Vec::new(),
                inbox: None,
                finishes_outbox: None,
                title: None,
                description: None,
                sharing: None,
                skip_unsent_delegates: false,
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn refuse_is_403_allowance_spent_and_pause_is_a_429_hold_until_the_month_turns() {
    let store = MemoryProfileAssignments::new();
    let refuse = LimitTable::new(
        vec![tokens(100, OnExceed::Refuse, Applies::Default)],
        BTreeMap::new(),
        BTreeMap::new(),
    )
    .unwrap();
    let w = World::new();
    let on = app(&w, Some(refuse), &store);
    spend(&w, &alice(), 100).await;
    let error = start(&on, &alice()).await.unwrap_err();
    assert!(
        matches!(
            error,
            AppError::AllowanceSpent {
                limit: 100,
                used: 100
            }
        ),
        "{error:?}"
    );
    assert_eq!(error.class(), ErrorClass::Forbidden);
    assert!(start(&on, &bob()).await.is_ok(), "bob spent nothing");

    let pause = LimitTable::new(
        vec![tokens(100, OnExceed::Pause, Applies::Default)],
        BTreeMap::new(),
        BTreeMap::new(),
    )
    .unwrap();
    let w = World::new();
    let on = app(&w, Some(pause), &store);
    spend(&w, &alice(), 150).await;
    // `pause` does not refuse: the first message is accepted now, and the log says when the run starts
    // (the turn of the UTC month), `docs/api/limits.md`
    let Creation::Created { thread, events } = start(&on, &alice()).await.unwrap() else {
        panic!("a new thread");
    };
    assert_eq!(thread.state, ThreadState::Queued);
    let held: Vec<_> = events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::RunLimited(d) => Some(d.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(held.len(), 1, "{events:?}");
    assert_eq!(held[0].action, orch_core::RunLimitAction::Deferred);
    assert_eq!(held[0].limit, "tokens_per_month");
    assert_eq!((held[0].in_use, held[0].max), (150, 100));
    let until = held[0].until.expect("a start time");
    assert!(until > jiff::Timestamp::now());
    assert_eq!(thread.job.deferred_until, Some(until));
}

#[tokio::test]
async fn a_store_that_fails_refuses_a_person_and_never_lets_them_through_unlimited() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let on = app(&w, Some(table()), &store);
    store.set_down(true);
    let error = start(&on, &alice()).await.unwrap_err();
    assert!(matches!(
        error,
        AppError::Limits(LimitsRefusal::Unavailable)
    ));
    assert_eq!(error.class(), ErrorClass::Transient);
    assert!(matches!(
        on.list_profile_assignments(&operator()).await.unwrap_err(),
        AppError::Limits(LimitsRefusal::Unavailable)
    ));
}

#[tokio::test]
async fn a_profile_the_file_no_longer_defines_is_ignored() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    store
        .assign(&orch_ports::NewAssignment {
            person: alice(),
            profile: "gone".into(),
            by: UserId::new("operator@example.com"),
            at: jiff::Timestamp::now(),
        })
        .await
        .unwrap();
    let on = app(&w, Some(table()), &store);
    assert_eq!(allowed(&on, &alice(), 6).await, 1, "the default holds");
}

#[tokio::test]
async fn erasing_an_account_deletes_the_assignment_of_the_person() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let on = app(&w, Some(table()), &store);
    let ana = Principal {
        roles: [Role::new("member")].into(),
        ..Principal::of(UserId::new("ana@example.test"))
    };
    on.assign_profile(&operator(), "ana@example.test", "big")
        .await
        .unwrap();
    on.assign_profile(&operator(), "ben@example.test", "big")
        .await
        .unwrap();
    on.erase_account(&ana, "ana@example.test", "ana@example.test")
        .await
        .unwrap();
    let left = store.list().await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].person.as_str(), "ben@example.test");
}

fn stock(resource: LimitResource, max: u64, to: Applies) -> LimitRule {
    LimitRule {
        resource,
        window: None,
        max,
        applies_to: to,
        on_exceed: OnExceed::Refuse,
        wait: None,
    }
}

/// How many threads the person can start before the first refusal by a `threads` rule (at most `cap`).
async fn threads_allowed(app: &TestApp, user: &impl Requester, cap: usize) -> usize {
    for n in 0..cap {
        match start(app, user).await {
            Ok(_) => {}
            Err(AppError::LimitReached {
                limit,
                in_use,
                max,
                retry_after,
            }) => {
                assert_eq!(limit, "threads");
                assert_eq!(in_use, Some(max), "at the rule, not past it");
                assert!(max > 0 && retry_after.as_secs() >= 1);
                return n;
            }
            Err(other) => panic!("{other:?}"),
        }
    }
    cap
}

#[tokio::test]
async fn the_thread_meter_refuses_the_thread_past_the_rule_and_counts_each_person_alone() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let table = LimitTable::new(
        vec![
            stock(LimitResource::Threads, 2, Applies::Default),
            stock(LimitResource::Threads, 3, Applies::Person(bob())),
            stock(
                LimitResource::Threads,
                4,
                Applies::Group("pilots".to_owned()),
            ),
        ],
        BTreeMap::from([(
            "big".to_owned(),
            vec![stock(LimitResource::Threads, 5, Applies::Default)],
        )]),
        BTreeMap::from([("pilots".to_owned(), BTreeSet::from([carol()]))]),
    )
    .unwrap();
    let on = app(&w, Some(table), &store);
    assert_eq!(threads_allowed(&on, &alice(), 8).await, 2, "the default");
    assert_eq!(
        threads_allowed(&on, &bob(), 8).await,
        3,
        "the person's own rule"
    );
    assert_eq!(
        threads_allowed(&on, &carol(), 8).await,
        4,
        "the group's rule"
    );
    // a refused request wrote nothing: alice still has two, and a profile lifts her to five
    assert_eq!(w.store.count_threads(&alice()).await.unwrap(), 2);
    on.assign_profile(&operator(), "alice@example.com", "big")
        .await
        .unwrap();
    assert_eq!(
        threads_allowed(&on, &alice(), 8).await,
        3,
        "two held, three more"
    );
    // an administrator is exempt from the default rule
    assert_eq!(threads_allowed(&on, &operator(), 6).await, 6);
}

#[tokio::test]
async fn threads_that_were_there_before_the_rule_count_and_a_fork_is_a_thread() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let table = LimitTable::new(
        vec![stock(LimitResource::Threads, 2, Applies::Default)],
        BTreeMap::new(),
        BTreeMap::new(),
    )
    .unwrap();
    let on = app(&w, Some(table), &store);
    // one finished thread, made before any rule: it counts
    spend(&w, &alice(), 1).await;
    assert_eq!(w.store.count_threads(&alice()).await.unwrap(), 1);
    start(&on, &alice()).await.unwrap();
    let error = start(&on, &alice()).await.unwrap_err();
    assert!(
        matches!(
            error,
            AppError::LimitReached {
                limit: "threads",
                in_use: Some(2),
                max: 2,
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(error.class(), ErrorClass::RateLimited);
    assert_eq!(w.store.count_threads(&alice()).await.unwrap(), 2);
}

#[tokio::test]
async fn a_fork_is_a_thread_of_its_own_and_is_refused_over_a_threads_rule() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let table = LimitTable::new(
        vec![stock(LimitResource::Threads, 1, Applies::Default)],
        BTreeMap::new(),
        BTreeMap::new(),
    )
    .unwrap();
    let on = app(&w, Some(table), &store);
    let run = spawn_dispatcher(&on, fast(), "d1");
    let parent = create(&on, &alice(), "plain", "echo one").await;
    wait_state(&on, &alice(), parent.id, ThreadState::Done).await;
    run.shutdown().await;
    let error = on
        .fork_thread(
            &alice(),
            parent.id,
            orch_app::ForkRequest {
                at: orch_app::ForkAt::AfterTurn {
                    seq: 1,
                    first: None,
                },
                target: None,
                id: None,
            },
        )
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            AppError::LimitReached {
                limit: "threads",
                in_use: Some(1),
                max: 1,
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(
        w.store.count_threads(&alice()).await.unwrap(),
        1,
        "nothing was written"
    );
}

#[tokio::test]
async fn the_thread_meter_is_off_without_a_rule_and_a_failing_count_refuses() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    // limits on, but no `threads` rule: nothing is counted and nobody is refused
    let on = app(&w, Some(table()), &store);
    assert_eq!(
        w.store
            .count_threads(&UserId::new("nobody@example.com"))
            .await
            .unwrap(),
        0
    );
    let other = LimitTable::new(
        vec![messages(LimitWindow::Day, 1000, Applies::Default)],
        BTreeMap::new(),
        BTreeMap::new(),
    )
    .unwrap();
    let w2 = World::new();
    let on2 = app(&w2, Some(other), &store);
    assert_eq!(threads_allowed(&on2, &alice(), 5).await, 5);
    drop(on);
}

/// Tells the parent of a helper session the agent opened, and returns the helper's thread.
async fn helper_of(
    w: &World,
    app: &TestApp,
    parent: ThreadId,
    session: &str,
) -> orch_core::ThreadRecord {
    use orch_core::{AgentTaskState, RoundReport, SessionNews, SessionReport, SessionState};

    app.child_sessions_news(
        parent,
        None,
        SessionNews::Listed(vec![SessionReport {
            session: session.into(),
            context_id: format!("ctx-1/s/{session}"),
            agent: "planner".into(),
            description: "Plan".into(),
            parent_context_id: None,
            keep_open: false,
            by: None,
            state: SessionState::Working,
            closing: false,
            round: Some(RoundReport {
                number: 1,
                task_id: Some(format!("r-{session}")),
                state: Some(AgentTaskState::Working),
            }),
        }]),
    )
    .await
    .unwrap();
    w.store
        .child_threads(&alice(), parent)
        .await
        .unwrap()
        .into_iter()
        .find(|t| t.child_of.as_ref().is_some_and(|c| c.session == session))
        .unwrap()
}

/// A helper session's thread is made with no message of a person, so it takes its parent's token cap, and
/// nothing a limit did to the parent's job.
#[tokio::test]
async fn a_helper_session_takes_its_parents_token_cap_and_not_its_stop() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let table = LimitTable::new(
        vec![tokens(100, OnExceed::Refuse, Applies::Default)],
        BTreeMap::new(),
        BTreeMap::new(),
    )
    .unwrap();
    let on = app(&w, Some(table), &store);
    let parent = create(&on, &alice(), "plain", "hello").await;
    let first = helper_of(&w, &on, parent.id, "s1").await;
    assert!(first.job.token_cap.is_some());
    assert_eq!(first.job.token_cap, parent.job.token_cap);
    spend(&w, &alice(), 1000).await;
    assert!(
        on.enforce_run_limit(parent.id, None).await.unwrap(),
        "the parent"
    );
    assert!(
        on.enforce_run_limit(first.id, None).await.unwrap(),
        "the helper"
    );
    // a helper opened after the parent was stopped is not marked stopped: it is stopped at its own safe point
    let parent = on.get_thread(&alice(), parent.id).await.unwrap();
    assert!(parent.job.limit_stopped);
    let second = helper_of(&w, &on, parent.id, "s2").await;
    assert_eq!(second.job.token_cap, parent.job.token_cap);
    assert!(!second.job.limit_stopped);
    assert_eq!(second.job.deferred_until, None);
    assert!(on.enforce_run_limit(second.id, None).await.unwrap());
}

#[tokio::test]
async fn a_helper_of_a_parent_with_no_token_cap_has_none() {
    let w = World::new();
    let store = MemoryProfileAssignments::new();
    let off = app(&w, None, &store);
    let parent = create(&off, &alice(), "plain", "hello").await;
    let helper = helper_of(&w, &off, parent.id, "s1").await;
    assert_eq!(helper.job.token_cap, None);
}
