//! A run a limit holds (`docs/api/limits.md`) on hand-written logs: a deferred run is a `vymalo.limit` activity and
//! says its start time in the snapshot while the thread waits; a stopped run ends with the limit's `RUN_ERROR`,
//! not as a stop the person asked for.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{Audience, Frame, Projector};
use orch_core::{
    Actor, AgentId, AgentStatus, AgentStatusData, Event, EventBody, RunLimitAction, RunLimitedData,
    ThreadState, ThreadStateData, Timestamp, UserId, UserMessageData,
};
use serde_json::Value;
use support::log::{meta, thread_id};
use support::{lines, verify};

fn ev(seq: i64, actor: Actor, body: EventBody) -> Event {
    Event {
        seq,
        thread_id: thread_id(),
        at: Timestamp::from_second(1_800_000_000 + seq).unwrap(),
        actor,
        body,
    }
}

fn user(seq: i64, text: &str) -> Event {
    ev(
        seq,
        Actor::user(&UserId::new("alice@example.com")),
        EventBody::UserMessage(UserMessageData::new(text)),
    )
}

fn limited(seq: i64, action: RunLimitAction, code: &str) -> Event {
    ev(
        seq,
        Actor::system(),
        EventBody::RunLimited(RunLimitedData {
            action,
            code: code.to_owned(),
            limit: "tokens_per_month".to_owned(),
            in_use: 150,
            max: 100,
            until: Some("2027-01-01T00:00:00Z".parse().unwrap()),
            retry_after_secs: None,
        }),
    )
}

fn working(seq: i64) -> Event {
    ev(
        seq,
        Actor::agent(&AgentId::new("plain"), None),
        EventBody::AgentStatus(AgentStatusData {
            network_tier: None,
            status: AgentStatus::Working,
            detail: None,
            tier: None,
        }),
    )
}

fn thread(seq: i64, state: ThreadState) -> Event {
    ev(
        seq,
        Actor::system(),
        EventBody::ThreadState(ThreadStateData { state }),
    )
}

fn project(events: &[Event]) -> Vec<Frame> {
    let mut projector = Projector::new(meta());
    let frames: Vec<Frame> = events
        .iter()
        .flat_map(|e| projector.apply(e, Audience::Viewer))
        .collect();
    verify::check(&frames).unwrap();
    frames
}

fn activities(frames: &[Frame], kind: &str) -> Vec<Value> {
    frames
        .iter()
        .filter_map(|f| match &f.event {
            orch_agui_proto::Event::ActivitySnapshot(e) if e.activity_type == kind => {
                Some(serde_json::to_value(&e.content).unwrap())
            }
            _ => None,
        })
        .collect()
}

