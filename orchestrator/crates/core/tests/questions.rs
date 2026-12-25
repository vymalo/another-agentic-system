//! Questions (`questions/v1`, ADR 0129), the pure half: a set an agent asks is one logged event that
//! moves nothing, a set that breaks a rule never reaches the log, and the answer to a set a thread
//! waits on is recorded with the message that carries it, before it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::*;
use serde_json::json;

fn user() -> UserId {
    UserId::new("me@example.com")
}

fn agent() -> AgentId {
    AgentId::new("coder")
}

fn message(text: &str, id: &str, parts: Vec<MessagePart>) -> Input {
    Input::UserMessage {
        parts,
        edge: None,
        user: user(),
        text: text.into(),
        message_id: Some(id.into()),
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
    }
}

fn started() -> Snapshot {
    start_thread(
        GatePolicy::default(),
        &message("book the offsite", "m-1", vec![]),
    )
    .unwrap()
    .0
}

fn set_json() -> serde_json::Value {
    json!({
        "v": 1, "askId": "ask-1", "title": "Before I book",
        "questions": [
            {"id": "venue", "kind": "single", "prompt": "Which venue?",
             "options": [{"id": "a", "label": "Ilomba"}, {"id": "b", "label": "Framotel"}]},
            {"id": "notes", "kind": "text", "prompt": "Notes", "required": false}
        ]
    })
}

fn asked(set: &serde_json::Value) -> Input {
    Input::Agent {
        agent: agent(),
        revision: None,
        update: AgentUpdate::QuestionsAsked(QuestionsAskedData::from_value(set).unwrap()),
    }
}

fn status(state: AgentTaskState) -> Input {
    Input::Agent {
        agent: agent(),
        revision: None,
        update: AgentUpdate::Status {
            network_tier: None,
            state,
            detail: Some("Before I book".into()),
            tier: None,
        },
    }
}

fn bodies(cmds: &[Command]) -> Vec<&EventBody> {
    cmds.iter()
        .filter_map(|c| match c {
            Command::Append(EventDraft { body, .. }) => Some(body),
            _ => None,
        })
        .collect()
}

fn blocked_on_the_set() -> Snapshot {
    let (s, _) = transition(&started(), &asked(&set_json())).unwrap();
    let (s, _) = transition(&s, &status(AgentTaskState::Working)).unwrap();
    let (s, _) = transition(&s, &status(AgentTaskState::InputRequired)).unwrap();
    assert_eq!(s.state, ThreadState::Blocked);
    s
}

fn answer_part(value: serde_json::Value) -> MessagePart {
    MessagePart::Data {
        media_type: QUESTIONS_ANSWER_MEDIA_TYPE.to_owned(),
        data: value,
    }
}

#[test]
fn a_set_is_one_event_and_moves_nothing() {
    let snapshot = started();
    let (next, cmds) = transition(&snapshot, &asked(&set_json())).unwrap();
    assert_eq!(next.state, snapshot.state);
    let logged = bodies(&cmds);
    let [EventBody::QuestionsAsked(data)] = logged.as_slice() else {
        panic!("not one questions_asked: {logged:?}");
    };
    assert_eq!(data.ask_id, "ask-1");
    assert_eq!(data.set.questions.len(), 2);
    assert!(
        cmds.iter()
            .all(|c| !matches!(c, Command::Delegate { .. } | Command::RequestCancel { .. }))
    );
}

#[test]
fn a_set_whose_ask_id_is_not_its_own_never_reaches_the_log() {
    let mut data = QuestionsAskedData::from_value(&set_json()).unwrap();
    data.ask_id = "ask-other".into();
    let input = Input::Agent {
        agent: agent(),
        revision: None,
        update: AgentUpdate::QuestionsAsked(data),
    };
    let (next, cmds) = transition(&started(), &input).unwrap();
    assert_eq!(next.state, ThreadState::Queued);
    assert!(bodies(&cmds).is_empty(), "nothing is logged");
}

#[test]
fn an_event_round_trips_through_the_log() {
    let (_, cmds) = transition(&started(), &asked(&set_json())).unwrap();
    let body = bodies(&cmds)[0].clone();
    let rebuilt = EventBody::from_parts(body.kind(), body.data_value()).unwrap();
    assert_eq!(rebuilt, body);
    assert_eq!(body.kind().as_str(), "questions_asked");
}

#[test]
fn the_answer_is_recorded_before_the_message_that_carries_it() {
    let blocked = blocked_on_the_set();
    let answer = json!({"askId": "ask-1", "answers": [
        {"id": "venue", "choices": ["b"]}, {"id": "notes", "skipped": true}]});
    let input = message(
        "Answers to \"Before I book\"",
        "m-2",
        vec![answer_part(answer.clone())],
    );
    let (next, cmds) = transition(&blocked, &input).unwrap();
    assert_eq!(next.state, ThreadState::Queued);
    let logged = bodies(&cmds);
    let kinds: Vec<_> = logged.iter().map(|b| b.kind().as_str()).collect();
    assert_eq!(kinds, ["questions_answered", "user_message"]);
    let EventBody::QuestionsAnswered(done) = logged[0] else {
        panic!()
    };
    assert_eq!(done.ask_id, "ask-1");
    assert_eq!(done.outcome, AnswerOutcome::Answered);
    // the answer is in one place of the log, and the agent is sent it
    let EventBody::UserMessage(said) = logged[1] else {
        panic!()
    };
    assert!(
        said.parts.is_empty(),
        "the answer is not repeated in the message"
    );
    let delegated = cmds
        .iter()
        .find_map(|c| match c {
            Command::Delegate { parts, .. } => Some(parts.clone()),
            _ => None,
        })
        .expect("a delegation");
    assert_eq!(delegated, vec![answer_part(answer)]);
}

#[test]
fn not_now_is_skipped() {
    let input = message(
        "Not now",
        "m-2",
        vec![answer_part(json!({"askId": "ask-1", "skipped": true}))],
    );
    let (_, cmds) = transition(&blocked_on_the_set(), &input).unwrap();
    let EventBody::QuestionsAnswered(done) = bodies(&cmds)[0] else {
        panic!()
    };
    assert_eq!(done.outcome, AnswerOutcome::Skipped);
}

#[test]
fn a_thread_that_waits_on_nothing_takes_no_answer_for_one() {
    // an answer's part on a thread that is not blocked is only a message: no event says a set was answered
    let input = message(
        "sneaky",
        "m-2",
        vec![answer_part(json!({"askId": "ask-1", "skipped": true}))],
    );
    let (_, cmds) = transition(&started(), &input).unwrap();
    assert!(
        bodies(&cmds)
            .iter()
            .all(|b| !matches!(b, EventBody::QuestionsAnswered(_)))
    );
}

#[test]
fn the_answer_of_a_message_is_held_to_sixteen_kib_and_not_to_eight() {
    let big = json!({"askId": "ask-1", "answers": [
        {"id": "notes", "value": "x".repeat(10_000)}]});
    assert!(check_parts(&[answer_part(big)]).is_ok());
    let too_big = json!({"askId": "a", "answers": [{"id": "n", "value": "x".repeat(17_000)}]});
    assert!(matches!(
        check_parts(&[answer_part(too_big)]),
        Err(PartsRefusal::DataTooLarge { .. })
    ));
}
