//! A temporary chat (issue #335, `temporary-chat-v1`): the flag a run sets when it creates a thread,
//! the flag an edit, a fork and a helper session inherit, and the retention sweep that erases the
//! thread 24 hours after its last activity with its edits and children, keeping the usage.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_app::{App, AppConfig, Creation, ForkAt, ForkRequest, Inbound, NewThread};
use orch_core::{
    Actor, AgentId, AgentTarget, ChildOf, EventBody, ForkKind, ForkSource, ModelTokens,
    ModelUsageTotalData, ThreadForkedData, ThreadId, ThreadState, TokenCounts, UsageMonth, UserId,
    UserMessageData,
};
use orch_ports::memory::{FixedClock, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{
    Commit, ForkOrigin, NewEvent, NewThreadRecord, PortSet, RefuseAll, ThreadStore,
    UsageLedger as _,
};
use orch_workers::{ThreadSweepConfig, ThreadSweepWorker};
use support::{World, alice, bob, directory, fast, spawn_dispatcher, target, wait_state};
use uuid::Uuid;

type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    FixedClock,
    SeqIds,
    orch_ports::NoModel,
    orch_ports::FixedRegistry,
    RefuseAll,
>;

const NOW: &str = "2026-10-28T12:00:00Z";

fn app(store: &MemoryStore) -> Arc<App<Ports>> {
    let directory = directory();
    Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: store.clone(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: FixedClock::new(NOW.parse().unwrap()),
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: RefuseAll,
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig::default(),
        )
        .expect("a valid configuration"),
    )
}

/// `NOW` less `hours`.
fn ago(hours: i64) -> Timestamp {
    NOW.parse::<Timestamp>().unwrap() - SignedDuration::from_hours(hours)
}

fn message(owner: &UserId, at: Timestamp) -> NewEvent {
    NewEvent {
        at,
        actor: Actor::user(owner),
        body: EventBody::UserMessage(UserMessageData::new("hi")),
        idempotency_key: None,
    }
}

fn usage(at: Timestamp) -> NewEvent {
    NewEvent {
        at,
        actor: Actor::agent(&AgentId::new("coder"), None),
        body: EventBody::ModelUsageTotal(ModelUsageTotalData {
            kind: None,
            client_kind: None,
            job: 1,
            agent: "coder".into(),
            task: "t1".into(),
            path: Vec::new(),
            totals: vec![ModelTokens {
                provider: Some("openai".into()),
                model: "glm".into(),
                tokens: TokenCounts {
                    input_tokens: 40,
                    output_tokens: 2,
                    total_tokens: 42,
                    ..TokenCounts::default()
                },
            }],
            sandbox: None,
            counted: true,
        }),
        idempotency_key: None,
    }
}

fn first_commit(state: ThreadState, events: Vec<NewEvent>, at: Timestamp) -> Commit {
    Commit {
        new_state: state,
        job: None,
        events,
        outbox: Vec::new(),
        binding: None,
        now: at,
        lease: None,
        watches: Vec::new(),
        timers: Vec::new(),
        inbox: None,
        finishes_outbox: None,
        title: None,
        description: None,
        sharing: None,
        skip_unsent_delegates: false,
    }
}

fn record(owner: &UserId, id: ThreadId, temporary: bool, at: Timestamp) -> NewThreadRecord {
    NewThreadRecord {
        id,
        owner: owner.clone(),
        title: "t".into(),
        description: None,
        target: AgentTarget {
            agent_id: AgentId::new("coder"),
            release: None,
        },
        context_id: None,
        rail_parent: None,
        child_of: None,
        temporary,
        main: false,
        hook: None,
        now: at,
    }
}

/// A top-level thread of `owner` in `state`, last changed `age_hours` before `NOW`, with one
/// message and one usage total.
async fn thread(
    store: &MemoryStore,
    owner: &UserId,
    temporary: bool,
    state: ThreadState,
    age_hours: i64,
) -> ThreadId {
    let id = ThreadId(Uuid::now_v7());
    let at = ago(age_hours);
    store
        .create_thread(
            record(owner, id, temporary, at),
            first_commit(state, vec![message(owner, at), usage(at)], at),
        )
        .await
        .unwrap();
    id
}

async fn exists(store: &MemoryStore, id: ThreadId) -> bool {
    store.get_thread(None, id).await.unwrap().is_some()
}

fn sweep(app: &Arc<App<Ports>>) -> Arc<ThreadSweepWorker<App<Ports>>> {
    ThreadSweepWorker::new(
        Arc::clone(app),
        ThreadSweepConfig {
            batch: 2,
            ..ThreadSweepConfig::default()
        },
    )
}