fn snapshots(frames: &[Frame]) -> Vec<Value> {
    frames
        .iter()
        .filter_map(|f| match &f.event {
            orch_agui_proto::Event::StateSnapshot(e) => Some(e.snapshot.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_deferred_run_is_a_limit_activity_and_the_snapshot_says_when_it_starts() {
    let frames = project(&[
        user(1, "go"),
        limited(2, RunLimitAction::Deferred, "over_limit"),
    ]);
    let cards = activities(&frames, "vymalo.limit");
    assert_eq!(cards.len(), 1, "{:#?}", lines(&frames));
    assert_eq!(cards[0]["action"], "deferred");
    assert_eq!(cards[0]["code"], "over_limit");
    assert_eq!(cards[0]["limit"], "tokens_per_month");
    assert_eq!(cards[0]["inUse"], 150);
    assert_eq!(cards[0]["max"], 100);
    assert_eq!(cards[0]["until"], "2027-01-01T00:00:00Z");
    assert!(cards[0]["message"].as_str().unwrap().contains("2027-01-01"));
    // the run waits open, and the snapshot of the thread says when it starts
    let last = snapshots(&frames).pop().expect("a snapshot");
    assert_eq!(last["thread"]["state"], "queued");
    assert_eq!(last["thread"]["deferredUntil"], "2027-01-01T00:00:00Z");
}

#[test]
fn the_start_time_is_gone_once_the_agent_works() {
    let frames = project(&[
        user(1, "go"),
        limited(2, RunLimitAction::Deferred, "over_limit"),
        working(3),
        thread(4, ThreadState::Done),
    ]);
    // every snapshot of a thread that is no longer waiting is without it
    for snapshot in snapshots(&frames) {
        if snapshot["thread"]["state"] != "queued" {
            assert!(
                snapshot["thread"].get("deferredUntil").is_none(),
                "{snapshot}"
            );
        }
    }
    let after = project(&[
        user(1, "go"),
        limited(2, RunLimitAction::Deferred, "over_limit"),
        working(3),
        thread(4, ThreadState::Done),
    ]);
    let states: Vec<_> = snapshots(&after)
        .iter()
        .map(|s| s["thread"]["state"].as_str().unwrap().to_owned())
        .collect();
    assert!(states.iter().any(|s| s != "queued"), "{states:?}");
}

#[test]
fn a_run_a_safety_check_stopped_says_one_plain_line_and_ends_with_its_own_error() {
    let frames = project(&[
        user(1, "go"),
        working(2),
        ev(
            3,
            Actor::system(),
            EventBody::RunLimited(RunLimitedData::safety_stop(
                orch_core::SafetyCheck::CpuGuard,
            )),
        ),
        thread(4, ThreadState::Cancelled),
    ]);
    let cards = activities(&frames, "vymalo.limit");
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0]["action"], "stopped");
    assert_eq!(cards[0]["code"], "safety_stop");
    let words = cards[0]["message"].as_str().unwrap();
    assert!(
        words.starts_with("A safety check stopped this run."),
        "{words}"
    );
    let said = lines(&frames);
    assert!(
        said.last().unwrap().starts_with("RUN_ERROR safety_stop"),
        "{said:#?}"
    );
}

#[test]
fn a_run_a_limit_stopped_ends_with_the_limits_error_and_not_as_a_stop() {
    for (code, want) in [
        ("allowance_spent", "RUN_ERROR allowance_spent"),
        ("over_limit", "RUN_ERROR over_limit"),
    ] {
        let frames = project(&[
            user(1, "go"),
            working(2),
            limited(3, RunLimitAction::Stopped, code),
            thread(4, ThreadState::Cancelled),
        ]);
        let said = lines(&frames);
        assert!(said.last().unwrap().starts_with(want), "{said:#?}");
        let cards = activities(&frames, "vymalo.limit");
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0]["action"], "stopped");
    }
    // a stop the person asked for is still cancelled, not an error
    let frames = project(&[user(1, "go"), working(2), thread(3, ThreadState::Cancelled)]);
    assert!(
        !lines(&frames).last().unwrap().starts_with("RUN_ERROR"),
        "{:#?}",
        lines(&frames)
    );
}

// ---- a busy model: a wait in the model's queue (`waiting`), mid-run ----

fn waiting(seq: i64, secs: Option<u32>) -> Event {
    ev(
        seq,
        Actor::system(),
        EventBody::RunLimited(RunLimitedData {
            action: RunLimitAction::Waiting,
            code: "model_busy".to_owned(),
            limit: "model_busy".to_owned(),
            in_use: 0,
            max: 0,
            until: None,
            retry_after_secs: secs,
        }),
    )
}

#[test]
fn a_busy_model_is_a_limit_activity_that_says_when_to_look_again() {
    let frames = project(&[user(1, "go"), working(2), waiting(3, Some(30))]);
    let cards = activities(&frames, "vymalo.limit");
    assert_eq!(cards.len(), 1, "{:#?}", lines(&frames));
    assert_eq!(cards[0]["action"], "waiting");
    assert_eq!(cards[0]["code"], "model_busy");
    assert_eq!(cards[0]["limit"], "model_busy");
    assert_eq!(cards[0]["retryAfterSecs"], 30);
    // the event's own time (seq 3) and the seconds
    assert_eq!(
        cards[0]["until"],
        Timestamp::from_second(1_800_000_033).unwrap().to_string()
    );
    assert_eq!(
        cards[0]["message"],
        "Busy, you're in the queue: the model answers again in about 30 seconds."
    );
}

#[test]
fn a_wait_with_no_seconds_has_no_end_and_defers_nothing() {
    let frames = project(&[user(1, "go"), working(2), waiting(3, None)]);
    let cards = activities(&frames, "vymalo.limit");
    assert_eq!(cards[0]["action"], "waiting");
    assert!(cards[0].get("retryAfterSecs").is_none());
    assert!(cards[0].get("until").is_none());
    // the thread is working, not waiting for a window: no snapshot says it starts later
    for snapshot in snapshots(&frames) {
        assert!(
            snapshot["thread"].get("deferredUntil").is_none(),
            "{snapshot}"
        );
    }
    // and the run is still open
    assert!(
        !lines(&frames)
            .iter()
            .any(|l| l.starts_with("RUN_FINISHED") || l.starts_with("RUN_ERROR")),
        "{:#?}",
        lines(&frames)
    );
}
