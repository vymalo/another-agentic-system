//! The reports on an answer are removed 90 days after they were made, by the pass of the inbox sweep that
//! already runs on a timer: no second timer. A report younger than that stays, `forever` for the inbox changes
//! nothing about it, and the counter `retention_removed_total{class="answer_reports"}` says how many went.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_app::{App, AppConfig, RetentionSettings};
use orch_core::{RetentionClass, UserId};
use orch_ports::memory::{FixedClock, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{
    ANSWER_REPORT_KEEP_DAYS, AnswerReport, PortSet, RefuseAll, ReportHome, ReportKind, ThreadStore,
};
use orch_workers::{InboxSweepConfig, InboxSweepWorker};
use support::directory;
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

const NOW: &str = "2026-12-14T12:00:00Z";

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

fn worker(app: &Arc<App<Ports>>) -> Arc<InboxSweepWorker<App<Ports>>> {
    InboxSweepWorker::new(
        Arc::clone(app),
        InboxSweepConfig {
            batch: 2,
            ..InboxSweepConfig::default()
        },
    )
}

/// A report made `age_days` days before `NOW`, due 90 days after it was made.
async fn made(store: &MemoryStore, n: u128, age_days: i64) {
    let created_at = days_ago(age_days);
    store
        .add_answer_report(&AnswerReport {
            id: Uuid::from_u128(n),
            owner: UserId::new("ann@example.com"),
            home: ReportHome::Device,
            thread_id: None,
            seq: None,
            run_id: None,
            model: None,
            billing_id: None,
            kind: ReportKind::Wrong,
            note: None,
            question_text: "q".to_owned(),
            answer_text: "a".to_owned(),
            created_at,
            delete_after: created_at + SignedDuration::from_hours(24 * ANSWER_REPORT_KEEP_DAYS),
        })
        .await
        .unwrap();
}

async fn left(store: &MemoryStore) -> Vec<u128> {
    let mut ids: Vec<u128> = store
        .answer_reports_of(&UserId::new("ann@example.com"), 100)
        .await
        .unwrap()
        .iter()
        .map(|r| r.id.as_u128())
        .collect();
    ids.sort_unstable();
    ids
}

fn removed(app: &App<Ports>) -> u64 {
    app.retention_stats()
        .removed
        .into_iter()
        .find_map(|(c, n)| (c == RetentionClass::AnswerReports).then_some(n))
        .unwrap()
}

#[tokio::test]
async fn reports_older_than_ninety_days_are_removed_by_the_existing_sweep() {
    let store = MemoryStore::new();
    let app = app(&store, RetentionSettings::default());
    // 91 and 90 days old are due (the cut is inclusive); 89 and 1 stay
    for (n, age) in [(1, 91), (2, 90), (3, 89), (4, 1), (5, 200)] {
        made(&store, n, age).await;
    }
    let sweep = worker(&app);
    assert_eq!(
        sweep.sweep().await,
        3,
        "a batch of two, three removed in the pass"
    );
    assert_eq!(left(&store).await, [3, 4]);
    assert_eq!(removed(&app), 3);
    assert_eq!(sweep.sweep().await, 0, "a second pass removes nothing");
    assert_eq!(left(&store).await, [3, 4]);
}

#[tokio::test]
async fn the_inbox_kept_forever_does_not_keep_the_reports() {
    let store = MemoryStore::new();
    let app = app(
        &store,
        RetentionSettings {
            inbox_days: None,
            ..RetentionSettings::default()
        },
    );
    made(&store, 1, 120).await;
    made(&store, 2, 5).await;
    assert_eq!(worker(&app).sweep().await, 1);
    assert_eq!(left(&store).await, [2]);
}

/// The records of the runs a safety check stopped go in the same pass, after 90 days, and are counted apart.
#[tokio::test]
async fn safety_stops_older_than_ninety_days_are_removed_by_the_same_sweep() {
    let store = MemoryStore::new();
    let app = app(&store, RetentionSettings::default());
    for (n, age) in [(1, 91), (2, 90), (3, 89), (4, 200)] {
        let stopped_at = days_ago(age);
        let stop = orch_ports::SafetyStop {
            id: Uuid::from_u128(n),
            owner: UserId::new("ann@example.com"),
            thread_id: orch_core::ThreadId(Uuid::from_u128(n)),
            agent: orch_core::AgentId::new("coder"),
            check: orch_core::SafetyCheck::CpuGuard,
            stopped_at,
            delete_after: stopped_at
                + SignedDuration::from_hours(24 * orch_ports::SAFETY_STOP_KEEP_DAYS),
        };
        assert!(store.record_safety_stop(&stop).await.unwrap());
    }
    assert_eq!(worker(&app).sweep().await, 3);
    let left = store.safety_stops(10).await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, Uuid::from_u128(3));
    let count = |class| {
        let all = app.retention_stats().removed;
        all.into_iter().find(|(c, _)| *c == class).unwrap().1
    };
    assert_eq!(count(RetentionClass::SafetyStops), 3);
    assert_eq!(count(RetentionClass::AnswerReports), 0);
}
