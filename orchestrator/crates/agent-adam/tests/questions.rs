//! `questions/v1` through the embedded engine (ADR 0129, `docs/api/questions-v1/2-answers-and-helpers.md`
//! section 11): adam's `questions` tool parks a run on a set, the adapter says it as the update the A2A
//! mapping says, the pure core logs `questions_asked`, the answer goes to the run typed (no A2A part) and
//! the core logs `questions_answered`, and the run goes on. A refused answer has its closed code and
//! leaves the run waiting; Not now resumes it.
#![cfg(feature = "embedded")]
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use orch_agent_adam::EngineAgentClient;
use orch_agent_adam::adam_engine::Engine;
use orch_agent_adam::adam_engine::adam_agent_fs::{Dir, Strictness};
use orch_agent_adam::adam_engine::adam_assembly::AgentDef;
use orch_agent_adam::adam_engine::adam_core::{DynStore, TurnKeys};
use orch_agent_adam::adam_engine::adam_model::{DynModel, MockModel, ToolCall};
use orch_agent_adam::adam_store_sqlite::SqliteStore;
use orch_core::{
    AgentId, AgentTaskState, AgentUpdate, AnswerCode, AnswerOutcome, Classify as _, Command,
    ErrorClass, EventBody, GatePolicy, Input, KnownExtension, MessagePart, Origin,
    QUESTIONS_ANSWER_MEDIA_TYPE, Snapshot, ThreadState, UserId, answer_text, start_thread,
    transition,
};
use orch_ports::{
    AgentClient as _, AgentEndpoint, AgentEnvelope, AgentError, SendContent, SendData, SendRequest,
    TaskHandle,
};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(30);
const NAME: &str = "adam";
const ASK_ID: &str = "ask-q1";

fn agent(dir: &std::path::Path) -> AgentDef {
    std::fs::create_dir_all(dir.join("agent")).unwrap();
    std::fs::write(
        dir.join("agent/instructions.md"),
        "---\nname: chat\ndescription: Talks with the person.\n---\nYou chat.\n",
    )
    .unwrap();
    AgentDef::from_source(&Dir::new(dir), Strictness::Lenient)
        .unwrap()
        .remove(0)
}

/// The set the scripted model asks: which database (required), and a note (optional).
fn ask() -> ToolCall {
    ToolCall {
        id: "q1".into(),
        name: "questions".into(),
        arguments: json!({
            "title": "Before I start",
            "questions": [
                {"id": "db", "kind": "single", "prompt": "Which database?",
                 "options": [{"id": "pg", "label": "Postgres"}, {"id": "sqlite", "label": "SQLite"}]},
                {"id": "why", "kind": "text", "prompt": "Anything else?", "required": false}
            ]
        }),
        ..Default::default()
    }
}

struct World {
    _dir: tempfile::TempDir,
    client: EngineAgentClient,
}

impl World {
    /// An engine whose model asks the set, then says `then` once the run goes on.
    async fn new(then: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store: DynStore = Arc::new(SqliteStore::open(dir.path().join("agent.sqlite")).unwrap());
        let mock = Arc::new(MockModel::new());
        mock.push_tool_calls(vec![ask()]).push_text(then);
        let model: DynModel = mock;
        let engine = Engine::builder(store, agent(dir.path()), model, "m")
            .turn_keys(<dyn TurnKeys>::ephemeral().unwrap())
            .start()
            .await
            .unwrap();
        Self {
            _dir: dir,
            client: EngineAgentClient::new(engine, NAME),
        }
    }

    fn endpoint(&self) -> AgentEndpoint {
        self.client.endpoint(AgentId::new("helper"))
    }

    fn request(&self, message_id: &str, text: &str) -> SendRequest {
        SendRequest {
            endpoint: self.endpoint(),
            message_id: message_id.to_owned(),
            context_id: None,
            task_id: None,
            reference_task_ids: Vec::new(),
            content: SendContent::Text(text.to_owned()),
            attachments: Vec::new(),
            data: Vec::new(),
            files: Vec::new(),
            release: None,
            ui_catalog: None,
            thread_tools: None,
            history: None,
            steer: false,
            mentions: Vec::new(),
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
            locale: None,
            pick: None,
            signed_prompt: None,
            identity: None,
            person: None,
            model_relay: None,
        }
    }

    async fn drain(&self, req: SendRequest) -> Vec<AgentEnvelope> {
        let stream = self.client.send_stream(req).await.unwrap();
        tokio::time::timeout(WAIT, stream.map(Result::unwrap).collect::<Vec<_>>())
            .await
            .expect("the stream ended in time")
    }

    /// The answer of the thread's person, as the dispatcher sends it to the run `asked` is about.
    fn answer_request(
        &self,
        asked: &Asked,
        message_id: &str,
        text: &str,
        answer: Value,
    ) -> SendRequest {
        let mut req = self.request(message_id, text);
        req.context_id = Some(asked.context.clone());
        req.task_id = Some(asked.task.clone());
        req.data = vec![SendData {
            media_type: QUESTIONS_ANSWER_MEDIA_TYPE.to_owned(),
            data: answer,
        }];
        req
    }
}

