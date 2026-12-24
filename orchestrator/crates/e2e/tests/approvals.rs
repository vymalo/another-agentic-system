//! A cloud agent holds a tool call for the person's yes (`approvals/v1`, ADR 0135), end to end on
//! both stores, through the real dispatcher and the A2A adapter against the fake agent: the ask is
//! logged once, words are refused while it waits, the press reaches the agent by the call's id, and
//! with the switch off the agent asks in words as it did before.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

#[macro_use]
mod common;

use common::*;
use orch_core::{APPROVALS_EXTENSION, TOOL_APPROVAL_ANSWER_MEDIA_TYPE};
use orch_testsupport::FakeAgentOptions;
use serde_json::{Value, json};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(20);

async fn world(backend: Backend, approvals: bool) -> World {
    World::with(
        backend,
        Setup {
            plain: FakeAgentOptions {
                extensions: vec![APPROVALS_EXTENSION.to_owned()],
                ..FakeAgentOptions::default()
            },
            approvals,
            ..Setup::default()
        },
    )
    .await
}

fn of_kind<'e>(events: &'e [Value], kind: &str) -> Vec<&'e Value> {
    events.iter().filter(|e| e["kind"] == kind).collect()
}

async fn a_press_runs_the_held_call_of_a_cloud_agent_once(backend: Backend) {
    let world = world(backend, true).await;
    let orch = world.instance("orch-1").await;
    let chat = world.chat(&orch);
    let id = chat.seed_thread("plain", "approve the write", None).await;
    chat.wait_state(&id, "blocked").await;

    let events = chat.events(&id).await;
    let asked = of_kind(&events, "tool_approval_asked");
    assert_eq!(asked.len(), 1, "{events:?}");
    assert_eq!(asked[0]["data"]["callId"], "call-1");
    let (status, waiting) = chat.get(&format!("/api/threads/{id}/approvals")).await;
    assert_eq!(status, 200);
    assert_eq!(waiting.as_array().unwrap().len(), 1, "{waiting}");

    let press = format!("/api/threads/{id}/approvals/call-1");
    let allow = Some(json!({"decision": "allow"}));
    let (status, body) = chat.post(&press, allow.clone()).await;
    assert_eq!(status, 200, "{body}");
    chat.wait_state(&id, "done").await;
    // the other device is told, and nothing is sent for it
    let (status, body) = chat.post(&press, allow).await;
    assert_eq!(status, 409, "{body}");

    let calls = world.plain.executions();
    assert_eq!(calls.len(), 2, "the message and one answer");
    assert!(calls[1].resuming, "the same task goes on");
    assert_eq!(calls[0].task_id, calls[1].task_id);
    let [part] = calls[1].parts.as_slice() else {
        panic!("not one part: {:?}", calls[1].parts);
    };
    assert_eq!(part["mediaType"], TOOL_APPROVAL_ANSWER_MEDIA_TYPE);
    assert_eq!(
        part["data"],
        json!({"callId": "call-1", "decision": {"type": "allow"}})
    );
    let events = chat.events(&id).await;
    assert_eq!(of_kind(&events, "tool_approval_answered").len(), 1);
    assert_eq!(of_kind(&events, "tool_approval_asked").len(), 1);
}

/// A client that pressed reads the run that goes on with `connect?mode=run` from just before the answer's `seq`: from its start to
/// its end, and nothing of the run before it.
async fn the_run_a_press_sets_going_is_read_from_the_answer_on(backend: Backend) {
    let world = world(backend, true).await;
    let orch = world.instance("orch-1").await;
    let chat = world.chat(&orch);
    let id = chat.seed_thread("plain", "approve the write", None).await;
    chat.wait_state(&id, "blocked").await;
    let press = format!("/api/threads/{id}/approvals/call-1");
    let (status, body) = chat.post(&press, Some(json!({"decision": "allow"}))).await;
    assert_eq!(status, 200, "{body}");

    let mut sse = chat
        .agui_connect(&id, Some(body["seq"].as_i64().unwrap() - 1), true)
        .await;
    let frames = sse.collect_frames(WAIT).await;
    let types: Vec<&str> = frames
        .iter()
        .map(|f| f.event["type"].as_str().unwrap())
        .collect();
    assert_eq!(types.first(), Some(&"RUN_STARTED"), "{types:?}");
    assert_eq!(types.last(), Some(&"RUN_FINISHED"), "{types:?}");
    assert_eq!(
        frames.last().unwrap().event["outcome"],
        json!({"type": "success"})
    );
    let said = |name: &str| frames.iter().filter(|f| f.event["name"] == name).count();
    assert_eq!(said("vymalo.approvalAnswered"), 1, "{types:?}");
    assert_eq!(
        said("vymalo.approval"),
        0,
        "the run before is not said again"
    );
}

async fn with_the_switch_off_the_agent_asks_in_words_and_words_answer_it(backend: Backend) {
    let world = world(backend, false).await;
    let orch = world.instance("orch-1").await;
    let chat = world.chat(&orch);
    let id = chat.seed_thread("plain", "approve the write", None).await;
    chat.wait_state(&id, "blocked").await;
    let events = chat.events(&id).await;
    assert!(of_kind(&events, "tool_approval_asked").is_empty());

    chat.seed_message(&id, "yes").await;
    chat.wait_state(&id, "done").await;
    let calls = world.plain.executions();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1].text, "yes");
    assert!(calls.iter().all(|c| !c.activates(APPROVALS_EXTENSION)));
}

backends!(
    a_press_runs_the_held_call_of_a_cloud_agent_once,
    the_run_a_press_sets_going_is_read_from_the_answer_on,
    with_the_switch_off_the_agent_asks_in_words_and_words_answer_it,
);
