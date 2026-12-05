//! The generated types read and write the JSON the REST API speaks (ADR 0125).
//!
//! The samples in `tests/samples` are the examples of the REST API's former OpenAPI document (`docs/api/chat-api.yaml`, removed by ADR 0125) (the usage one with
//! `clients`, which the schema and the handler require and the YAML's example leaves out). A type is right
//! when a sample read into it and written back is the sample again, with the members that are
//! `null` left out (the generated types write an absent optional member as `null`, which the REST
//! API refuses in some request bodies, so a forwarder drops them).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use orch_sdk::{chat, public};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// `value` without its `null` members, at every depth.
fn without_nulls(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k, without_nulls(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(without_nulls).collect()),
        other => other,
    }
}

/// Reads `sample` into `T` and writes it back.
fn round_trip<T: DeserializeOwned + Serialize>(sample: &Value) -> Value {
    let typed: T = serde_json::from_value(sample.clone())
        .unwrap_or_else(|error| panic!("the sample does not read: {error}\n{sample}"));
    without_nulls(serde_json::to_value(typed).expect("the type writes"))
}

fn assert_round_trip<T: DeserializeOwned + Serialize>(sample: &str) {
    let sample: Value = serde_json::from_str(sample).expect("the sample is JSON");
    assert_eq!(round_trip::<T>(&sample), without_nulls(sample));
}

#[test]
fn me() {
    assert_round_trip::<chat::Me>(include_str!("samples/me.json"));
}

#[test]
fn my_usage() {
    assert_round_trip::<chat::MyUsage>(include_str!("samples/usage.json"));
}

#[test]
fn the_agent_list_is_a_list_of_agents() {
    // `aliases`, `tags` and the other lists are absent when empty: they read and write as absent.
    assert_round_trip::<Vec<chat::Agent>>(include_str!("samples/agents.json"));
}

#[test]
fn the_public_config() {
    assert_round_trip::<chat::PublicConfig>(include_str!("samples/config.json"));
}

#[test]
fn a_thread() {
    // no `description`, `job`, `pinned` or `archived`: absent in, absent out
    assert_round_trip::<chat::Thread>(include_str!("samples/thread.json"));
}

#[test]
fn a_page_of_search_results() {
    assert_round_trip::<chat::ThreadSearchPage>(include_str!("samples/searchpage.json"));
}

#[test]
fn a_page_of_history() {
    let page = json!({
        "threadId": "00000000-0000-4000-8000-000000000001",
        "start": 1,
        "end": 5,
        "head": 5,
        "earlier": false,
        "projection": 3,
        "frames": [
            {"id": 2, "event": {"type": "RUN_STARTED", "threadId": "t", "runId": "r"}},
            {"event": {"type": "TEXT_MESSAGE_CONTENT", "messageId": "m", "delta": "hi"}}
        ],
        "anchor": {"seq": 4, "runId": "r"},
        "carry": {"turns": 1, "usage": {"tasks": [], "groups": []}}
    });
    assert_eq!(round_trip::<chat::HistoryPage>(&page), page);
    assert_eq!(round_trip::<public::HistoryPage>(&page), page);
}

#[test]
fn a_shared_thread_is_the_same_type_in_both_schemas() {
    let shared = json!({
        "id": "00000000-0000-4000-8000-000000000001",
        "title": "A thread",
        "target": {"agentId": "coder"},
        "state": "done",
        "lastSeq": 9,
        "visibility": "public",
        "isOwner": false,
        "createdAt": "2026-01-15T09:12:03Z",
        "updatedAt": "2026-01-15T09:14:41.120Z"
    });
    assert_eq!(round_trip::<chat::SharedThread>(&shared), shared);
    assert_eq!(round_trip::<public::SharedThread>(&shared), shared);
}

#[test]
fn the_agent_capabilities() {
    let capabilities = json!({
        "identity": {"name": "Coder", "type": "a2a", "version": "1"},
        "transport": {"streaming": true},
        "multiAgent": {"supported": true, "subagents": [{"name": "reviewer"}]},
        "humanInTheLoop": {"interrupts": true},
        "custom": {"vymalo.x": {"a": 1}}
    });
    assert_eq!(
        round_trip::<chat::AgentCapabilities>(&capabilities),
        capabilities
    );
}

#[test]
fn the_frames_of_the_compact_stream() {
    // [1, id, event], [2, seq], [6] of ADR 0118
    let event = json!({
        "kind": "event",
        "id": 3,
        "seq": null,
        "event": {"type": "RUN_STARTED"}
    });
    assert_eq!(
        round_trip::<chat::AguiFrame>(&event),
        without_nulls(event.clone())
    );
    let cursor = json!({"kind": "cursor", "seq": 7});
    assert_eq!(round_trip::<public::AguiFrame>(&cursor), cursor);
    let keep_alive = json!({"kind": "keepalive"});
    assert_eq!(round_trip::<chat::AguiFrame>(&keep_alive), keep_alive);
}

#[test]
fn an_absent_optional_member_is_written_as_null() {
    // What the forwarder of ADR 0125 relies on: it drops these before it calls the REST API.
    let patch = chat::ThreadPatch {
        title: Some("A title".to_owned()),
        description: None,
        model: None,
        reasoningEffort: None,
    };
    assert_eq!(
        serde_json::to_value(patch).expect("writes"),
        json!({"title": "A title", "description": null, "model": null, "reasoningEffort": null})
    );
}

#[test]
fn a_member_the_schema_does_not_name_is_ignored() {
    // A newer REST API may add a member: an older client reads on.
    let me = json!({
        "user": "a@example.com",
        "roles": [],
        "permissions": [],
        "agents": {"read": [], "invoke": []},
        "somethingNew": true
    });
    let typed: chat::Me = serde_json::from_value(me).expect("reads");
    assert_eq!(typed.user, "a@example.com");
}
