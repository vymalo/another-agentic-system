//! Copying a person's chat into a shared project (ADR 0139): what of the log goes along, and what the others never see.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::*;
use uuid::Uuid;

const ME: ProjectPersonId = ProjectPersonId(Uuid::from_u128(7));

fn ev(seq: i64, who: Actor, body: EventBody) -> Event {
    Event {
        seq,
        thread_id: ThreadId(Uuid::from_u128(1)),
        at: Timestamp::from_second(1_790_000_000 + seq).unwrap(),
        actor: who,
        body,
    }
}

fn coder() -> Actor {
    Actor::agent(&AgentId::new("coder"), Some("rev-1".to_owned()))
}

/// The person says `text` as message `m<seq>`.
fn asks(seq: i64, text: &str) -> Event {
    let mut said = UserMessageData::new(text);
    said.message_id = Some(format!("m{seq}"));
    let who = Actor::user(&UserId::new("me@example.com"));
    ev(seq, who, EventBody::UserMessage(said))
}

fn waits(mut event: Event) -> Event {
    if let EventBody::UserMessage(said) = &mut event.body {
        said.delivery = Some(Delivery::Wait);
    }
    event
}

/// The agent says `text` as message `a<seq>`.
fn answers(seq: i64, text: &str) -> Event {
    let said = AgentMessageData::plain(format!("a{seq}"), text);
    ev(seq, coder(), EventBody::AgentMessage(said))
}

fn texts(log: &[EventDraft]) -> Vec<Vec<&str>> {
    log.iter()
        .filter_map(|draft| match &draft.body {
            EventBody::ThreadImported(said) => Some(said),
            _ => None,
        })
        .map(|said| said.turns.iter().map(|t| t.text.as_str()).collect())
        .collect()
}

#[test]
fn words_go_along_as_the_persons_and_what_is_not_said_does_not() {
    let half = AgentMessageData {
        is_final: false,
        ..AgentMessageData::plain("a2", "half an ans")
    };
    let made = ArtifactData {
        name: "plan.md".to_owned(),
        mime_type: Some("text/markdown".to_owned()),
        uri: None,
        text: Some("# Plan".to_owned()),
        file: None,
    };
    let log = [
        asks(1, "hello"),
        ev(2, coder(), EventBody::AgentMessage(half)),
        answers(3, "an answer"),
        ev(4, coder(), EventBody::Artifact(made)),
        asks(5, "more"),
    ];
    let copy = copy_into_project(&log, "Trip", ME);
    assert_eq!(texts(&copy), [vec!["hello", "an answer"], vec!["more"]]);
    assert!(matches!(&copy[1].body, EventBody::Artifact(a) if a.name == "plan.md"));
    assert_eq!(copy[0].actor.name, ME.to_string());
    let all = serde_json::to_string(
        &copy
            .iter()
            .map(|d| (&d.actor, d.body.data_value()))
            .collect::<Vec<_>>(),
    );
    let all = all.unwrap();
    assert!(
        !all.contains("me@example.com") && !all.contains("rev-1"),
        "{all}"
    );
    assert!(copy_into_project(&[], "Trip", ME).is_empty());
}

#[test]
fn a_message_that_waits_goes_along_once_it_had_its_turn() {
    let started = MessageWaitedData {
        message_id: "m2".to_owned(),
        person: ME,
        outcome: WaitingOutcome::Started,
    };
    let log = [
        asks(1, "first"),
        waits(asks(2, "had its turn")),
        waits(asks(3, "still waits")),
        ev(4, coder(), EventBody::MessageWaited(started)),
    ];
    let copy = copy_into_project(&log, "", ME);
    assert_eq!(texts(&copy), [vec!["first", "had its turn"]]);
}

#[test]
fn a_long_chat_is_copied_whole_in_more_events() {
    let count = 2 * MAX_COPIED_TURNS + 1;
    let log: Vec<Event> = (1..=count as i64)
        .map(|n| asks(n, &format!("{n}")))
        .collect();
    let copy = copy_into_project(&log, "", ME);
    let said = texts(&copy);
    assert_eq!(said.iter().map(Vec::len).collect::<Vec<_>>(), [100, 100, 1]);
    assert_eq!(said.concat().last().copied(), Some("201"));

    let large = "x".repeat(MAX_COPIED_BYTES / 2 + 1);
    let copy = copy_into_project(&[asks(1, &large), asks(2, &large)], "", ME);
    assert_eq!(texts(&copy), [vec![large.as_str()], vec![large.as_str()]]);
}

#[test]
fn a_copy_ends_with_the_message_that_was_named() {
    let log = [asks(1, "one"), answers(2, "two"), asks(3, "three")];
    let upto = |id: &str| copied_until(&log, id).map(<[Event]>::len);
    assert_eq!(
        (upto("m1"), upto("a2"), upto("m3")),
        (Some(1), Some(2), Some(3))
    );
    assert_eq!(upto("nothing"), None);
}
