//! Every message of a thread has a kind. A message a person typed is `user`. Any other is `background`, with a
//! source: `notification` (a GitHub delivery), `actor` (another agent) or `task_result` (a background task or a
//! sub-agent). The kind is on the message's `TEXT_MESSAGE_START` as `metadata["vymalo.kind"]` and, for a background
//! message, `metadata["vymalo.source"]`. A log written before the kind existed reads the same way, derived.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_core::{Actor, AgentId, Event, EventBody, EventKind, Timestamp, UserId};
use serde_json::{Value, json};
use support::log::{meta, thread_id};

fn start_of(actor: Actor, data: Value) -> Value {
    let body = EventBody::from_parts(EventKind::UserMessage, data).unwrap();
    let event = Event {
        seq: 1,
        thread_id: thread_id(),
        at: Timestamp::from_second(1_800_000_001).unwrap(),
        actor,
        body,
    };
    let mut projector = orch_agui_projection::Projector::new(meta());
    let frames = projector.apply(&event, orch_agui_projection::Audience::Viewer);
    let start = frames
        .iter()
        .find(|f| matches!(f.event, orch_agui_proto::Event::TextMessageStart(_)))
        .expect("a message start");
    serde_json::to_value(&start.event).unwrap()
}

fn person() -> Actor {
    Actor::user(&UserId::new("alice@example.com"))
}

#[test]
fn a_message_a_person_typed_has_no_kind_member_and_reads_as_user() {
    let start = start_of(person(), json!({"text": "hello"}));
    // the default has no member, as the chat has no origin: no kind reads as `user`
    assert!(start["metadata"].get("vymalo.kind").is_none(), "{start}");
    assert!(start["metadata"].get("vymalo.source").is_none(), "{start}");
}

#[test]
fn a_message_the_log_marks_as_a_github_delivery_is_a_background_notification() {
    let start = start_of(
        person(),
        json!({"text": "GitHub: an issue", "source": "notification"}),
    );
    assert_eq!(start["metadata"]["vymalo.kind"], "background", "{start}");
    assert_eq!(
        start["metadata"]["vymalo.source"], "notification",
        "{start}"
    );
}

#[test]
fn a_task_result_is_background_and_says_so() {
    let start = start_of(person(), json!({"text": "done", "source": "task_result"}));
    assert_eq!(start["metadata"]["vymalo.kind"], "background", "{start}");
    assert_eq!(start["metadata"]["vymalo.source"], "task_result", "{start}");
}

#[test]
fn an_old_message_whose_actor_is_an_agent_reads_as_a_background_actor_message() {
    let start = start_of(
        Actor::agent(&AgentId::new("plain"), None),
        json!({"text": "from another agent"}),
    );
    assert_eq!(start["metadata"]["vymalo.kind"], "background", "{start}");
    assert_eq!(start["metadata"]["vymalo.source"], "actor", "{start}");
}
