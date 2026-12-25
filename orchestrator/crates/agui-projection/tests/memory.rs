//! Memory on the stream (ADR 0091): the thread's switch is `thread.memory` in every snapshot, and a note an agent
//! saved or forgot is one replacing card, `vymalo.memory`, with its id and never a word of it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{ACTIVITY_MEMORY, Audience, Frame, Projector};
use orch_agui_proto::Event as Agui;
use orch_agui_proto::testkit::assert_conforms;
use orch_core::{
    Actor, AgentId, Event, EventBody, GatePolicy, MemoryNotedData, MemorySwitchedData, NoteChange,
    ThreadState, ThreadStateData, Timestamp, UserId, UserMessageData,
};
use serde_json::{Value, json};
use support::log::{meta_under, thread_id};
use support::verify;

fn log(rest: Vec<(Actor, EventBody)>) -> Vec<Event> {
    let person = Actor::user(&UserId::new("alice@example.com"));
    let mut all = vec![
        (
            person,
            EventBody::UserMessage(UserMessageData::new("hello")),
        ),
        (
            Actor::system(),
            EventBody::ThreadState(ThreadStateData {
                state: ThreadState::Done,
            }),
        ),
    ];
    all.extend(rest);
    all.into_iter()
        .zip(1..)
        .map(|((actor, body), seq)| Event {
            seq,
            thread_id: thread_id(),
            at: format!("2026-01-01T00:00:{seq:02}Z")
                .parse::<Timestamp>()
                .unwrap(),
            actor,
            body,
        })
        .collect()
}

fn project(events: &[Event]) -> Vec<Frame> {
    let mut projector = Projector::new(meta_under(GatePolicy::default()));
    let frames: Vec<Frame> = events
        .iter()
        .flat_map(|e| projector.apply(e, Audience::Viewer))
        .collect();
    for frame in &frames {
        assert_conforms(&frame.event);
    }
    verify::check(&frames).unwrap();
    frames
}

fn switch(on: bool) -> (Actor, EventBody) {
    (
        Actor::user(&UserId::new("alice@example.com")),
        EventBody::MemorySwitched(MemorySwitchedData { on }),
    )
}

fn noted(note: &str, change: NoteChange) -> (Actor, EventBody) {
    (
        Actor::agent(&AgentId::new("coder"), None),
        EventBody::MemoryNoted(MemoryNotedData {
            note: note.to_owned(),
            change,
        }),
    )
}

/// `thread.memory` of the last snapshot the stream said.
fn last_switch(frames: &[Frame]) -> Option<Value> {
    frames
        .iter()
        .rev()
        .find_map(|f| match &f.event {
            Agui::StateSnapshot(s) => Some(s.snapshot["thread"].get("memory").cloned()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn every_snapshot_says_the_switch_while_it_is_on() {
    assert_eq!(last_switch(&project(&log(vec![]))), None);
    let on = project(&log(vec![switch(true)]));
    assert_eq!(last_switch(&on), Some(json!(true)));
    let off = project(&log(vec![switch(true), switch(false)]));
    assert_eq!(last_switch(&off), None);
}

#[test]
fn a_note_is_one_replacing_card_with_its_id_and_who_did_it() {
    let frames = project(&log(vec![
        noted("m-1", NoteChange::Saved),
        noted("m-1", NoteChange::Forgotten),
    ]));
    let cards: Vec<Value> = frames
        .iter()
        .filter_map(|f| match &f.event {
            Agui::ActivitySnapshot(a) if a.activity_type == ACTIVITY_MEMORY => Some(json!({
                "id": a.message_id, "replace": a.replace, "content": a.content,
                "by": a.base.metadata.as_ref().map(|m| Value::Object(m.clone().into_iter().collect()))
            })),
            _ => None,
        })
        .collect();
    assert_eq!(cards.len(), 2);
    for card in &cards {
        assert_eq!(card["id"], "memory-m-1");
        assert_eq!(card["replace"], true);
        assert!(card["by"].to_string().contains("coder"), "{card}");
    }
    assert_eq!(
        cards[0]["content"],
        json!({"noteId": "m-1", "change": "saved", "at": "2026-01-01T00:00:03Z"})
    );
    assert_eq!(cards[1]["content"]["change"], "forgotten");
}
