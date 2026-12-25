//! The ask of a tool's approval (`approvals/v1`, ADR 0135): one `CUSTOM` `vymalo.approval` in the
//! run, the pause of the same turn still ends as an interrupt, and an answer is one `CUSTOM`
//! `vymalo.approvalAnswered` that ends that wait.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{
    Audience, CUSTOM_APPROVAL, CUSTOM_APPROVAL_ANSWERED, Connect, Follow, Frame, Projector,
};
use orch_agui_proto::testkit::assert_conforms;
use orch_agui_proto::{Event as Agui, RunFinishedOutcome};
use orch_core::{
    Actor, AgentId, AgentStatus, AgentStatusData, ErrorData, Event, EventBody, GatePolicy,
    ThreadState, ThreadStateData, Timestamp, ToolApprovalAnswered, ToolApprovalAsked,
    ToolApprovalBy, ToolApprovalDecision, UserId, UserMessageData,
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
                network_tier: None,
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
fn an_answer_is_one_custom_event_in_the_run_that_continues_the_task() {
    let frames = project(&paused(true));
    let found: Vec<_> = frames
        .iter()
        .filter_map(|f| match &f.event {
            Agui::Custom(c) if c.name == CUSTOM_APPROVAL_ANSWERED => Some(c),
            _ => None,
        })
        .collect();
    let [custom] = found.as_slice() else {
        panic!("not one vymalo.approvalAnswered: {frames:?}");
    };
    assert_eq!(custom.name, "vymalo.approvalAnswered");
    assert_eq!(
        custom.value,
        json!({
            "callId": "call-1", "decision": {"type": "allow"}, "by": "person",
            "at": "2026-01-01T00:00:00Z"
        })
    );
    // the pause ended on its interrupt, and the run the answer opened still runs
    assert_eq!(ends(&frames), [["int-3"]]);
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
fn an_answer_changes_nothing_of_what_was_said_before_it() {
    let without = project(&paused(false));
    let with = project(&paused(true));
    let said = |frames: &[Frame]| -> Vec<Value> {
        frames
            .iter()
            .map(|f| serde_json::to_value(&f.event).unwrap())
            .collect()
    };
    assert!(said(&with).starts_with(&said(&without)));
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
            network_tier: None,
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

fn status(seq: i64, status: AgentStatus) -> Event {
    event(
        seq,
        agent(),
        EventBody::AgentStatus(AgentStatusData {
            network_tier: None,
            status,
            detail: Some("Write notes.md?".into()),
            tier: None,
        }),
    )
}

fn state(seq: i64, state: ThreadState) -> Event {
    event(
        seq,
        Actor::system(),
        EventBody::ThreadState(ThreadStateData { state }),
    )
}

fn asked(seq: i64, call: &str) -> Event {
    let ask = ToolApprovalAsked::new(call, "write_file", "Write notes.md?", None, false).unwrap();
    event(seq, agent(), EventBody::ToolApprovalAsked(ask))
}

fn answered(seq: i64, call: &str, decision: ToolApprovalDecision) -> Event {
    event(
        seq,
        Actor::user(&UserId::new("alice@example.com")),
        EventBody::ToolApprovalAnswered(
            ToolApprovalAnswered::new(call, decision, ToolApprovalBy::Person).unwrap(),
        ),
    )
}

/// The ids of the interrupts each run ended on, in order (a run that ended another way is empty).
fn ends(frames: &[Frame]) -> Vec<Vec<String>> {
    frames
        .iter()
        .filter_map(|f| match &f.event {
            Agui::RunFinished(done) => Some(match &done.outcome {
                Some(RunFinishedOutcome::Interrupt { interrupts }) => {
                    interrupts.iter().map(|i| i.id.to_string()).collect()
                }
                _ => Vec::new(),
            }),
            _ => None,
        })
        .collect()
}

/// The pause, the answer, and the next ask with nothing in between: no `working`, no step.
fn asks_again(decision: ToolApprovalDecision) -> Vec<Event> {
    let mut log = paused(false);
    log.extend([
        answered(5, "call-1", decision),
        asked(6, "call-2"),
        status(7, AgentStatus::InputRequired),
        state(8, ThreadState::Blocked),
    ]);
    log
}

#[test]
fn the_ask_that_follows_an_answer_does_not_end_on_the_answered_interrupt() {
    for decision in [
        ToolApprovalDecision::Allow,
        ToolApprovalDecision::Refuse { reason: None },
    ] {
        let frames = project(&asks_again(decision));
        assert_eq!(approvals(&frames).len(), 2);
        assert_eq!(ends(&frames), [["int-3"], ["int-7"]]);
    }
}

#[test]
fn an_answered_interrupt_is_not_open_and_the_thread_no_longer_waits() {
    let mut projector = Projector::new(meta_under(GatePolicy::default()));
    for e in paused(true) {
        projector.apply(&e, Audience::Viewer);
    }
    let orch_agui_projection::ThreadView::Known(view) =
        projector.view(&UserId::new("alice@example.com"))
    else {
        panic!("the thread is known");
    };
    assert_eq!(view.open_interrupts, Vec::<String>::new());
    assert_eq!(view.state, ThreadState::Queued);
}

#[test]
fn a_stream_resumed_between_the_ask_the_answer_and_the_next_ask_says_the_same() {
    let log = asks_again(ToolApprovalDecision::Refuse { reason: None });
    let whole = project(&log);
    // From the pause (the last frame's id), from the answer (no frame carries it, the approvals
    // route returns it), and from the next ask.
    for cursor in [4, 5, 6] {
        let mut connect = Connect::new(
            meta_under(GatePolicy::default()),
            cursor,
            log.len() as i64,
            Follow::Forever,
        );
        let frames: Vec<Frame> = log.iter().flat_map(|e| connect.feed(e)).collect();
        verify::check(&frames).unwrap();
        assert_eq!(ends(&frames), [["int-7"]], "from {cursor}");
    }
    assert_eq!(ends(&whole), [["int-3"], ["int-7"]]);
}

#[test]
fn several_calls_asked_at_one_pause_leave_nothing_open_after_the_answer() {
    // The job holds one call at a time: the answer ends the pause, whatever else was asked in it.
    let mut log = vec![paused(false).remove(0)];
    log.extend([
        asked(2, "call-1"),
        asked(3, "call-2"),
        status(4, AgentStatus::InputRequired),
        state(5, ThreadState::Blocked),
        answered(6, "call-2", ToolApprovalDecision::Allow),
        asked(7, "call-3"),
        status(8, AgentStatus::InputRequired),
        state(9, ThreadState::Blocked),
    ]);
    assert_eq!(ends(&project(&log)), [["int-4"], ["int-8"]]);
}

#[test]
fn a_failed_delivery_after_an_answer_is_an_error_not_the_answered_interrupt() {
    let mut log = paused(true);
    log.extend([
        event(
            6,
            Actor::system(),
            EventBody::Error(ErrorData {
                message: "the agent is unreachable".into(),
                retryable: true,
            }),
        ),
        state(7, ThreadState::Blocked),
    ]);
    let frames = project(&log);
    assert_eq!(ends(&frames), [["int-3"]]);
    assert!(
        matches!(frames.last().map(|f| &f.event), Some(Agui::RunError(_))),
        "{frames:?}"
    );
}
