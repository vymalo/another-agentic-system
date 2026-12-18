//! A thread of comments says itself on the stream (`vymalo.comment`): one card under `comment-<root>`,
//! `replace: true`, with ids and counts and never a word of the comment, who changed it in the frame's
//! metadata, and a change before any run still opens and closes one.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{ACTIVITY_COMMENT, Audience, Frame, Projector};
use orch_agui_proto::Event as Agui;
use orch_agui_proto::testkit::assert_conforms;
use orch_core::{
    Actor, AgentId, CommentChange, CommentChangedData, Event, EventBody, GatePolicy, ThreadState,
    ThreadStateData, Timestamp, UserId, UserMessageData,
};
use serde_json::{Value, json};
use support::log::{meta_under, thread_id};
use support::verify;

fn event(seq: i64, actor: Actor, body: EventBody) -> Event {
    Event {
        seq,
        thread_id: thread_id(),
        at: format!("2026-01-01T00:00:{seq:02}Z")
            .parse::<Timestamp>()
            .unwrap(),
        actor,
        body,
    }
}

fn person() -> Actor {
    Actor::user(&UserId::new("alice@example.com"))
}

fn changed(seq: i64, by: Actor, change: CommentChange, replies: u32, resolved: bool) -> Event {
    event(
        seq,
        by,
        EventBody::CommentChanged(CommentChangedData {
            root: "r1".into(),
            comment: "c9".into(),
            change,
            message_id: "m-1".into(),
            replies,
            resolved,
        }),
    )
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

fn cards(frames: &[Frame]) -> Vec<Value> {
    frames
        .iter()
        .filter_map(|f| match &f.event {
            Agui::ActivitySnapshot(a) if a.activity_type == ACTIVITY_COMMENT => Some(json!({
                "id": a.message_id, "replace": a.replace, "content": a.content,
                "by": a.base.metadata.as_ref().map(|m| Value::Object(m.clone().into_iter().collect()))
            })),
            _ => None,
        })
        .collect()
}

fn log(rest: Vec<Event>) -> Vec<Event> {
    let mut all = vec![
        event(
            1,
            person(),
            EventBody::UserMessage(UserMessageData::new("build it")),
        ),
        event(
            2,
            Actor::system(),
            EventBody::ThreadState(ThreadStateData {
                state: ThreadState::Done,
            }),
        ),
    ];
    all.extend(rest);
    all
}

#[test]
fn a_change_is_one_replacing_card_with_ids_and_counts_and_no_text() {
    let frames = project(&log(vec![changed(
        3,
        person(),
        CommentChange::Created,
        0,
        false,
    )]));
    let said = cards(&frames);
    assert_eq!(said.len(), 1);
    assert_eq!(said[0]["id"], "comment-r1");
    assert_eq!(said[0]["replace"], true);
    assert_eq!(
        said[0]["content"],
        json!({
            "rootId": "r1", "commentId": "c9", "change": "created", "messageId": "m-1",
            "replies": 0, "resolved": false, "at": "2026-01-01T00:00:03Z"
        })
    );
}

#[test]
fn the_same_card_says_each_later_change_and_who_made_it() {
    let frames = project(&log(vec![
        changed(3, person(), CommentChange::Created, 0, false),
        changed(
            4,
            Actor::agent(&AgentId::new("coder"), None),
            CommentChange::Created,
            1,
            false,
        ),
        changed(5, person(), CommentChange::Resolved, 1, true),
        changed(6, person(), CommentChange::Reopened, 1, false),
        changed(7, person(), CommentChange::Deleted, 0, false),
    ]));
    let said = cards(&frames);
    let words: Vec<&str> = said
        .iter()
        .map(|c| c["content"]["change"].as_str().unwrap())
        .collect();
    assert_eq!(
        words,
        ["created", "created", "resolved", "reopened", "deleted"]
    );
    assert!(said.iter().all(|c| c["id"] == "comment-r1"));
    assert_eq!(said[2]["content"]["resolved"], true);
    let by = said[1]["by"].to_string();
    assert!(by.contains("coder"), "{by}");
}

#[test]
fn a_comment_before_any_run_opens_one() {
    let frames = project(&[changed(1, person(), CommentChange::Created, 0, false)]);
    assert_eq!(cards(&frames).len(), 1);
    let started = frames
        .iter()
        .position(|f| matches!(f.event, Agui::RunStarted(_)))
        .expect("a run opened for the card");
    let card = frames
        .iter()
        .position(|f| matches!(&f.event, Agui::ActivitySnapshot(a) if a.activity_type == ACTIVITY_COMMENT))
        .unwrap();
    assert!(started < card, "the card is said inside a run");
}
