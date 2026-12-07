//! The answer to a question set (`questions/v1`, ADR 0129) through the application: checked with the
//! contract's rules and the thread's own files before anything is written, each refusal with its
//! code, and a good answer's files read from the person's own files.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use orch_app::{App, AppConfig, AppError};
use orch_core::{
    AnswerCode, MessagePart, QuestionAnswers, QuestionsAskedData, QuestionsSet, ThreadId, UserId,
};
use orch_ports::memory::{
    MemoryPersonFiles, MemoryStore, MemoryWakeup, ScriptedAgent, ScriptedModel, SeqIds,
};
use orch_ports::{FixedRegistry, PortSet, Principal, Role, SystemClock};
use serde_json::{Value, json};
use support::*;

type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    ScriptedModel,
    FixedRegistry,
    orch_ports::RefuseAll,
    orch_ports::NoArtifacts,
    orch_ports::NoUserTools,
    MemoryPersonFiles,
>;

const NOTE: &[u8] = b"a plain note";

fn app_over(w: &World) -> Arc<App<Ports>> {
    Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: w.store.clone(),
                wakeup: w.wakeup.clone(),
                agents: w.agent.clone(),
                clock: SystemClock,
                ids: w.ids.clone(),
                model: w.model.clone(),
                auth: orch_ports::RefuseAll,
                registry: directory().fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: MemoryPersonFiles::new(),
            },
            directory(),
            AppConfig::default(),
        )
        .expect("a valid gate"),
    )
}

fn person(email: &str) -> Principal {
    Principal {
        subject: None,
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new(email))
    }
}

fn thread() -> ThreadId {
    ThreadId(uuid::Uuid::from_u128(0xb000_0001))
}

fn set(file_types: &[&str]) -> QuestionsSet {
    QuestionsAskedData::from_value(&json!({
        "v": 1, "askId": "ask-1",
        "questions": [
            {"id": "venue", "kind": "single", "prompt": "Which venue?",
             "options": [{"id": "a", "label": "Ilomba"}, {"id": "b", "label": "Framotel"}]},
            {"id": "budget", "kind": "number", "prompt": "Budget", "min": "10", "max": "100", "step": "10"},
            {"id": "guests", "kind": "file", "prompt": "Guest list", "required": false,
             "mediaTypes": file_types, "maxFiles": 2}
        ]
    }))
    .unwrap()
    .set
}

fn answers(value: Value) -> QuestionAnswers {
    serde_json::from_value(value).unwrap()
}

async fn code(app: &App<Ports>, who: &Principal, set: &QuestionsSet, a: Value) -> AnswerCode {
    match app.check_answers(who, thread(), set, &answers(a)).await {
        Err(AppError::Answer(refused)) => refused.code,
        other => panic!("not refused: {other:?}"),
    }
}

#[tokio::test]
async fn a_broken_answer_is_refused_with_the_contracts_code() {
    let w = World::new();
    let app = app_over(&w);
    let me = person("alice@example.com");
    let s = set(&["text/plain"]);
    let ok = |extra: Value| {
        let mut answers = vec![
            json!({"id": "venue", "choices": ["a"]}),
            json!({"id": "budget", "value": "50"}),
        ];
        if let Value::Array(more) = extra {
            answers.extend(more);
        }
        json!({"askId": "ask-1", "answers": answers})
    };
    assert_eq!(
        code(&app, &me, &s, json!({"askId": "ask-0", "answers": []})).await,
        AnswerCode::NotPending
    );
    assert_eq!(
        code(
            &app,
            &me,
            &s,
            json!({"askId": "ask-1", "answers": [{"id": "venue", "choices": ["a"]}]})
        )
        .await,
        AnswerCode::MissingRequired
    );
    assert_eq!(
        code(
            &app,
            &me,
            &s,
            json!({"askId": "ask-1", "answers": [
                {"id": "venue", "choices": ["zzz"]}, {"id": "budget", "value": "50"}]})
        )
        .await,
        AnswerCode::NotOffered
    );
    assert_eq!(
        code(
            &app,
            &me,
            &s,
            json!({"askId": "ask-1", "answers": [
                {"id": "venue", "choices": ["a"]}, {"id": "budget", "value": "500"}]})
        )
        .await,
        AnswerCode::AboveMax
    );
    assert_eq!(
        code(
            &app,
            &me,
            &s,
            json!({"askId": "ask-1", "answers": [
                {"id": "venue", "choices": ["a"]}, {"id": "budget", "value": "55"}]})
        )
        .await,
        AnswerCode::OffStep
    );
    // a file of no thread of the person's
    let never = format!("file-{}-{}", thread(), "e".repeat(64));
    assert_eq!(
        code(
            &app,
            &me,
            &s,
            ok(json!([{"id": "guests", "files": [never]}]))
        )
        .await,
        AnswerCode::FileNotInThread
    );
    // and one that is good passes, with no file part
    let parts = app
        .check_answers(&me, thread(), &s, &answers(ok(json!([]))))
        .await
        .unwrap();
    assert!(parts.is_empty());
}

#[tokio::test]
async fn not_now_passes_and_a_file_is_read_from_the_persons_own_files_and_its_type_is_checked() {
    let w = World::new();
    let app = app_over(&w);
    let me = person("alice@example.com");
    let s = set(&["image/*"]);
    app.check_answers(
        &me,
        thread(),
        &s,
        &answers(json!({"askId": "ask-1", "skipped": true})),
    )
    .await
    .unwrap();
    let kept = app
        .store_person_file(&me, thread(), Some("notes.txt"), Some("text/plain"), NOTE)
        .await
        .unwrap();
    let with_file = json!({"askId": "ask-1", "answers": [
        {"id": "venue", "choices": ["a"]}, {"id": "budget", "value": "50"},
        {"id": "guests", "files": [kept.id.to_string()]}]});
    // a text file where only images are asked for
    assert_eq!(
        code(&app, &me, &s, with_file.clone()).await,
        AnswerCode::WrongType
    );
    // the type that is asked for: the file part is what the store keeps of it
    let parts = app
        .check_answers(&me, thread(), &set(&["text/*"]), &answers(with_file))
        .await
        .unwrap();
    assert_eq!(parts.len(), 1);
    assert!(matches!(
        &parts[0],
        MessagePart::File { sha256, media_type, .. } if *sha256 == kept.sha256 && media_type == "text/plain"
    ));
}