#[tokio::test]
async fn a_temporary_chat_goes_a_day_after_its_last_activity_and_the_rest_stay() {
    let store = MemoryStore::new();
    let old = thread(&store, &alice(), true, ThreadState::Done, 25).await;
    let old_failed = thread(&store, &bob(), true, ThreadState::Failed, 100).await;
    let old_blocked = thread(&store, &alice(), true, ThreadState::Blocked, 30).await;
    let young = thread(&store, &alice(), true, ThreadState::Done, 23).await;
    let working = thread(&store, &alice(), true, ThreadState::Working, 200).await;
    let ordinary = thread(&store, &alice(), false, ThreadState::Done, 48).await;
    let app = app(&store);

    // a batch of 2 over 3 doomed threads: the sweep goes on to the next batch
    assert_eq!(sweep(&app).sweep().await, 3);
    for gone in [old, old_failed, old_blocked] {
        assert!(!exists(&store, gone).await);
    }
    for kept in [young, working, ordinary] {
        assert!(exists(&store, kept).await);
    }
    assert_eq!(sweep(&app).sweep().await, 0, "nothing is left to erase");
    assert_eq!(app.delete_stats().threads_deleted, 3);
}

#[tokio::test]
async fn the_edits_and_the_helpers_of_a_temporary_chat_go_with_it() {
    let store = MemoryStore::new();
    let root = thread(&store, &alice(), true, ThreadState::Done, 30).await;

    // an edit of the first message, made temporary as the application makes it
    let edit = ThreadId(Uuid::now_v7());
    let at = ago(29);
    store
        .fork_thread(
            record(&alice(), edit, true, at),
            ForkOrigin {
                parent: root,
                cut: 0,
                kind: ForkKind::Edit,
            },
            first_commit(
                ThreadState::Done,
                vec![NewEvent {
                    at,
                    actor: Actor::user(&alice()),
                    body: EventBody::ThreadForked(ThreadForkedData {
                        from: ForkSource {
                            thread_id: root,
                            seq: 0,
                        },
                        kind: ForkKind::Edit,
                        title: "t".into(),
                        description: None,
                        target: AgentTarget {
                            agent_id: AgentId::new("coder"),
                            release: None,
                        },
                    }),
                    idempotency_key: None,
                }],
                at,
            ),
        )
        .await
        .unwrap();

    // a helper session of the root
    let helper = ThreadId(Uuid::now_v7());
    let mut new = record(&alice(), helper, true, ago(28));
    new.rail_parent = Some(root);
    new.child_of = Some(ChildOf {
        thread: root,
        session: "s1".into(),
    });
    store
        .open_child_thread(new, first_commit(ThreadState::Done, vec![], ago(28)))
        .await
        .unwrap();

    let app = app(&store);
    assert_eq!(
        sweep(&app).sweep().await,
        3,
        "the thread, its edit and its helper"
    );
    for gone in [root, edit, helper] {
        assert!(!exists(&store, gone).await, "{gone}");
    }
}

#[tokio::test]
async fn erasing_a_temporary_chat_keeps_its_usage() {
    let store = MemoryStore::new();
    let id = thread(&store, &alice(), true, ThreadState::Done, 25).await;
    let app = app(&store);
    let month: UsageMonth = "2026-10".parse().unwrap();
    let before = store.month(&alice(), month).await.unwrap();
    assert_eq!(before.tasks, 1);

    assert_eq!(sweep(&app).sweep().await, 1);

    assert!(!exists(&store, id).await);
    assert_eq!(
        store.month(&alice(), month).await.unwrap(),
        before,
        "the ledger is the person's, and outlives the thread"
    );
}

#[tokio::test]
async fn a_run_makes_a_temporary_chat_and_its_edits_and_forks_inherit_it() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let id = ThreadId(Uuid::now_v7());
    let created = app
        .create_thread_as(
            &alice(),
            id,
            NewThread {
                title: None,
                target: target("coder"),
                text: "echo hi".into(),
            },
            Inbound {
                temporary: true,
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
    let Creation::Created { thread, .. } = created else {
        panic!("the thread was not created");
    };
    assert!(thread.temporary);
    let wire = serde_json::to_value(&thread).unwrap();
    assert_eq!(wire["temporary"], serde_json::json!(true));
    assert!(app.get_thread(&alice(), id).await.unwrap().temporary);

    let plain = support::create(&app, &alice(), "coder", "echo plain").await;
    assert!(!plain.temporary);
    assert!(
        serde_json::to_value(&plain)
            .unwrap()
            .get("temporary")
            .is_none(),
        "an ordinary thread says nothing of it"
    );

    wait_state(&app, &alice(), id, ThreadState::Done).await;
    let seq = app.list_events(&alice(), id, 0, 50).await.unwrap()[0].seq;
    let edit = app
        .fork_thread(
            &alice(),
            id,
            ForkRequest {
                at: ForkAt::Replace {
                    network_tier: None,
                    seq,
                    text: "echo edited".into(),
                    message_id: None,
                    tier: None,
                    locale: None,
                    pick: None,
                    signed_prompt: None,
                },
                target: None,
                id: None,
            },
        )
        .await
        .unwrap();
    assert!(edit.thread.temporary, "an edit of a temporary chat is one");
    run.shutdown().await;
}
