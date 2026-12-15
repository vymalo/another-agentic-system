//! An imported conversation (`thread_imported`, `thread-import/v1`) in the projection: one run of its own that
//! says each turn as a text message (a person's as `user`, an agent's as `assistant`) with the metadata
//! `imported: true`, then the snapshot and the end. The words are plain text. The next message of the person
//! starts the first job.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{Audience, Frame, Projector};
use orch_core::{
    Actor, Event, EventBody, ImportedRole, ImportedTurn, ThreadImportedData, Timestamp, UserId,
    UserMessageData,
};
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

fn alice() -> UserId {
    UserId::new("alice@example.com")
}

fn imported() -> Event {
    ev(
        1,
        Actor::user(&alice()),
        EventBody::ThreadImported(ThreadImportedData {
            source: "export".to_owned(),
            title: "Old chat".to_owned(),
            turns: vec![
                ImportedTurn {
                    role: ImportedRole::Person,
                    name: None,
                    text: "fix <b>it</b>".to_owned(),
                    at: Some("2026-12-14T10:00:00Z".to_owned()),
                },
                ImportedTurn {
                    role: ImportedRole::Agent,
                    name: Some("coder".to_owned()),
                    text: "done".to_owned(),
                    at: None,
                },
            ],
            omitted: 0,
            cut: 0,
            truncated: false,
        }),
    )
}

fn project(events: &[Event]) -> Vec<Vec<Frame>> {
    let mut projector = Projector::new(meta());
    let mut checker = verify::Checker::new();
    events
        .iter()
        .map(|e| {
            let frames = projector.apply(e, Audience::Viewer);
            checker
                .feed_frames(&frames)
                .unwrap_or_else(|why| panic!("seq {}: {why}", e.seq));
            frames
        })
        .collect()
}

#[test]
fn an_import_is_one_run_of_messages_that_say_they_are_imported_and_ends_done() {
    let per_event = project(&[imported()]);
    let said = lines(&per_event[0]);
    assert_eq!(said.first().map(String::as_str), Some("RUN_STARTED run-1"));
    assert!(said.iter().any(|l| l.contains("fix <b>it</b>")), "{said:?}");
    assert!(said.iter().any(|l| l.contains("done")), "{said:?}");
    assert!(said.iter().any(|l| l == "STATE_SNAPSHOT done"), "{said:?}");
    assert!(
        said.last().unwrap().starts_with("RUN_FINISHED run-1"),
        "{said:?}"
    );
    let starts: Vec<_> = per_event[0]
        .iter()
        .filter_map(|f| match &f.event {
            orch_agui_proto::Event::TextMessageStart(s) => Some(s.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(starts.len(), 2);
    assert_eq!(starts[0].message_id.to_string(), "imported-1-0");
    assert_eq!(
        starts[0].base.metadata.as_ref().unwrap()["imported"],
        serde_json::json!(true)
    );
    assert_eq!(
        starts[1].base.metadata.as_ref().unwrap()["name"],
        serde_json::json!("coder")
    );
}

#[test]
fn the_next_message_after_an_import_is_a_valid_stream() {
    let log = [
        imported(),
        ev(
            2,
            Actor::user(&alice()),
            EventBody::UserMessage(UserMessageData::new("go on")),
        ),
    ];
    let per_event = project(&log);
    assert_eq!(per_event.len(), 2);
}
