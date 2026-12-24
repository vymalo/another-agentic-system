//! A run a safety check of the agent's host stopped: the record of the operators, the line of the person, and who may
//! read the record.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_core::{EventBody, RunLimitAction, SafetyCheck, ThreadState};
use orch_ports::ThreadStore;
use support::*;

#[tokio::test]
async fn a_safety_stop_is_recorded_once_and_the_thread_says_it_in_one_line_before_it_ends() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create(&app, &alice(), "plain", "safety-stop please").await;
    wait_state(&app, &alice(), t.id, ThreadState::Cancelled).await;

    let ev = events(&app, &alice(), t.id).await;
    let stops: Vec<_> = ev
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match &e.body {
            EventBody::RunLimited(d) => Some((i, d.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(stops.len(), 1, "{:?}", shape(&ev));
    let (at, said) = &stops[0];
    assert_eq!(said.action, RunLimitAction::Stopped);
    assert_eq!(said.code, "safety_stop");
    let end = shape(&ev)
        .iter()
        .position(|s| s == "thread_state:cancelled")
        .unwrap();
    assert!(*at < end, "the line comes before the end");

    let kept = w.store.safety_stops(10).await.unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(&kept[0].owner, &t.owner);
    assert_eq!(kept[0].thread_id, t.id);
    assert_eq!(kept[0].agent.as_str(), "plain");
    assert_eq!(kept[0].check, SafetyCheck::CpuGuard);
    assert_eq!(
        app.safety_stop_stats().recorded,
        [(SafetyCheck::CpuGuard, 1)]
    );

    // nothing blocks the person: the next message starts a run, and its stop is a second record
    app.post_message(&alice(), t.id, "safety-stop again".into(), None)
        .await
        .unwrap();
    eventually("the second stop is recorded", || async {
        (w.store.safety_stops(10).await.unwrap().len() == 2).then_some(())
    })
    .await;
    assert_eq!(
        app.safety_stop_stats().recorded,
        [(SafetyCheck::CpuGuard, 2)]
    );
    run.shutdown().await;
}

#[tokio::test]
async fn a_run_the_person_stops_or_that_ends_leaves_no_record() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create(&app, &alice(), "plain", "echo hi").await;
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    let t = create(&app, &alice(), "plain", "slow hi").await;
    wait_state(&app, &alice(), t.id, ThreadState::Working).await;
    app.cancel(&alice(), t.id).await.unwrap();
    wait_state(&app, &alice(), t.id, ThreadState::Cancelled).await;
    assert!(w.store.safety_stops(10).await.unwrap().is_empty());
    assert_eq!(
        app.safety_stop_stats().recorded,
        [(SafetyCheck::CpuGuard, 0)]
    );
    run.shutdown().await;
}
