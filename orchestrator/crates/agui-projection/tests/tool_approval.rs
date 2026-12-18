//! The ask of a tool's approval (`approvals/v1`, ADR 0135): one `CUSTOM` `vymalo.approval` in the
//! run, the pause of the same turn still ends as an interrupt, and an answer says nothing yet.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{Audience, CUSTOM_APPROVAL, Frame, Projector};
use orch_agui_proto::testkit::assert_conforms;
use orch_agui_proto::{Event as Agui, RunFinishedOutcome};
use orch_core::{
    Actor, AgentId, AgentStatus, AgentStatusData, Event, EventBody, GatePolicy, ThreadState,
    ThreadStateData, Timestamp, ToolApprovalAnswered, ToolApprovalAsked, ToolApprovalBy,
    ToolApprovalDecision, UserId, UserMessageData,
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

fn ask() -> ToolApprovalAsked {
    ToolApprovalAsked::new(
        "call-1",
        "write_file",
        "Write notes.md?",
        json!({"path": "notes.md"}).as_object().cloned(),
        true,
    )
    .unwrap()
}

/// A message, the ask, then the pause: `input_required` and `blocked`.
fn paused(answered: bool) -> Vec<Event> {
    let mut log = vec![
        event(
            1,
            Actor::user(&UserId::new("alice@example.com")),
            EventBody::UserMessage(UserMessageData::new("write the notes")),
        ),
        event(2, agent(), EventBody::ToolApprovalAsked(ask())),
        event(
            3,
            agent(),
            EventBody::AgentStatus(AgentStatusData {
                status: AgentStatus::InputRequired,
                detail: Some("Write notes.md?".into()),
                tier: None,
            }),
        ),
        event(
            4,
            Actor::system(),
            EventBody::ThreadState(ThreadStateData {
                state: ThreadState::Blocked,
            }),
        ),
    ];
    if answered {
        log.push(event(
            5,
            Actor::user(&UserId::new("alice@example.com")),
            EventBody::ToolApprovalAnswered(
                ToolApprovalAnswered::new(
                    "call-1",
                    ToolApprovalDecision::Allow,
                    ToolApprovalBy::Person,
                )
                .unwrap(),
            ),
        ));
    }
    log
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

fn approvals(frames: &[Frame]) -> Vec<&orch_agui_proto::CustomEvent> {
    frames
        .iter()
        .filter_map(|f| match &f.event {
            Agui::Custom(c) if c.name == CUSTOM_APPROVAL => Some(c),
            _ => None,
        })
        .collect()
}

#[test]
fn an_ask_is_one_custom_event_with_the_events_data_and_its_time() {
    let frames = project(&paused(false));
    let found = approvals(&frames);
    let [custom] = found.as_slice() else {
        panic!("not one vymalo.approval");
    };
    assert_eq!(custom.name, "vymalo.approval");
    assert_eq!(
        custom.value,
        json!({
            "callId": "call-1", "tool": "write_file", "question": "Write notes.md?",
            "arguments": {"path": "notes.md"}, "argumentsCut": true,
            "at": "2026-01-01T00:00:00Z"
        })
    );
}

#[test]
fn the_pause_of_the_same_turn_still_ends_the_run_as_an_interrupt() {
    let frames = project(&paused(false));
    let interrupted = frames.iter().rev().find_map(|f| match &f.event {
        Agui::RunFinished(done) => Some(matches!(
            &done.outcome,
            Some(RunFinishedOutcome::Interrupt { .. })
        )),
        _ => None,
    });
    assert_eq!(interrupted, Some(true));
}

#[test]
fn an_answer_says_nothing_yet() {
    let without = project(&paused(false));
    let with = project(&paused(true));
    let said = |frames: &[Frame]| -> Vec<Value> {
        frames
            .iter()
            .map(|f| serde_json::to_value(&f.event).unwrap())
            .collect()
    };
    assert_eq!(said(&with), said(&without));
    assert_eq!(approvals(&with).len(), 1);
}

/// After an answer the agent may finish before it writes a status of working (a quick run is read whole): its words, then the
/// completed status that says the same, are one message, not two.
#[test]
fn the_words_after_an_answer_are_said_once_when_no_working_status_came_between() {
    let mut log = paused(true);
    log.push(event(
        6,
        agent(),
        EventBody::AgentMessage(orch_core::AgentMessageData::plain("m1", "All done.")),
    ));
    log.push(event(
        7,
        agent(),
        EventBody::AgentStatus(AgentStatusData {
            status: AgentStatus::Completed,
            detail: Some("All done.".into()),
            tier: None,
        }),
    ));
    log.push(event(
        8,
        Actor::system(),
        EventBody::ThreadState(ThreadStateData {
            state: ThreadState::Done,
        }),
    ));
    let frames = project(&log);
    let said = frames
        .iter()
        .filter(|f| matches!(&f.event, Agui::TextMessageContent(c) if c.delta == "All done."))
        .count();
    assert_eq!(said, 1, "the answer is said once");
}