fn user() -> UserId {
    UserId::new("me@example.com")
}

fn agent_input(update: AgentUpdate) -> Input {
    Input::Agent {
        agent: AgentId::new("helper"),
        revision: None,
        update,
    }
}

fn person_says(text: &str, id: &str, parts: Vec<MessagePart>) -> Input {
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

/// What the first send ended on.
struct Asked {
    task: String,
    context: String,
    envelopes: Vec<AgentEnvelope>,
}

/// Runs a thread's pure core over what the agent said, as the application does.
fn blocked_thread(asked: &Asked) -> (Snapshot, Vec<EventBody>) {
    let (mut snapshot, _) = start_thread(
        GatePolicy::default(),
        &person_says("set up the project", "m-1", vec![]),
    )
    .unwrap();
    let mut logged = Vec::new();
    for envelope in &asked.envelopes {
        let mut inputs = Vec::new();
        if let Some(update) = envelope.update.clone() {
            inputs.push(agent_input(update));
        }
        for input in inputs {
            let (next, cmds) = transition(&snapshot, &input).unwrap();
            snapshot = next;
            logged.extend(cmds.into_iter().filter_map(|c| match c {
                Command::Append(draft) => Some(draft.body),
                _ => None,
            }));
        }
    }
    (snapshot, logged)
}

async fn first_send(world: &World) -> Asked {
    let envelopes = world
        .drain(world.request("m-1", "set up the project"))
        .await;
    let first = envelopes.first().expect("an envelope");
    Asked {
        task: first.task_id.clone(),
        context: first.context_id.clone(),
        envelopes,
    }
}

fn postgres() -> Value {
    json!({"askId": ASK_ID, "answers": [{"id": "db", "choices": ["pg"]}]})
}

#[tokio::test]
async fn the_card_lists_questions_v1() {
    let world = World::new("done").await;
    let card = world.client.read_card(&world.endpoint()).await.unwrap();
    assert!(card.extensions.contains(&KnownExtension::Questions));
}

#[tokio::test]
async fn a_set_is_asked_answered_typed_and_the_run_goes_on() {
    let world = World::new("Postgres it is.").await;
    let asked = first_send(&world).await;

    // the set comes as the update an A2A agent's set is, before the status that blocks the thread
    let at = asked
        .envelopes
        .iter()
        .position(|e| matches!(e.update, Some(AgentUpdate::QuestionsAsked(_))))
        .expect("a questions update");
    let Some(AgentUpdate::QuestionsAsked(set)) = &asked.envelopes[at].update else {
        unreachable!()
    };
    assert_eq!(set.ask_id, ASK_ID);
    assert_eq!(set.set.questions.len(), 2);
    assert!(set.check().is_ok());
    let blocks = asked
        .envelopes
        .iter()
        .position(|e| e.task_state == Some(AgentTaskState::InputRequired))
        .expect("an input_required status");
    assert!(at < blocks, "the set precedes the status that blocks");
    assert_eq!(
        asked
            .envelopes
            .iter()
            .filter(|e| matches!(e.update, Some(AgentUpdate::QuestionsAsked(_))))
            .count(),
        1,
        "once"
    );

    // the pure core logs it and the thread waits
    let (blocked, logged) = blocked_thread(&asked);
    assert_eq!(blocked.state, ThreadState::Blocked);
    let sets: Vec<_> = logged
        .iter()
        .filter(|b| matches!(b, EventBody::QuestionsAsked(_)))
        .collect();
    assert_eq!(sets.len(), 1, "one questions_asked: {logged:?}");

    // the person answers: the core logs questions_answered before the message, and delegates the part
    let answer = postgres();
    let typed: orch_core::QuestionAnswers = serde_json::from_value(answer.clone()).unwrap();
    let words = answer_text(&set.set, &typed);
    let message = person_says(
        &words,
        "m-2",
        vec![MessagePart::Data {
            media_type: QUESTIONS_ANSWER_MEDIA_TYPE.to_owned(),
            data: answer.clone(),
        }],
    );
    let (queued, cmds) = transition(&blocked, &message).unwrap();
    assert_eq!(queued.state, ThreadState::Queued);
    let answered: Vec<_> = cmds
        .iter()
        .filter_map(|c| match c {
            Command::Append(d) => match &d.body {
                EventBody::QuestionsAnswered(a) => Some(a.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(answered.len(), 1);
    assert_eq!(answered[0].outcome, AnswerOutcome::Answered);
    let Some(Command::Delegate { parts, .. }) =
        cmds.iter().find(|c| matches!(c, Command::Delegate { .. }))
    else {
        panic!("no delegation")
    };
    let [MessagePart::Data { media_type, data }] = parts.as_slice() else {
        panic!("not one data part: {parts:?}")
    };

    // the adapter hands it to the run typed, and the run goes on to its end
    let mut req = world.request("m-2", &words);
    req.context_id = Some(asked.context.clone());
    req.task_id = Some(asked.task.clone());
    req.data = vec![SendData {
        media_type: media_type.clone(),
        data: data.clone(),
    }];
    let after = world.drain(req).await;
    assert!(
        after
            .iter()
            .all(|e| !matches!(e.update, Some(AgentUpdate::QuestionsAsked(_)))),
        "the answered set is not asked again"
    );
    assert_eq!(
        after.iter().rev().find_map(|e| e.task_state),
        Some(AgentTaskState::Completed)
    );
    let said = after.iter().find_map(|e| match &e.update {
        Some(AgentUpdate::Message {
            text,
            purpose: Some(orch_core::MessagePurpose::Answer),
            ..
        }) => Some(text.clone()),
        _ => None,
    });
    assert_eq!(said.as_deref(), Some("Postgres it is."));
}

#[tokio::test]
async fn a_refused_answer_has_its_code_and_the_run_keeps_waiting() {
    let world = World::new("fine").await;
    let asked = first_send(&world).await;
    let bad = json!({"askId": ASK_ID, "answers": [{"id": "db", "choices": ["oracle"]}]});
    let refused = world
        .client
        .send_stream(world.answer_request(&asked, "m-2", "oracle", bad))
        .await
        .err()
        .expect("refused");
    let AgentError::AnswerRefused(refusal) = &refused else {
        panic!("not an answer refusal: {refused:?}")
    };
    assert_eq!(refusal.code, AnswerCode::NotOffered);
    assert_eq!(refused.class(), ErrorClass::Invalid);

    // another set's id is not pending, and that is a rejection, not an invalid answer
    let other = json!({"askId": "ask-other", "answers": [{"id": "db", "choices": ["pg"]}]});
    let refused = world
        .client
        .send_stream(world.answer_request(&asked, "m-3", "pg", other))
        .await
        .err()
        .expect("refused");
    assert!(matches!(
        &refused,
        AgentError::AnswerRefused(r) if r.code == AnswerCode::NotPending
    ));
    assert_eq!(refused.class(), ErrorClass::Rejected);

    // nothing was delivered: the run waits, and a good answer still goes
    let task = TaskHandle {
        endpoint: world.endpoint(),
        task_id: asked.task.clone(),
        person: None,
    };
    let snapshot = world.client.get_task(&task).await.unwrap();
    assert_eq!(snapshot.state, AgentTaskState::InputRequired);
    assert!(
        snapshot
            .envelopes
            .iter()
            .any(|e| matches!(e.update, Some(AgentUpdate::QuestionsAsked(_)))),
        "a snapshot of a waiting run holds its set"
    );
    let after = world
        .drain(world.answer_request(&asked, "m-4", "pg", postgres()))
        .await;
    assert_eq!(
        after.iter().rev().find_map(|e| e.task_state),
        Some(AgentTaskState::Completed)
    );
}

#[tokio::test]
async fn not_now_resumes_the_run() {
    let world = World::new("then I go on without").await;
    let asked = first_send(&world).await;
    let skip = json!({"askId": ASK_ID, "skipped": true});
    let after = world
        .drain(world.answer_request(&asked, "m-2", "Not now", skip.clone()))
        .await;
    assert_eq!(
        after.iter().rev().find_map(|e| e.task_state),
        Some(AgentTaskState::Completed)
    );
    // the core records the outcome
    let (blocked, _) = blocked_thread(&asked);
    let (_, cmds) = transition(
        &blocked,
        &person_says(
            "Not now",
            "m-2",
            vec![MessagePart::Data {
                media_type: QUESTIONS_ANSWER_MEDIA_TYPE.to_owned(),
                data: skip,
            }],
        ),
    )
    .unwrap();
    assert!(cmds.iter().any(|c| matches!(
        c,
        Command::Append(d) if matches!(&d.body,
            EventBody::QuestionsAnswered(a) if a.outcome == AnswerOutcome::Skipped)
    )));
}

#[tokio::test]
async fn an_answer_is_never_sent_with_other_data_or_with_no_task() {
    let world = World::new("fine").await;
    let asked = first_send(&world).await;
    let mut with_other = world.answer_request(&asked, "m-2", "pg", postgres());
    with_other.data.push(SendData {
        media_type: "application/json".into(),
        data: json!({"page": "Pricing"}),
    });
    let error = world.client.send_stream(with_other).await.err().unwrap();
    assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");

    let mut no_task = world.answer_request(&asked, "m-3", "pg", postgres());
    no_task.task_id = None;
    let error = world.client.send_stream(no_task).await.err().unwrap();
    assert!(matches!(error, AgentError::Rejected(_)), "{error:?}");
}
