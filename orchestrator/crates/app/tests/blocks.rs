//! The kill switch (issue #295): off, it changes nothing; on, a person with a standing block is refused before
//! a thread, a message or a fork is written and no agent is called; only an operator switches it, with a reason
//! that is recorded; a lift lets the person back; a block does not stop a run already working; a store that
//! fails refuses; an operator is never stopped; erasing an account deletes the person's blocks.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orch_app::{
    AccountEraseSettings, AgentScope, AppConfig, AppError, BlockRefusal, Creation, ForkAt,
    ForkRequest, Inbound, KillSwitchSettings, NewThread, Permission, Policy, Requester, RoleGrant,
};
use orch_core::{Classify, ErrorClass, ThreadId, UserId};
use orch_ports::memory::{Call, MemoryPersonBlocks};
use orch_ports::{PersonBlocks as _, Principal, Role, ThreadListing};
use support::*;
use uuid::Uuid;

fn grant(extra: &[Permission]) -> RoleGrant {
    RoleGrant {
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
async fn a_lift_lets_the_person_back_and_a_block_does_not_stop_a_run_in_flight() {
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
                permission: Permission::Admin,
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
