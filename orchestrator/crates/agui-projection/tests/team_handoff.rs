//! A team's hand-off that waits for the person (ADR 0074 decision 10, amended 2026-12-12): the
//! `vymalo.handoff` card, the interrupt with reason `handoff`, and the card again when it is answered.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_agui_projection::{ACTIVITY_HANDOFF, Audience, Frame, Projector};
use orch_agui_proto::testkit::assert_conforms;
use orch_agui_proto::{Event as Agui, RunFinishedOutcome};
use orch_core::{
    Actor, AgentId, Event, EventBody, GatePolicy, HandoffDecidedData, HandoffDecision,
    HandoffProposedData, MemberName, ThreadState, ThreadStateData, Timestamp, UserId,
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

fn proposed(seq: i64, note: Option<&str>) -> Event {
    event(
        seq,
        Actor::agent(&AgentId::new("coder"), None),
        EventBody::HandoffProposed(HandoffProposedData {
            from: name("lead"),
            to: vec![name("coder-a"), name("coder-b")],
            proposal: 1,
            note: note.map(str::to_owned),
            auto_after: Some(30),
            expires_after: Some(1800),
            used: 2,
        }),
    )
}

fn decided(seq: i64, by: Actor, decision: HandoffDecision) -> Event {
    event(
        seq,
        by,
        EventBody::HandoffDecided(HandoffDecidedData { decision }),
    )
}

/// The person's message, then a hand-off that waits and the thread that blocks on it.
fn waiting() -> Vec<Event> {
    vec![
        event(
            1,
            person(),
            EventBody::UserMessage(UserMessageData::new("build it")),
        ),
        proposed(
            2,
            Some("take the parser and the cli, then report <b>done</b>"),
        ),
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
            Agui::ActivitySnapshot(a) if a.activity_type == ACTIVITY_HANDOFF => Some(json!({
                "id": a.message_id, "replace": a.replace, "content": a.content
            })),
            _ => None,
        })
        .collect()
}

#[test]
fn a_hand_off_that_waits_is_a_pending_card_and_an_interrupt_with_reason_handoff() {
    let frames = project(&waiting());
    assert_eq!(
        cards(&frames),
        vec![json!({
            "id": "handoff-1",
            "replace": true,
            "content": {
                "proposal": 1, "from": "lead", "to": ["coder-a", "coder-b"],
                "note": "take the parser and the cli, then report <b>done</b>",
                "state": "pending", "autoAfter": 30, "expiresAfter": 1800,
                "used": 2, "at": "2026-01-01T00:00:02Z"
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
    assert_eq!(interrupt.reason, "handoff");
    // The words are the core's, names only: never the note, which is the member's text.
    assert_eq!(
        interrupt.message.as_deref(),
        Some("@lead hands off to @coder-a, @coder-b")
    );
    assert!(interrupt.response_schema.is_none());
    assert!(interrupt.metadata.is_none());
}

#[test]
fn an_approval_says_the_same_card_again_and_the_run_waits_for_what_it_started() {
    let mut log = waiting();
    log.push(decided(4, person(), HandoffDecision::Approve));
    let frames = project(&log);
    let said = cards(&frames);
    assert_eq!(said.len(), 2);
    assert_eq!(said[1]["id"], "handoff-1");
    assert_eq!(said[1]["content"]["state"], "approved");
    assert_eq!(said[1]["content"]["decision"], json!({"kind": "approve"}));
    assert_eq!(said[1]["content"]["at"], "2026-01-01T00:00:04Z");
    // Nothing closed the run the decision opened: the thread's own `thread_state` does.
    assert!(!matches!(
        frames.last().map(|f| &f.event),
        Some(Agui::RunFinished(_) | Agui::RunError(_))
    ));
    // And with it: working goes on, done ends the run in success.
    log.push(state(5, ThreadState::Done));
    let frames = project(&log);
    let Some(Agui::RunFinished(done)) = frames.last().map(|f| &f.event) else {
        panic!("no RUN_FINISHED");
    };
    assert_eq!(done.outcome, Some(RunFinishedOutcome::success()));
}

#[test]
fn each_answer_names_how_the_hand_off_ended() {
    let cases = [
        (
            person(),
            HandoffDecision::Edit {
                note: "only the parser".into(),
            },
            "edited",
        ),
        (
            person(),
            HandoffDecision::Redirect {
                to: vec![name("reviewer")],
            },
            "redirected",
        ),
        (person(), HandoffDecision::Stop, "stopped"),
        (Actor::system(), HandoffDecision::Auto, "auto"),
        (Actor::system(), HandoffDecision::Expired, "expired"),
    ];
    for (by, decision, word) in cases {
        let mut log = waiting();
        log.push(decided(4, by, decision.clone()));
        log.push(state(5, ThreadState::Done));
        let said = cards(&project(&log));
        let last = &said[1]["content"];
        assert_eq!(last["state"], word);
        match decision {
            // the card shows the note the member will be given
            HandoffDecision::Edit { note } => assert_eq!(last["note"], note.as_str()),
            // and the members that will get it
            HandoffDecision::Redirect { .. } => assert_eq!(last["to"], json!(["reviewer"])),
            _ => assert_eq!(last["to"], json!(["coder-a", "coder-b"])),
        }
    }
}

#[test]
fn a_message_of_the_person_ends_the_hand_off_and_its_card_says_so() {
    let mut log = waiting();
    log.push(event(
        4,
        person(),
        EventBody::UserMessage(UserMessageData::new("never mind, I will do it")),
    ));
    let said = cards(&project(&log));
    assert_eq!(said.len(), 2);
    assert_eq!(said[1]["content"]["state"], "superseded");
    // An answer that comes after finds nothing waiting and says nothing.
    log.push(decided(5, person(), HandoffDecision::Approve));
    assert_eq!(cards(&project(&log)).len(), 2);
}

#[test]
fn a_proposal_written_before_numbers_is_numbered_by_the_log() {
    let mut old = proposed(2, None);
    if let EventBody::HandoffProposed(d) = &mut old.body {
        d.proposal = 0;
        d.auto_after = None;
        d.expires_after = None;
    }
    let mut log = vec![waiting().remove(0), old];
    log.push(state(3, ThreadState::Blocked));
    let said = cards(&project(&log));
    assert_eq!(said[0]["id"], "handoff-1");
    assert_eq!(said[0]["content"].get("note"), None);
    assert_eq!(said[0]["content"].get("autoAfter"), None);
}

#[test]
fn the_card_says_how_many_hand_offs_the_message_has_used_and_a_redirect_moves_it() {
    // two members named, so two of the cap are used
    let pending = cards(&project(&waiting()));
    assert_eq!(pending[0]["content"]["used"], 2);
    // a redirect to one member counts one: the ledger takes the old number off and the new on
    let mut log = waiting();
    log.push(decided(
        4,
        person(),
        HandoffDecision::Redirect {
            to: vec![name("reviewer")],
        },
    ));
    let said = cards(&project(&log));
    assert_eq!(said[1]["content"]["used"], 1);
    // a log written before the number has none, and the card says none
    let mut old = waiting();
    if let EventBody::HandoffProposed(d) = &mut old[1].body {
        d.used = 0;
    }
    let said = cards(&project(&old));
    assert!(said[0]["content"].get("used").is_none());
}
