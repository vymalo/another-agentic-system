//! A team's checkpoint that waits for the person (ADR 0074 decision 11, amended 2026-12-13): the
//! `vymalo.checkpoint` card, the interrupt with reason `checkpoint`, and the card again when it is
//! answered or replaced.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{ACTIVITY_CHECKPOINT, Audience, Frame, Projector};
use orch_agui_proto::testkit::assert_conforms;
use orch_agui_proto::{Event as Agui, RunFinishedOutcome};
use orch_core::{
    Actor, AgentId, CheckpointDecision, Event, EventBody, GatePolicy, HandoffProposedData,
    MemberName, TeamCheckpointData, ThreadState, ThreadStateData, Timestamp, UserId,
    UserMessageData,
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

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn state(seq: i64, state: ThreadState) -> Event {
    event(
        seq,
        Actor::system(),
        EventBody::ThreadState(ThreadStateData { state }),
    )
}

fn asked(seq: i64, number: u32, reason: &str) -> Event {
    event(
        seq,
        Actor::agent(&AgentId::new("coder"), None),
        EventBody::TeamCheckpoint(TeamCheckpointData {
            member: name("coder-a"),
            reason: Some(reason.to_owned()),
            checkpoint: number,
            decision: None,
        }),
    )
}

fn answered(seq: i64) -> Event {
    event(
        seq,
        person(),
        EventBody::TeamCheckpoint(TeamCheckpointData {
            member: name("coder-a"),
            reason: None,
            checkpoint: 0,
            decision: Some(CheckpointDecision::Continue),
        }),
    )
}

/// The person's message, a checkpoint a member asked for, and the thread that blocks on it.
fn waiting() -> Vec<Event> {
    vec![
        event(
            1,
            person(),
            EventBody::UserMessage(UserMessageData::new("build it")),
        ),
        asked(2, 1, "review the plan <b>first</b>"),
        state(3, ThreadState::Blocked),
    ]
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
            Agui::ActivitySnapshot(a) if a.activity_type == ACTIVITY_CHECKPOINT => Some(json!({
                "id": a.message_id, "replace": a.replace, "content": a.content
            })),
            _ => None,
        })
        .collect()
}

#[test]
fn a_checkpoint_that_waits_is_a_pending_card_and_an_interrupt_with_reason_checkpoint() {
    let frames = project(&waiting());
    assert_eq!(
        cards(&frames),
        vec![json!({
            "id": "checkpoint-1",
            "replace": true,
            "content": {
                "checkpoint": 1, "member": "coder-a",
                "reason": "review the plan <b>first</b>",
                "state": "pending", "at": "2026-01-01T00:00:02Z"
            }
        })]
    );
    let Some(Agui::RunFinished(done)) = frames.last().map(|f| &f.event) else {
        panic!("the stream does not end in RUN_FINISHED");
    };
    let Some(RunFinishedOutcome::Interrupt { interrupts }) = &done.outcome else {
        panic!("not an interrupt: {:?}", done.outcome);
    };
    let [interrupt] = interrupts.as_slice() else {
        panic!("not one interrupt");
    };
    assert_eq!(interrupt.id.as_str(), "int-2");
    assert_eq!(interrupt.reason, "checkpoint");
    // The words are the core's, a name only: never the reason, which is the member's text.
    assert_eq!(
        interrupt.message.as_deref(),
        Some("@coder-a asked for a checkpoint")
    );
    assert!(interrupt.response_schema.is_none());
    assert!(interrupt.metadata.is_none());
}

