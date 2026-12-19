//! `TeamBindingStore` conformance cases: what the team's dispatcher relies on from any store of
//! the A2A binding of each member of a team thread (ADR 0074, slice T1d), stated once and run
//! against the in-memory store, the Postgres store and the SQLite store.
//!
//! An implementation supplies a fresh store (`async fn() -> Option<S>`; `None` skips the suite) that
//! is also a [`ThreadStore`], because a binding belongs to a thread. Each case makes threads and an
//! owner of its own, so a store shared by the cases of one run is never confused, and gives up
//! after 60 seconds.
//!
//! What is deliberately not asserted: the wording of an error, and how a row is kept.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use orch_core::{
    Actor, AgentId, AgentTarget, AgentTaskState, EventBody, MemberName, ThreadId, ThreadState,
    UserId, UserMessageData,
};
use uuid::Uuid;

use crate::{
    BindingUpdate, CONTEXT_TAKEN, Commit, MEMBER_AGENT_CHANGED, NewEvent, NewThreadRecord,
    StoreError, TeamBindingStore, ThreadStore,
};

const CASE_TIMEOUT: Duration = Duration::from_secs(60);

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_700_000_000 + second).expect("a time")
}

fn owner() -> UserId {
    UserId::new(&format!("{}@conformance.test", Uuid::now_v7()))
}

fn member(name: &str) -> MemberName {
    MemberName::new(name).expect("a member name")
}

fn agent(name: &str) -> AgentId {
    AgentId::new(name)
}

fn context(text: &str) -> BindingUpdate {
    BindingUpdate {
        context_id: Some(text.to_owned()),
        ..BindingUpdate::default()
    }
}

/// A thread of `owner` that exists, with a first message.
async fn thread<S: ThreadStore>(store: &S, owner: &UserId) -> ThreadId {
    let id = ThreadId(Uuid::now_v7());
    let first = Commit {
        new_state: ThreadState::Queued,
        job: None,
        events: vec![NewEvent {
            at: at(0),
            actor: Actor::user(owner),
            body: EventBody::UserMessage(UserMessageData::new("hi")),
            idempotency_key: None,
        }],
        outbox: Vec::new(),
        binding: None,
        now: at(0),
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
                id,
                owner: owner.clone(),
                title: "a team".to_owned(),
                description: None,
                target: AgentTarget {
                    agent_id: agent("lead-agent"),
                    release: None,
                },
                context_id: None,
                rail_parent: None,
                child_of: None,
                now: at(0),
                temporary: false,
                main: false,
                hook: None,
            },
            first,
        )
        .await
        .expect("a thread");
    id
}

fn refused(result: &Result<impl std::fmt::Debug, StoreError>, why: &str) {
    match result {
        Err(StoreError::Refused(got)) => assert_eq!(*got, why),
        other => panic!("expected the refusal {why}, got {other:?}"),
    }
}

pub async fn a_bound_member_is_read_back_and_listed_by_name<S: ThreadStore + TeamBindingStore>(
    store: S,
) {
    within(async {
        let t = thread(&store, &owner()).await;
        let made = store
            .bind_member(t, &member("reviewer"), &agent("reviewer-agent"), at(1))
            .await
            .unwrap();
        assert_eq!(made.thread_id, t);
        assert_eq!(made.member, member("reviewer"));
        assert_eq!(made.agent_id, agent("reviewer-agent"));
        assert_eq!(made.context_id, None, "the agent has not assigned one yet");
        assert_eq!(
            (made.task_id, made.task_state, made.revision),
            (None, None, None)
        );
        assert_eq!(made.updated_at, at(1));
        let got = store
            .get_member_binding(t, &member("reviewer"))
            .await
            .unwrap();
        assert_eq!(
            got.as_ref().map(|b| &b.agent_id),
            Some(&agent("reviewer-agent"))
        );
        assert_eq!(got.unwrap().updated_at, at(1));

        store
            .bind_member(t, &member("coder_b"), &agent("coder"), at(2))
            .await
            .unwrap();
        store
            .bind_member(t, &member("coder_a"), &agent("coder"), at(3))
            .await
            .unwrap();
        let names: Vec<String> = store
            .list_member_bindings(t)
            .await
            .unwrap()
            .into_iter()
            .map(|b| b.member.to_string())
            .collect();
        assert_eq!(names, ["coder_a", "coder_b", "reviewer"]);
        assert!(
            store
                .get_member_binding(t, &member("nobody"))
                .await
                .unwrap()
                .is_none()
        );
    })
    .await;
}

