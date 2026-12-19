//! `TeamBindingStore` on `PgStore` against a real Postgres (ADR 0074, slice T1d): the conformance
//! suite, and the ten team event kinds the migration `0053` lets the log hold.
//!
//! **This suite cannot skip.** The other Postgres tests print "skipped" when `ORCH_TEST_DATABASE_URL`
//! is unset; this one is the evidence that the unique index keeps two members of a thread from one
//! context, so a run without a database **fails** instead of passing with nothing done.
//! `the_suite_ran_every_case_and_skipped_none` adds a positive count.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_core::{
    Actor, AgentId, EventBody, EventKind, HandoffDecision, Member, MemberName, TeamEvent, ThreadId,
    ThreadState, TurnOutcome, UserId,
};
use orch_ports::{BindingUpdate, Commit, NewEvent, NewThreadRecord, ThreadStore};
use orch_store_postgres::PgStore;
use support::TestDb;
use uuid::Uuid;

/// The number of cases of `orch_ports::team_binding_store_conformance!`: asserted below, so that a
/// case added to the macro without one here is caught.
const CASES: usize = 12;

/// The store of this test, or a failure: this suite has no "skipped" branch.
async fn store() -> PgStore {
    let db = TestDb::new().await.expect(
        "ORCH_TEST_DATABASE_URL is unset: the team binding conformance suite cannot skip, so it \
         fails here instead of passing with nothing done",
    );
    db.store().await
}

macro_rules! case {
    ($name:ident) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
        async fn $name() {
            orch_ports::testkit::team_bindings::$name(store().await).await;
        }
    };
}

case!(a_bound_member_is_read_back_and_listed_by_name);
case!(a_thread_that_does_not_exist_takes_no_binding);
case!(binding_again_is_the_binding_it_has_and_a_member_keeps_its_agent);
case!(the_context_is_adopted_once);
case!(an_update_sets_what_it_names_and_leaves_the_rest);
case!(updating_a_member_that_is_not_bound_is_not_found);
case!(two_members_of_a_thread_never_share_a_context);
case!(unbinding_frees_the_name_and_the_context);
case!(the_bindings_of_one_thread_are_not_the_bindings_of_another);
case!(erasing_a_thread_erases_its_bindings);
case!(concurrent_adoptions_of_one_context_have_one_winner);
case!(concurrent_binds_of_one_member_make_one_binding);

/// Every case of the suite ran: the count is positive, and it is every case.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_suite_ran_every_case_and_skipped_none() {
    let mut ran = 0usize;
    macro_rules! run {
        ($name:ident) => {{
            eprintln!("team binding case {}:", stringify!($name));
            orch_ports::testkit::team_bindings::$name(store().await).await;
            ran += 1;
        }};
    }
    run!(a_bound_member_is_read_back_and_listed_by_name);
    run!(a_thread_that_does_not_exist_takes_no_binding);
    run!(binding_again_is_the_binding_it_has_and_a_member_keeps_its_agent);
    run!(the_context_is_adopted_once);
    run!(an_update_sets_what_it_names_and_leaves_the_rest);
    run!(updating_a_member_that_is_not_bound_is_not_found);
    run!(two_members_of_a_thread_never_share_a_context);
    run!(unbinding_frees_the_name_and_the_context);
    run!(the_bindings_of_one_thread_are_not_the_bindings_of_another);
    run!(erasing_a_thread_erases_its_bindings);
    run!(concurrent_adoptions_of_one_context_have_one_winner);
    run!(concurrent_binds_of_one_member_make_one_binding);
    assert!(ran > 0, "the suite ran no case at all");
    assert_eq!(ran, CASES, "the suite ran {ran} of {CASES} cases");
}

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(raw, AgentId::new("coder"), format!("the {raw}")).unwrap()
}

fn the_ten_events() -> Vec<TeamEvent> {
    vec![
        TeamEvent::Formed {
            lead: name("lead"),
            members: vec![member("lead"), member("a")],
        },
        TeamEvent::MemberAdded {
            member: member("b"),
        },
        TeamEvent::MemberRemoved { name: name("b") },
        TeamEvent::TurnStarted { member: name("a") },
        TeamEvent::TurnFinished {
            member: name("a"),
            outcome: TurnOutcome::Completed,
        },
        TeamEvent::HandoffProposed {
            from: name("lead"),
            to: vec![name("a")],
        },
        TeamEvent::HandoffDecided {
            decision: HandoffDecision::Edit { note: "x".into() },
        },
        TeamEvent::FanIn {
            member: name("lead"),
        },
        TeamEvent::Capped {
            refused: vec![name("a")],
        },
        TeamEvent::Checkpoint {
            member: name("a"),
            reason: "paused".into(),
        },
    ]
}

/// The log holds the ten kinds, reads each back as the core wrote it, and a replay of what it read is
/// the ledger that wrote it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_log_holds_the_ten_team_kinds_and_a_replay_of_it_is_the_ledger() {
    let store = store().await;
    let owner = UserId::new("alice@example.test");
    let thread = ThreadId(Uuid::now_v7());
    let now = "2026-01-01T00:00:00Z".parse().unwrap();
    let events: Vec<NewEvent> = the_ten_events()
        .into_iter()
        .map(|e| NewEvent {
            at: now,
            actor: Actor::system(),
            body: e.into_body(),
            idempotency_key: None,
        })
        .collect();
    let commit = Commit {
        new_state: ThreadState::Queued,
        job: None,
        events,
        outbox: Vec::new(),
        binding: Some(BindingUpdate::default()),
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
    };
    store
        .create_thread(
            NewThreadRecord {
                id: thread,
                owner,
                title: "a team".into(),
                description: None,
                target: orch_core::AgentTarget {
                    agent_id: AgentId::new("lead-agent"),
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
            commit,
        )
        .await
        .unwrap();
    let read = store.list_events(thread, 0, 100).await.unwrap();
    let kinds: Vec<EventKind> = read.iter().map(orch_core::Event::kind).collect();
    assert_eq!(
        kinds,
        [
            EventKind::TeamFormed,
            EventKind::TeamMemberAdded,
            EventKind::TeamMemberRemoved,
            EventKind::TurnStarted,
            EventKind::TurnFinished,
            EventKind::HandoffProposed,
            EventKind::HandoffDecided,
            EventKind::FanIn,
            EventKind::TeamCapped,
            EventKind::TeamCheckpoint,
        ]
    );
    let back: Vec<TeamEvent> = read
        .iter()
        .map(|e| TeamEvent::from_body(&e.body).unwrap())
        .collect();
    assert_eq!(back, the_ten_events());
    let replayed = orch_core::TeamLedger::replay_log(&read).unwrap();
    let live = orch_core::TeamLedger::replay(&the_ten_events()).unwrap();
    assert_eq!(replayed, live);
    assert!(matches!(read[0].body, EventBody::TeamFormed(_)));
}
