//! The inbox sweep (`retention.inboxDays`, default 90; ADR 0094, slices R2 and R3): finished inbox
//! rows older than the retention go, and so do the watches of a thread with no live job that has
//! been idle as long. A row that is not finished, a younger one and a watch of a live job stay;
//! `forever` removes nothing; a second sweep removes nothing.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_app::{App, AppConfig, DEFAULT_RETENTION_DAYS, RetentionSettings};
use orch_core::{
    Actor, AgentId, AgentTarget, CiConclusion, CiProvider, CiReport, EventBody, RetentionClass,
    ThreadId, ThreadState, UserMessageData, WatchKey,
};
use orch_ports::memory::{FixedClock, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{
    Commit, InboxFinal, InboxId, InboxLease, InboxPayload, NewEvent, NewInbox, NewThreadRecord,
    PortSet, Received, RefuseAll, ThreadStore,
};
use orch_workers::{InboxSweepConfig, InboxSweepWorker};
use support::{alice, directory};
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

fn now() -> Timestamp {
    NOW.parse().unwrap()
}

fn days_ago(days: i64) -> Timestamp {
    now() - SignedDuration::from_hours(24 * days)
}

fn app(store: &MemoryStore, retention: RetentionSettings) -> Arc<App<Ports>> {
    let directory = directory();
    Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: store.clone(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: FixedClock::new(now()),
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: RefuseAll,
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig {
                retention,
                ..AppConfig::default()
            },
        )
        .expect("a valid configuration"),
    )
}

/// What the counter `retention_removed_total{class}` says for `class`.
fn removed(app: &App<Ports>, class: RetentionClass) -> u64 {
    app.retention_stats()
        .removed
        .into_iter()
        .find_map(|(c, n)| (c == class).then_some(n))
        .unwrap()
}

fn worker(app: &Arc<App<Ports>>) -> Arc<InboxSweepWorker<App<Ports>>> {
    InboxSweepWorker::new(
        Arc::clone(app),
        InboxSweepConfig {
            batch: 2,
            ..InboxSweepConfig::default()
        },
    )
}

fn inbox_id(n: u128) -> InboxId {
    InboxId(Uuid::from_u128(n))
}

fn row(n: u128) -> NewInbox {
    NewInbox {
        id: inbox_id(n),
        source: "github".to_owned(),
        idempotency_key: format!("delivery-{n}"),
        payload: InboxPayload::CiReport(CiReport {
            provider: CiProvider::Github,
            repository: "github.com/o/r".to_owned(),
            sha: "ab".repeat(20),
            branch: None,
            name: "build".to_owned(),
            conclusion: CiConclusion::Success,
            url: None,
            summary: None,
        }),
        correlation: Some(
            WatchKey::ci("github.com/o/r", &"ab".repeat(20))
                .as_str()
                .to_owned(),
        ),
    }
}

/// A row received `age_days` days before `NOW` that a worker finished then.
async fn finished(store: &MemoryStore, n: u128, age_days: i64, outcome: InboxFinal) {
    let at = days_ago(age_days);
    store.receive(row(n), at).await.unwrap();
    store
        .claim_inbox("w", at, std::time::Duration::from_secs(30), 100)
        .await
        .unwrap();
    let lease = InboxLease {
        id: inbox_id(n),
        owner: "w".to_owned(),
        attempt: 1,
    };
    assert!(store.complete_inbox(&lease, outcome, at).await.unwrap());
}

async fn present(store: &MemoryStore, n: u128) -> bool {
    store.get_inbox(inbox_id(n)).await.unwrap().is_some()
}