pub async fn a_thread_that_does_not_exist_takes_no_binding<S: ThreadStore + TeamBindingStore>(
    store: S,
) {
    within(async {
        let gone = ThreadId(Uuid::now_v7());
        let bound = store
            .bind_member(gone, &member("a"), &agent("coder"), at(1))
            .await;
        assert!(matches!(bound, Err(StoreError::NotFound)), "{bound:?}");
        assert!(store.list_member_bindings(gone).await.unwrap().is_empty());
        assert!(
            store
                .get_member_binding(gone, &member("a"))
                .await
                .unwrap()
                .is_none()
        );
        let updated = store
            .update_member_binding(gone, &member("a"), &context("ctx"), at(2))
            .await;
        assert!(matches!(updated, Err(StoreError::NotFound)), "{updated:?}");
        assert!(!store.unbind_member(gone, &member("a")).await.unwrap());
    })
    .await;
}

pub async fn binding_again_is_the_binding_it_has_and_a_member_keeps_its_agent<
    S: ThreadStore + TeamBindingStore,
>(
    store: S,
) {
    within(async {
        let t = thread(&store, &owner()).await;
        store
            .bind_member(t, &member("a"), &agent("coder"), at(1))
            .await
            .unwrap();
        store
            .update_member_binding(
                t,
                &member("a"),
                &BindingUpdate {
                    context_id: Some("ctx-a".into()),
                    task_id: Some("task-1".into()),
                    ..BindingUpdate::default()
                },
                at(2),
            )
            .await
            .unwrap();
        // the same agent again: what the member has, untouched
        let again = store
            .bind_member(t, &member("a"), &agent("coder"), at(3))
            .await
            .unwrap();
        assert_eq!(again.context_id.as_deref(), Some("ctx-a"));
        assert_eq!(again.task_id.as_deref(), Some("task-1"));
        assert_eq!(again.updated_at, at(2));
        // another agent: refused, and nothing changes
        let other = store
            .bind_member(t, &member("a"), &agent("reviewer"), at(4))
            .await;
        refused(&other, MEMBER_AGENT_CHANGED);
        let kept = store
            .get_member_binding(t, &member("a"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(kept.agent_id, agent("coder"));
        assert_eq!(kept.context_id.as_deref(), Some("ctx-a"));
    })
    .await;
}

pub async fn the_context_is_adopted_once<S: ThreadStore + TeamBindingStore>(store: S) {
    within(async {
        let t = thread(&store, &owner()).await;
        store
            .bind_member(t, &member("a"), &agent("coder"), at(1))
            .await
            .unwrap();
        let first = store
            .update_member_binding(t, &member("a"), &context("first"), at(2))
            .await
            .unwrap();
        assert_eq!(first.context_id.as_deref(), Some("first"));
        // a later, different context never replaces it, and is no error (ADR 0055)
        let later = store
            .update_member_binding(t, &member("a"), &context("second"), at(3))
            .await
            .unwrap();
        assert_eq!(later.context_id.as_deref(), Some("first"));
        let read = store
            .get_member_binding(t, &member("a"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.context_id.as_deref(), Some("first"));
    })
    .await;
}

pub async fn an_update_sets_what_it_names_and_leaves_the_rest<S: ThreadStore + TeamBindingStore>(
    store: S,
) {
    within(async {
        let t = thread(&store, &owner()).await;
        store
            .bind_member(t, &member("a"), &agent("coder"), at(1))
            .await
            .unwrap();
        store
            .update_member_binding(
                t,
                &member("a"),
                &BindingUpdate {
                    context_id: Some("ctx".into()),
                    task_id: Some("task-1".into()),
                    task_state: Some(AgentTaskState::Working),
                    revision: Some("rev-1".into()),
                },
                at(2),
            )
            .await
            .unwrap();
        let after = store
            .update_member_binding(
                t,
                &member("a"),
                &BindingUpdate {
                    task_state: Some(AgentTaskState::Completed),
                    ..BindingUpdate::default()
                },
                at(3),
            )
            .await
            .unwrap();
        assert_eq!(after.context_id.as_deref(), Some("ctx"));
        assert_eq!(after.task_id.as_deref(), Some("task-1"));
        assert_eq!(after.task_state, Some(AgentTaskState::Completed));
        assert_eq!(after.revision.as_deref(), Some("rev-1"));
        assert_eq!(after.updated_at, at(3));
        assert_eq!(
            store
                .get_member_binding(t, &member("a"))
                .await
                .unwrap()
                .unwrap(),
            after
        );
    })
    .await;
}

pub async fn updating_a_member_that_is_not_bound_is_not_found<S: ThreadStore + TeamBindingStore>(
    store: S,
) {
    within(async {
        let t = thread(&store, &owner()).await;
        let result = store
            .update_member_binding(t, &member("a"), &context("ctx"), at(1))
            .await;
        assert!(matches!(result, Err(StoreError::NotFound)), "{result:?}");
        assert!(store.list_member_bindings(t).await.unwrap().is_empty());
    })
    .await;
}

pub async fn two_members_of_a_thread_never_share_a_context<S: ThreadStore + TeamBindingStore>(
    store: S,
) {
    within(async {
        let t = thread(&store, &owner()).await;
        let other = thread(&store, &owner()).await;
        for name in ["a", "b"] {
            store
                .bind_member(t, &member(name), &agent("coder"), at(1))
                .await
                .unwrap();
        }
        store
            .bind_member(other, &member("a"), &agent("coder"), at(1))
            .await
            .unwrap();
        store
            .update_member_binding(t, &member("a"), &context("shared"), at(2))
            .await
            .unwrap();
        // b may not adopt a's context, and nothing of its update is written
        let taken = store
            .update_member_binding(
                t,
                &member("b"),
                &BindingUpdate {
                    context_id: Some("shared".into()),
                    task_id: Some("task-b".into()),
                    ..BindingUpdate::default()
                },
                at(3),
            )
            .await;
        refused(&taken, CONTEXT_TAKEN);
        let b = store
            .get_member_binding(t, &member("b"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!((b.context_id, b.task_id), (None, None));
        // another thread's member may use the same text: contexts are the agent's, per thread
        store
            .update_member_binding(other, &member("a"), &context("shared"), at(4))
            .await
            .unwrap();
        // and a's own context named again is no conflict with itself
        store
            .update_member_binding(t, &member("a"), &context("shared"), at(5))
            .await
            .unwrap();
    })
    .await;
}

pub async fn unbinding_frees_the_name_and_the_context<S: ThreadStore + TeamBindingStore>(store: S) {
    within(async {
        let t = thread(&store, &owner()).await;
        store
            .bind_member(t, &member("a"), &agent("coder"), at(1))
            .await
            .unwrap();
        store
            .bind_member(t, &member("b"), &agent("coder"), at(1))
            .await
            .unwrap();
        store
            .update_member_binding(t, &member("a"), &context("ctx"), at(2))
            .await
            .unwrap();
        assert!(store.unbind_member(t, &member("a")).await.unwrap());
        assert!(!store.unbind_member(t, &member("a")).await.unwrap());
        assert!(
            store
                .get_member_binding(t, &member("a"))
                .await
                .unwrap()
                .is_none()
        );
        // b is untouched, and may now take the context
        store
            .update_member_binding(t, &member("b"), &context("ctx"), at(3))
            .await
            .unwrap();
        // the name is free again, for another agent, with no context of the old binding
        let back = store
            .bind_member(t, &member("a"), &agent("reviewer"), at(4))
            .await
            .unwrap();
        assert_eq!(back.agent_id, agent("reviewer"));
        assert_eq!(back.context_id, None);
    })
    .await;
}

pub async fn the_bindings_of_one_thread_are_not_the_bindings_of_another<
    S: ThreadStore + TeamBindingStore,
>(
    store: S,
) {
    within(async {
        let person = owner();
        let one = thread(&store, &person).await;
        let two = thread(&store, &person).await;
        store
            .bind_member(one, &member("a"), &agent("coder"), at(1))
            .await
            .unwrap();
        assert!(store.list_member_bindings(two).await.unwrap().is_empty());
        assert!(
            store
                .get_member_binding(two, &member("a"))
                .await
                .unwrap()
                .is_none()
        );
        // a member binding is no part of the thread's own binding
        let own = store.get_binding(one).await.unwrap().unwrap();
        assert_eq!(own.agent_id, agent("lead-agent"));
        assert_eq!(own.context_id, None);
    })
    .await;
}

pub async fn erasing_a_thread_erases_its_bindings<S: ThreadStore + TeamBindingStore>(store: S) {
    within(async {
        let person = owner();
        let gone = thread(&store, &person).await;
        let kept = thread(&store, &person).await;
        for t in [gone, kept] {
            store
                .bind_member(t, &member("a"), &agent("coder"), at(1))
                .await
                .unwrap();
            store
                .update_member_binding(t, &member("a"), &context("ctx"), at(2))
                .await
                .unwrap();
        }
        let version = store
            .get_thread(Some(&person), gone)
            .await
            .unwrap()
            .unwrap()
            .version;
        store
            .delete_threads(&person, &[(gone, version)], at(3))
            .await
            .unwrap();
        assert!(store.list_member_bindings(gone).await.unwrap().is_empty());
        assert_eq!(store.list_member_bindings(kept).await.unwrap().len(), 1);
    })
    .await;
}

pub async fn concurrent_adoptions_of_one_context_have_one_winner<
    S: ThreadStore + TeamBindingStore,
>(
    store: S,
) {
    let store = Arc::new(store);
    for _ in 0..5 {
        let t = within(thread(&*store, &owner())).await;
        for name in ["a", "b", "c", "d"] {
            store
                .bind_member(t, &member(name), &agent("coder"), at(1))
                .await
                .unwrap();
        }
        let mut tasks = Vec::new();
        for name in ["a", "b", "c", "d"] {
            let store = Arc::clone(&store);
            tasks.push(tokio::spawn(async move {
                store
                    .update_member_binding(t, &member(name), &context("one"), at(2))
                    .await
            }));
        }
        let mut won = 0;
        for task in tasks {
            match within(task).await.unwrap() {
                Ok(_) => won += 1,
                Err(StoreError::Refused(why)) => assert_eq!(why, CONTEXT_TAKEN),
                Err(other) => panic!("{other:?}"),
            }
        }
        assert_eq!(won, 1, "exactly one member adopts the context");
        let holders = store
            .list_member_bindings(t)
            .await
            .unwrap()
            .into_iter()
            .filter(|b| b.context_id.as_deref() == Some("one"))
            .count();
        assert_eq!(holders, 1);
    }
}

pub async fn concurrent_binds_of_one_member_make_one_binding<S: ThreadStore + TeamBindingStore>(
    store: S,
) {
    let store = Arc::new(store);
    for _ in 0..5 {
        let t = within(thread(&*store, &owner())).await;
        let mut tasks = Vec::new();
        for _ in 0..4 {
            let store = Arc::clone(&store);
            tasks.push(tokio::spawn(async move {
                store
                    .bind_member(t, &member("a"), &agent("coder"), at(1))
                    .await
            }));
        }
        for task in tasks {
            within(task).await.unwrap().unwrap();
        }
        assert_eq!(store.list_member_bindings(t).await.unwrap().len(), 1);
    }
}
