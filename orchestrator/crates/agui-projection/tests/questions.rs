//! Questions (`questions/v1`, ADR 0129): the interrupt of a pause carries the agent's set and a
//! response schema generated from it, a pause with no set carries the one `text` question, and the
//! view hands the same set to `translate`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{Audience, Frame, Projector, ThreadView};
use orch_agui_proto::testkit::assert_conforms;
use orch_agui_proto::{Event as Agui, RunFinishedOutcome};
use orch_core::{
    Actor, AgentId, AgentStatus, AgentStatusData, Event, EventBody, GatePolicy, QuestionsAskedData,
    ThreadState, ThreadStateData, Timestamp, UserId, UserMessageData,
};
use serde_json::{Value, json};
use support::log::{meta_under, thread_id};
use support::verify;

fn event(seq: i64, actor: Actor, body: EventBody) -> Event {
    Event {
        seq,
        thread_id: thread_id(),
        at: "2026-01-01T00:00:00Z".parse::<Timestamp>().unwrap(),
        actor,
        body,
    }
}

fn agent() -> Actor {
    Actor::agent(&AgentId::new("coder"), None)
}

fn set() -> Value {
    json!({
        "v": 1, "askId": "ask-7", "title": "Before I book",
        "questions": [
            {"id": "venue", "kind": "single", "prompt": "Which venue?", "description": "Why I ask",
             "options": [{"id": "a", "label": "Ilomba"}, {"id": "b", "label": "Framotel"}]}
        ]
    })
}

/// A user message, optionally the set, then the pause: `input_required` and `blocked`.
fn paused(with_set: bool) -> Vec<Event> {
    let mut log = vec![event(
        1,
        Actor::user(&UserId::new("alice@example.com")),
        EventBody::UserMessage(UserMessageData::new("book it")),
    )];
    let mut seq = 2;
    if with_set {
        log.push(event(
            seq,
            agent(),
            EventBody::QuestionsAsked(QuestionsAskedData::from_value(&set()).unwrap()),
        ));
        seq += 1;
    }
    log.push(event(
        seq,
        agent(),
        EventBody::AgentStatus(AgentStatusData {
            network_tier: None,
            status: AgentStatus::InputRequired,
            detail: Some("Which venue?".into()),
            tier: None,
        }),
    ));
    log.push(event(
        seq + 1,
        Actor::system(),
        EventBody::ThreadState(ThreadStateData {
            state: ThreadState::Blocked,
        }),
    ));
    log
}

fn project(events: &[Event]) -> (Projector, Vec<Frame>) {
    let mut projector = Projector::new(meta_under(GatePolicy::default()));
    let frames: Vec<Frame> = events
        .iter()
        .flat_map(|e| projector.apply(e, Audience::Viewer))
        .collect();
    for frame in &frames {
        assert_conforms(&frame.event);
    }
    verify::check(&frames).unwrap();
    (projector, frames)
}

fn interrupt(frames: &[Frame]) -> orch_agui_proto::Interrupt {
    frames
        .iter()
        .rev()
        .find_map(|f| match &f.event {
            Agui::RunFinished(done) => match &done.outcome {
                Some(RunFinishedOutcome::Interrupt { interrupts }) => interrupts.first().cloned(),
                _ => None,
            },
            _ => None,
        })
        .expect("the run ends in an interrupt")
}

#[test]
fn the_interrupt_carries_the_set_and_a_schema_generated_from_it() {
    let (_, frames) = project(&paused(true));
    let i = interrupt(&frames);
    assert_eq!(i.reason, "input_required");
    assert_eq!(i.message.as_deref(), Some("Which venue?"));
    let metadata = i.metadata.expect("metadata");
    assert_eq!(metadata["vymalo.questions"]["askId"], "ask-7");
    assert_eq!(
        metadata["vymalo.questions"]["questions"][0]["prompt"],
        "Which venue?"
    );
    // the schema is the crate's: each entry takes the prompt as its title and the description
    let schema = Value::Object(i.response_schema.expect("a response schema"));
    assert!(schema["oneOf"].is_array(), "answered or not now: {schema}");
    let text = schema.to_string();
    assert!(text.contains("Which venue?"), "{text}");
    assert!(text.contains("Why I ask"), "{text}");
    assert!(
        !text.contains("\"required\":[\"text\"]"),
        "the {{text}} schema is gone"
    );
}

#[test]
fn a_pause_with_no_set_is_one_required_text_question() {
    let (_, frames) = project(&paused(false));
    let i = interrupt(&frames);
    let set = &i.metadata.expect("metadata")["vymalo.questions"];
    assert_eq!(set["askId"], i.id.as_str(), "the set is for this pause");
    assert_eq!(set["intro"], "Which venue?");
    assert_eq!(set["questions"][0]["id"], "answer");
    assert_eq!(set["questions"][0]["kind"], "text");
    assert!(i.response_schema.is_some());
}

#[test]
fn the_view_hands_the_open_set_to_translate() {
    let (projector, frames) = project(&paused(true));
    let i = interrupt(&frames);
    let ThreadView::Known(known) = projector.view(&UserId::new("alice@example.com")) else {
        panic!("a known thread");
    };
    let (id, set) = *known.open_questions.expect("an open set");
    assert_eq!(id, i.id.as_str());
    assert_eq!(set.ask_id, "ask-7");
    // a thread that is not blocked has none
    let mut after = paused(true);
    after.push(event(
        9,
        Actor::user(&UserId::new("alice@example.com")),
        EventBody::UserMessage(UserMessageData::new("anything")),
    ));
    let (projector, _) = project(&after);
    let ThreadView::Known(known) = projector.view(&UserId::new("alice@example.com")) else {
        panic!()
    };
    assert!(known.open_questions.is_none());
}
