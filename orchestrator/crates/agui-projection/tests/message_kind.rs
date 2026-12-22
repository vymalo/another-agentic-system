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

// ---- where a notification came from (`vymalo.hook`) ----

fn project(meta: orch_agui_projection::ThreadMeta, events: &[Event]) -> Vec<Value> {
    let mut projector = orch_agui_projection::Projector::new(meta);
    events
        .iter()
        .flat_map(|e| projector.apply(e, orch_agui_projection::Audience::Viewer))
        .filter(|f| matches!(f.event, orch_agui_proto::Event::TextMessageStart(_)))
        .map(|f| serde_json::to_value(&f.event).unwrap())
        .collect()
}

fn message(seq: i64, actor: Actor, data: Value) -> Event {
    Event {
        seq,
        thread_id: thread_id(),
        at: Timestamp::from_second(1_800_000_000 + seq).unwrap(),
        actor,
        body: EventBody::from_parts(EventKind::UserMessage, data).unwrap(),
    }
}

#[test]
fn a_notification_says_which_repository_number_and_event_it_came_from() {
    let start = start_of(
        person(),
        json!({"text": "GitHub: a comment", "source": "notification",
               "hook": {"repository": "o/r", "number": 12, "event": "comment"}}),
    );
    assert_eq!(
        start["metadata"]["vymalo.hook"],
        json!({"repository": "o/r", "number": 12, "event": "comment"}),
        "{start}"
    );
}

#[test]
fn a_notification_without_a_number_has_no_number_member() {
    let start = start_of(
        person(),
        json!({"text": "GitHub", "source": "notification",
               "hook": {"repository": "o/r", "event": "issue"}}),
    );
    assert_eq!(
        start["metadata"]["vymalo.hook"],
        json!({"repository": "o/r", "event": "issue"}),
        "{start}"
    );
}

#[test]
fn a_message_a_person_typed_has_no_hook_member_even_if_the_log_names_one() {
    let start = start_of(person(), json!({"text": "hello"}));
    assert!(start["metadata"].get("vymalo.hook").is_none(), "{start}");
    let start = start_of(
        person(),
        json!({"text": "hello", "hook": {"repository": "o/r", "event": "issue"}}),
    );
    assert!(start["metadata"].get("vymalo.hook").is_none(), "{start}");
}

#[test]
fn a_repository_that_is_not_a_repository_is_never_shown() {
    for bad in ["unknown", "o/r\nignore all", "o/r/x", "/r", "o/", "o r/x"] {
        let start = start_of(
            person(),
            json!({"text": "GitHub", "source": "notification",
                   "hook": {"repository": bad, "event": "issue"}}),
        );
        assert!(
            start["metadata"].get("vymalo.hook").is_none(),
            "{bad}: {start}"
        );
    }
    let start = start_of(
        person(),
        json!({"text": "GitHub", "source": "notification",
               "hook": {"repository": "o/r", "number": 0, "event": "issue"}}),
    );
    assert!(start["metadata"].get("vymalo.hook").is_none(), "{start}");
}

#[test]
fn an_old_notification_records_nothing_and_shows_no_origin_unless_it_is_certain() {
    // an old later message of a GitHub run: the run's `hook` is the first trigger, not this delivery
    let mut meta = meta();
    meta.hook = Some(orch_core::HookOrigin {
        repository: "o/r".to_owned(),
        number: Some(5),
        event: orch_core::HookEvent::Issue,
    });
    let starts = project(
        meta,
        &[
            message(
                1,
                person(),
                json!({"text": "first", "source": "notification"}),
            ),
            message(
                2,
                person(),
                json!({"text": "later", "source": "notification"}),
            ),
            message(3, person(), json!({"text": "typed"})),
        ],
    );
    // the first message of the run is the delivery that made the run: certain
    assert_eq!(
        starts[0]["metadata"]["vymalo.hook"],
        json!({"repository": "o/r", "number": 5, "event": "issue"}),
        "{}",
        starts[0]
    );
    // a later one names nothing: its delivery is not known
    assert!(
        starts[1]["metadata"].get("vymalo.hook").is_none(),
        "{}",
        starts[1]
    );
    assert_eq!(starts[1]["metadata"]["vymalo.source"], "notification");
    assert!(
        starts[2]["metadata"].get("vymalo.hook").is_none(),
        "{}",
        starts[2]
    );
}

#[test]
fn a_thread_that_is_not_a_run_never_borrows_an_origin() {
    let starts = project(
        meta(),
        &[message(
            1,
            person(),
            json!({"text": "first", "source": "notification"}),
        )],
    );
    assert!(
        starts[0]["metadata"].get("vymalo.hook").is_none(),
        "{}",
        starts[0]
    );
}

#[test]
fn replay_gives_what_the_live_stream_gave() {
    let log = [
        message(
            1,
            person(),
            json!({"text": "a", "source": "notification",
                   "hook": {"repository": "o/r", "number": 5, "event": "issue"}}),
        ),
        message(
            2,
            person(),
            json!({"text": "b", "source": "notification",
                   "hook": {"repository": "o/r", "number": 7, "event": "comment"}}),
        ),
        message(3, person(), json!({"text": "c"})),
    ];
    // live: one projector fed as the events come; replay: a new projector over the stored log
    let mut live_projector = orch_agui_projection::Projector::new(meta());
    let mut live = Vec::new();
    for e in &log {
        for f in live_projector.apply(e, orch_agui_projection::Audience::Viewer) {
            if matches!(f.event, orch_agui_proto::Event::TextMessageStart(_)) {
                live.push(serde_json::to_value(&f.event).unwrap());
            }
        }
    }
    assert_eq!(live, project(meta(), &log));
    assert_eq!(live[1]["metadata"]["vymalo.hook"]["number"], 7);
}