#[test]
fn an_answer_says_the_same_card_again_and_the_run_waits_for_the_thread_state_that_follows() {
    let mut log = waiting();
    log.push(answered(4));
    let frames = project(&log);
    let said = cards(&frames);
    assert_eq!(said.len(), 2);
    assert_eq!(said[1]["id"], "checkpoint-1");
    assert_eq!(said[1]["content"]["state"], "continued");
    assert_eq!(said[1]["content"]["decision"], json!({"kind": "continue"}));
    assert_eq!(said[1]["content"]["reason"], "review the plan <b>first</b>");
    assert_eq!(said[1]["content"]["at"], "2026-01-01T00:00:04Z");
    assert!(!matches!(
        frames.last().map(|f| &f.event),
        Some(Agui::RunFinished(_) | Agui::RunError(_))
    ));
    // The answer starts no turn: the thread is done, and the run ends in success.
    log.push(state(5, ThreadState::Done));
    let frames = project(&log);
    let Some(Agui::RunFinished(done)) = frames.last().map(|f| &f.event) else {
        panic!("no RUN_FINISHED");
    };
    assert_eq!(done.outcome, Some(RunFinishedOutcome::success()));
}

#[test]
fn a_message_of_the_person_a_later_checkpoint_and_a_hand_off_each_supersede_the_card() {
    // the person writes
    let mut log = waiting();
    log.push(event(
        4,
        person(),
        EventBody::UserMessage(UserMessageData::new("never mind")),
    ));
    let said = cards(&project(&log));
    assert_eq!(said.len(), 2);
    assert_eq!(said[1]["content"]["state"], "superseded");
    // an answer that comes after finds nothing waiting and says nothing
    log.push(answered(5));
    assert_eq!(cards(&project(&log)).len(), 2);

    // another checkpoint
    let mut log = waiting();
    log.push(asked(4, 2, "again"));
    let said = cards(&project(&log));
    let states: Vec<_> = said
        .iter()
        .map(|c| {
            (
                c["id"].as_str().unwrap().to_owned(),
                c["content"]["state"].clone(),
            )
        })
        .collect();
    assert_eq!(
        states,
        [
            ("checkpoint-1".to_owned(), json!("pending")),
            ("checkpoint-1".to_owned(), json!("superseded")),
            ("checkpoint-2".to_owned(), json!("pending")),
        ]
    );

    // a hand-off
    let mut log = waiting();
    log.push(event(
        4,
        Actor::agent(&AgentId::new("coder"), None),
        EventBody::HandoffProposed(HandoffProposedData {
            from: name("lead"),
            to: vec![name("coder-b")],
            proposal: 1,
            note: None,
            auto_after: None,
            expires_after: None,
            used: 0,
        }),
    ));
    let said = cards(&project(&log));
    assert_eq!(said.last().unwrap()["content"]["state"], "superseded");
}

#[test]
fn a_checkpoint_asked_while_the_turn_runs_is_in_the_run_and_the_interrupt_waits_for_the_block() {
    // the tool writes it mid-turn: the thread works, then the end of the turn blocks it
    let log = vec![
        event(
            1,
            person(),
            EventBody::UserMessage(UserMessageData::new("build it")),
        ),
        state(2, ThreadState::Working),
        asked(3, 1, "look"),
    ];
    let frames = project(&log);
    assert_eq!(cards(&frames).len(), 1);
    assert!(!matches!(
        frames.last().map(|f| &f.event),
        Some(Agui::RunFinished(_) | Agui::RunError(_))
    ));
    let mut log = log;
    log.push(state(4, ThreadState::Blocked));
    let frames = project(&log);
    let Some(Agui::RunFinished(done)) = frames.last().map(|f| &f.event) else {
        panic!("no RUN_FINISHED");
    };
    assert!(matches!(
        &done.outcome,
        Some(RunFinishedOutcome::Interrupt { interrupts }) if interrupts[0].reason == "checkpoint"
    ));
}

#[test]
fn a_checkpoint_written_before_numbers_is_numbered_by_the_log() {
    let mut log = vec![waiting().remove(0), asked(2, 0, "")];
    log.push(state(3, ThreadState::Blocked));
    let said = cards(&project(&log));
    assert_eq!(said[0]["id"], "checkpoint-1");
    assert_eq!(said[0]["content"]["reason"], "");
}