/// A thread in `state` last changed `age_days` days before `NOW`, watching `key`.
async fn thread_watching(
    store: &MemoryStore,
    state: ThreadState,
    age_days: i64,
    key: u8,
) -> ThreadId {
    let id = ThreadId(Uuid::now_v7());
    let at = days_ago(age_days);
    store
        .create_thread(
            NewThreadRecord {
                id,
                owner: alice(),
                title: "t".into(),
                description: None,
                target: AgentTarget {
                    agent_id: AgentId::new("coder"),
                    release: None,
                },
                context_id: None,
                rail_parent: None,
                child_of: None,
                now: at,
                temporary: false,
                main: false,
                hook: None,
            },
            Commit {
                new_state: state,
                job: None,
                events: vec![NewEvent {
                    at,
                    actor: Actor::user(&alice()),
                    body: EventBody::UserMessage(UserMessageData::new("hi")),
                    idempotency_key: None,
                }],
                outbox: Vec::new(),
                binding: None,
                now: at,
                lease: None,
                watches: vec![WatchKey::ci(
                    "github.com/o/r",
                    &format!("{key:02x}").repeat(20),
                )],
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
    id
}

fn watch(key: u8) -> String {
    WatchKey::ci("github.com/o/r", &format!("{key:02x}").repeat(20))
        .as_str()
        .to_owned()
}

#[tokio::test]
async fn the_default_age_is_ninety_days() {
    assert_eq!(DEFAULT_RETENTION_DAYS, 90);
    assert_eq!(RetentionSettings::default().inbox_days, Some(90));
    assert_eq!(AppConfig::default().retention, RetentionSettings::default());
}

#[tokio::test]
async fn finished_rows_past_the_age_go_and_everything_else_stays() {
    let store = MemoryStore::new();
    finished(&store, 1, 91, InboxFinal::Applied).await;
    finished(
        &store,
        2,
        120,
        InboxFinal::Dead {
            error: "bad".into(),
        },
    )
    .await;
    finished(&store, 3, 400, InboxFinal::Applied).await;
    finished(&store, 4, 89, InboxFinal::Applied).await;
    // never claimed: pending, however old
    store.receive(row(5), days_ago(300)).await.unwrap();
    let app = app(&store, RetentionSettings::default());

    // a batch of 2 over 3 doomed rows: the sweep goes on to the next batch
    assert_eq!(worker(&app).sweep().await, 3);
    for gone in [1, 2, 3] {
        assert!(!present(&store, gone).await, "row {gone}");
    }
    assert!(
        present(&store, 4).await,
        "a finished row inside the window stays"
    );
    assert!(present(&store, 5).await, "a pending row stays");
    // a redelivery inside the window is still a duplicate
    assert_eq!(
        store
            .receive(
                NewInbox {
                    id: inbox_id(14),
                    ..row(4)
                },
                days_ago(1)
            )
            .await
            .unwrap(),
        Received::Duplicate
    );
    assert_eq!(
        worker(&app).sweep().await,
        0,
        "a second sweep removes nothing"
    );
    assert_eq!(removed(&app, RetentionClass::Inbox), 3);
    assert_eq!(removed(&app, RetentionClass::Watches), 0);
    assert_eq!(removed(&app, RetentionClass::Threads), 0);
}

#[tokio::test]
async fn a_deployment_can_change_the_age_and_forever_removes_nothing() {
    let store = MemoryStore::new();
    finished(&store, 1, 31, InboxFinal::Applied).await;
    finished(&store, 2, 29, InboxFinal::Applied).await;

    let forever = app(
        &store,
        RetentionSettings {
            inbox_days: None,
            ..RetentionSettings::default()
        },
    );
    assert_eq!(worker(&forever).sweep().await, 0);
    assert!(present(&store, 1).await && present(&store, 2).await);

    let thirty = app(
        &store,
        RetentionSettings {
            inbox_days: Some(30),
            ..RetentionSettings::default()
        },
    );
    assert_eq!(worker(&thirty).sweep().await, 1);
    assert!(!present(&store, 1).await);
    assert!(present(&store, 2).await);
}

#[tokio::test]
async fn the_watches_of_an_idle_thread_go_with_the_inbox_age_and_a_live_jobs_stay() {
    let store = MemoryStore::new();
    thread_watching(&store, ThreadState::Done, 91, 1).await;
    thread_watching(&store, ThreadState::Working, 300, 2).await;
    thread_watching(&store, ThreadState::Done, 89, 3).await;
    thread_watching(&store, ThreadState::Failed, 200, 4).await;
    let app = app(&store, RetentionSettings::default());

    // two idle threads' watches go (a batch of 2)
    assert_eq!(worker(&app).sweep().await, 2);
    assert!(store.get_watch(&watch(1)).await.unwrap().is_none());
    assert!(store.get_watch(&watch(4)).await.unwrap().is_none());
    assert!(
        store.get_watch(&watch(2)).await.unwrap().is_some(),
        "a live job keeps its watch"
    );
    assert!(
        store.get_watch(&watch(3)).await.unwrap().is_some(),
        "a younger thread keeps its watch"
    );
    assert_eq!(worker(&app).sweep().await, 0);
    assert_eq!(removed(&app, RetentionClass::Watches), 2);
    assert_eq!(removed(&app, RetentionClass::Inbox), 0);
}
