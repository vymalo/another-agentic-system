//! The ask of a tool's approval (`approvals/v1`, ADR 0135) through the application: it is logged
//! once under its key, a redelivery of it writes nothing, and the arguments follow the switch that
//! keeps a step's input and output. No dispatcher runs: the test plays the agent. Nothing emits
//! this update yet, so these tests are the only writer.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::{AppConfig, ApplyOutcome};
use orch_core::{
    AgentId, AgentUpdate, EventBody, EventKind, Input, ThreadId, ThreadState, ToolApprovalAsked,
};
use support::*;

const KEY: &str = "a2a:run-1:approval:call-1";

fn arguments() -> serde_json::Map<String, serde_json::Value> {
    serde_json::json!({"path": "notes.md", "content": "hello"})
        .as_object()
        .cloned()
        .unwrap()
}

fn asked(call: &str) -> Input {
    Input::Agent {
        agent: AgentId::new("plain"),
        revision: None,
        update: AgentUpdate::ToolApprovalAsked(
            ToolApprovalAsked::new(
                call,
                "write_file",
                "Write notes.md?",
                Some(arguments()),
                false,
            )
            .unwrap(),
        ),
    }
}

fn asks_of(events: &[orch_core::Event]) -> Vec<&ToolApprovalAsked> {
    events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::ToolApprovalAsked(a) => Some(a),
            _ => None,
        })
        .collect()
}

async fn apply(app: &TestApp, id: ThreadId, input: Input, key: &str) -> ApplyOutcome {
    app.apply(id, input, Some(key.to_owned()), None, None)
        .await
        .unwrap()
}

#[tokio::test]
async fn an_ask_is_logged_once_and_the_same_ask_redelivered_is_not_logged_twice() {
    let w = World::new();
    let app = w.app();
    let t = create(&app, &alice(), "plain", "go").await;
    let first = apply(&app, t.id, asked("call-1"), KEY).await;
    let ApplyOutcome::Applied {
        thread,
        events: appended,
    } = first
    else {
        panic!("not applied: {first:?}");
    };
    assert_eq!(
        appended.iter().map(|e| e.kind()).collect::<Vec<_>>(),
        [EventKind::ToolApprovalAsked]
    );
    assert_eq!(thread.state, t.state, "an ask moves nothing");
    assert_ne!(thread.state, ThreadState::Blocked);

    let again = apply(&app, t.id, asked("call-1"), KEY).await;
    assert!(matches!(again, ApplyOutcome::Duplicate), "{again:?}");
    let log = events(&app, &alice(), t.id).await;
    assert_eq!(asks_of(&log).len(), 1, "one ask in the log");

    // another call is another ask, under its own key
    let other = apply(&app, t.id, asked("call-2"), "a2a:run-1:approval:call-2").await;
    assert!(matches!(other, ApplyOutcome::Applied { .. }), "{other:?}");
    let log = events(&app, &alice(), t.id).await;
    assert_eq!(asks_of(&log).len(), 2);
}

#[tokio::test]
async fn the_arguments_are_kept_by_default() {
    let w = World::new();
    let app = w.app();
    let t = create(&app, &alice(), "plain", "go").await;
    apply(&app, t.id, asked("call-1"), KEY).await;
    let log = events(&app, &alice(), t.id).await;
    let logged = asks_of(&log)[0];
    assert_eq!(logged.arguments, Some(arguments()));
    assert!(!logged.arguments_cut);
}

#[tokio::test]
async fn with_the_switch_off_the_arguments_are_dropped_and_the_ask_says_so() {
    let w = World::new();
    let app = w.app_with(AppConfig {
        record_step_io: false,
        ..AppConfig::default()
    });
    let t = create(&app, &alice(), "plain", "go").await;
    apply(&app, t.id, asked("call-1"), KEY).await;
    let log = events(&app, &alice(), t.id).await;
    let logged = asks_of(&log)[0];
    assert_eq!(logged.arguments, None);
    assert!(
        logged.arguments_cut,
        "a client must not offer Allow on them"
    );
    assert_eq!(logged.tool, "write_file");
    assert_eq!(logged.call_id, "call-1");
}

#[tokio::test]
async fn an_ask_that_breaks_a_bound_never_reaches_the_log() {
    let w = World::new();
    let app = w.app();
    let t = create(&app, &alice(), "plain", "go").await;
    let mut broken = ToolApprovalAsked::new("call-1", "write_file", "q", None, false).unwrap();
    broken.call_id = "c".repeat(129);
    let input = Input::Agent {
        agent: AgentId::new("plain"),
        revision: None,
        update: AgentUpdate::ToolApprovalAsked(broken),
    };
    apply(&app, t.id, input, KEY).await;
    let log = events(&app, &alice(), t.id).await;
    assert!(asks_of(&log).is_empty());
}
