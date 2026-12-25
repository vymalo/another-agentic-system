//! The parts of a message through the A2A adapter (ADR 0128, amended; ADR 0008), against an
//! in-process A2A agent over real HTTP: a data part and a person's file go on the wire only to a
//! card that lists the type in its input modes, a file only to one that also lists `file-refs/v1`,
//! a steer carries them too, and a card that does not list them is refused with a classified error,
//! never sent a message with a part missing. The same rules on the compact wire: `compact_wire.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::time::Duration;

use futures::StreamExt;
use orch_agent_a2a::{A2aAgentClient, A2aConfig};
use orch_core::{
    AgentTaskState, Classify, ErrorClass, FILE_REFS_EXTENSION, QUESTIONS_EXTENSION,
    STEER_EXTENSION, ThreadId,
};
use orch_ports::{
    AgentClient, AgentEndpoint, AgentError, AgentStream, FileId, SendContent, SendData, SendFile,
    SendRequest,
};
use orch_testsupport::{FakeAgent, FakeAgentOptions};
use serde_json::{Value, json};

const THREAD: u128 = 0x0192_7a4e_3b00_7000_8000_0000_0000_0001;
const FILE_REF: &str = "application/vnd.vymalo.file-ref+json";

fn client() -> A2aAgentClient {
    A2aAgentClient::new(A2aConfig {
        use_system_proxy: false,
        ..A2aConfig::default()
    })
    .unwrap()
}

async fn agent(extensions: &[&str], input_modes: &[&str]) -> FakeAgent {
    FakeAgent::spawn(FakeAgentOptions {
        extensions: extensions.iter().map(|u| (*u).to_owned()).collect(),
        input_modes: Some(input_modes.iter().map(|m| (*m).to_owned()).collect()),
        ..FakeAgentOptions::default()
    })
    .await
}

fn pages() -> SendData {
    SendData {
        media_type: "application/vnd.vymalo.pages+json".to_owned(),
        data: json!({"pages": ["https://example.com/a"]}),
    }
}

fn photo() -> SendFile {
    SendFile {
        file_id: FileId::new(ThreadId(uuid::Uuid::from_u128(THREAD)), [7; 32]),
        media_type: "image/png".to_owned(),
        size: 2048,
        filename: Some("photo.png".to_owned()),
    }
}

fn request(ep: &AgentEndpoint, text: &str) -> SendRequest {
    SendRequest {
        endpoint: ep.clone(),
        message_id: format!("msg-{}", text.replace(' ', "-")),
        context_id: Some("ctx-1".to_owned()),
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

async fn drain(mut stream: AgentStream) {
    loop {
        match tokio::time::timeout(Duration::from_secs(20), stream.next()).await {
            Ok(Some(item)) => {
                item.unwrap();
            }
            Ok(None) => return,
            Err(_) => panic!("the stream did not end"),
        }
    }
}

/// What the request's `send_stream` answers, as an error: the stream is never opened.
async fn refused(client: &A2aAgentClient, req: SendRequest) -> AgentError {
    match client.send_stream(req).await {
        Ok(_) => panic!("the message was sent"),
        Err(error) => error,
    }
}

#[tokio::test]
async fn a_message_with_a_data_part_and_a_file_goes_as_text_then_files_then_data() {
    let fake = agent(
        &[FILE_REFS_EXTENSION],
        &[
            "text/plain",
            "image/png",
            "application/vnd.vymalo.pages+json",
        ],
    )
    .await;
    let mut req = request(&fake.endpoint("coder", None), "look at this");
    req.data = vec![pages()];
    req.files = vec![photo()];

    drain(client().send_stream(req).await.unwrap()).await;

    let call = fake.executions().pop().unwrap();
    assert_eq!(call.text, "look at this");
    assert_eq!(call.parts.len(), 3, "{:?}", call.parts);
    assert_eq!(call.parts[0]["text"], "look at this");
    assert_eq!(call.parts[1]["mediaType"], FILE_REF);
    let reference = &call.parts[1]["data"];
    assert_eq!(
        reference["fileId"],
        format!(
            "file-{}-{}",
            uuid::Uuid::from_u128(THREAD).hyphenated(),
            "07".repeat(32)
        )
    );
    assert_eq!(reference["mediaType"], "image/png");
    assert_eq!(reference["filename"], "photo.png");
    // a number crosses A2A as a double (A2A 1.0 data is a protobuf Struct)
    assert_eq!(reference["size"].as_f64(), Some(2048.0));
    assert_eq!(
        call.parts[2]["mediaType"],
        "application/vnd.vymalo.pages+json"
    );
    assert_eq!(
        call.parts[2]["data"],
        json!({"pages": ["https://example.com/a"]})
    );
    // an id and no bytes, no link
    let wire = serde_json::to_string(&call.parts).unwrap();
    assert!(!wire.contains("raw") && !wire.contains("\"url\""), "{wire}");
}

#[tokio::test]
async fn a_file_without_a_name_has_no_filename_member() {
    let fake = agent(&[FILE_REFS_EXTENSION], &["image/png"]).await;
    let mut req = request(&fake.endpoint("coder", None), "x");
    req.files = vec![SendFile {
        filename: None,
        ..photo()
    }];

    drain(client().send_stream(req).await.unwrap()).await;

    let call = fake.executions().pop().unwrap();
    let data: &Value = &call.parts[1]["data"];
    assert!(data.get("filename").is_none(), "{data}");
}

#[tokio::test]
async fn a_data_part_needs_the_type_in_the_input_modes_and_no_extension() {
    let fake = agent(&[], &["text/plain", "application/vnd.vymalo.pages+json"]).await;
    let mut req = request(&fake.endpoint("coder", None), "x");
    req.data = vec![pages()];

    drain(client().send_stream(req).await.unwrap()).await;

    let call = fake.executions().pop().unwrap();
    assert_eq!(call.parts.len(), 2);
    assert_eq!(
        call.parts[1]["data"],
        json!({"pages": ["https://example.com/a"]})
    );
}

fn answer() -> SendData {
    SendData {
        media_type: orch_core::QUESTIONS_ANSWER_MEDIA_TYPE.to_owned(),
        data: json!({"askId": "ask-1", "answers": [{"id": "db", "choices": ["pg"]}]}),
    }
}

#[tokio::test]
async fn the_answer_to_a_set_goes_to_a_card_that_lists_questions_v1_whatever_its_input_modes() {
    // questions/v1, section 6: the answer is a data part of its own type, and the extension is the
    // agreement; adam-rs's coder lists the extension and only common types as its input modes.
    let fake = agent(&[QUESTIONS_EXTENSION], &["text/plain", "application/json"]).await;
    let mut req = request(&fake.endpoint("coder", None), "x");
    req.data = vec![answer()];

    drain(client().send_stream(req).await.unwrap()).await;

    let call = fake.executions().pop().unwrap();
    assert_eq!(call.parts.len(), 2);
    assert_eq!(call.parts[1]["data"]["askId"], "ask-1");
}

#[tokio::test]
async fn an_agent_that_may_ask_a_set_is_told_that_the_code_of_an_option_is_read() {
    let fake = agent(&[QUESTIONS_EXTENSION], &["text/plain"]).await;
    let ep = fake.endpoint("coder", None);

    // on a message, and on the answer to a set: the agent goes by the latest message it got
    let mut with_answer = request(&ep, "y");
    with_answer.data = vec![answer()];
    for req in [request(&ep, "x"), with_answer] {
        drain(client().send_stream(req).await.unwrap()).await;
        let call = fake.executions().pop().unwrap();
        assert_eq!(call.questions, Some(json!({"optionCode": true})));
        let listed = |uris: &[String]| uris.iter().filter(|u| *u == QUESTIONS_EXTENSION).count();
        assert_eq!(listed(&call.message_extensions), 1, "said once");
    }
}

#[tokio::test]
async fn an_agent_whose_card_does_not_list_questions_v1_is_told_nothing_of_it() {
    let fake = agent(&[], &["text/plain"]).await;
    let req = request(&fake.endpoint("coder", None), "x");

    drain(client().send_stream(req).await.unwrap()).await;

    let call = fake.executions().pop().unwrap();
    assert_eq!(call.questions, None);
}

#[tokio::test]
async fn the_answer_to_a_set_is_refused_to_a_card_without_questions_v1() {
    let fake = agent(&[], &["text/plain"]).await;
    let mut req = request(&fake.endpoint("coder", None), "x");
    req.data = vec![answer()];

    let error = refused(&client(), req).await;

    assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
    assert!(fake.executions().is_empty());
}

#[tokio::test]
async fn wildcard_input_modes_take_a_type() {
    for modes in [["image/*", "application/*"], ["*/*", "text/plain"]] {
        let fake = agent(&[FILE_REFS_EXTENSION], &modes).await;
        let mut req = request(&fake.endpoint("coder", None), "x");
        req.files = vec![photo()];
        req.data = vec![pages()];
        if modes[0] == "image/*" {
            req.data.clear();
        }
        drain(client().send_stream(req).await.unwrap()).await;
        assert!(!fake.executions().is_empty(), "{modes:?}");
    }
}

#[tokio::test]
async fn a_card_that_does_not_list_the_data_type_is_refused_and_sent_nothing() {
    let fake = agent(&[FILE_REFS_EXTENSION], &["text/plain"]).await;
    let mut req = request(&fake.endpoint("coder", None), "x");
    req.data = vec![pages()];

    let error = refused(&client(), req).await;

    assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
    assert_eq!(error.class(), ErrorClass::Unsupported);
    assert!(fake.executions().is_empty());
}

#[tokio::test]
async fn a_card_without_the_extension_is_sent_no_file_even_when_it_lists_the_type() {
    let fake = agent(&[], &["text/plain", "image/png"]).await;
    let mut req = request(&fake.endpoint("coder", None), "x");
    req.files = vec![photo()];

    let error = refused(&client(), req).await;

    assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
    assert!(fake.executions().is_empty());
}

#[tokio::test]
async fn a_card_that_lists_the_extension_but_not_the_file_type_is_sent_no_file() {
    let fake = agent(&[FILE_REFS_EXTENSION], &["text/plain", "application/pdf"]).await;
    let mut req = request(&fake.endpoint("coder", None), "x");
    req.files = vec![photo()];

    let error = refused(&client(), req).await;

    assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
    assert!(fake.executions().is_empty());
}

#[tokio::test]
async fn one_part_the_card_does_not_take_refuses_the_whole_message() {
    let fake = agent(&[FILE_REFS_EXTENSION], &["image/png"]).await;
    let mut req = request(&fake.endpoint("coder", None), "x");
    req.files = vec![photo()];
    req.data = vec![pages()];

    let error = refused(&client(), req).await;

    assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
    assert!(fake.executions().is_empty());
}

#[tokio::test]
async fn the_refusal_names_neither_the_file_nor_its_id() {
    let fake = agent(&[], &["text/plain"]).await;
    let mut req = request(&fake.endpoint("coder", None), "x");
    req.files = vec![photo()];

    let text = refused(&client(), req).await.to_string();

    assert!(
        !text.contains("photo.png") && !text.contains("file-0"),
        "{text}"
    );
}

#[tokio::test]
async fn the_card_is_read_for_every_message_and_never_remembered() {
    let fake = agent(&[FILE_REFS_EXTENSION], &["image/png"]).await;
    let c = client();
    let mut req = request(&fake.endpoint("coder", None), "one");
    req.files = vec![photo()];
    drain(c.send_stream(req).await.unwrap()).await;

    fake.set_extensions(&[]);
    let mut again = request(&fake.endpoint("coder", None), "two");
    again.files = vec![photo()];
    let error = refused(&c, again).await;

    assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
}

#[tokio::test]
async fn only_a_text_message_carries_parts() {
    let fake = agent(&[FILE_REFS_EXTENSION], &["image/png"]).await;
    let mut req = request(&fake.endpoint("coder", None), "x");
    req.content = SendContent::SessionClose { cancel: false };
    req.files = vec![photo()];

    let error = refused(&client(), req).await;

    assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
}

#[tokio::test]
async fn a_steer_carries_the_parts_too() {
    let fake = agent(
        &[STEER_EXTENSION, FILE_REFS_EXTENSION],
        &[
            "text/plain",
            "image/png",
            "application/vnd.vymalo.pages+json",
        ],
    )
    .await;
    let ep = fake.endpoint("steerable", None);
    let c = client();
    let mut stream = c.send_stream(request(&ep, "steerable work")).await.unwrap();
    let task = loop {
        let env = tokio::time::timeout(Duration::from_secs(10), stream.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if env.task_state == Some(AgentTaskState::Working) {
            break env.task_id;
        }
    };
    let mut steer = request(&ep, "and this one");
    steer.task_id = Some(task);
    steer.steer = true;
    steer.message_id = "m-steer".to_owned();
    steer.files = vec![photo()];
    steer.data = vec![pages()];

    drain(c.send_stream(steer).await.unwrap()).await;

    let call = fake
        .calls()
        .into_iter()
        .find(|c| c.message_id.as_deref() == Some("m-steer"))
        .unwrap();
    assert_eq!(call.parts.len(), 3, "{:?}", call.parts);
    assert_eq!(call.parts[1]["mediaType"], FILE_REF);
    assert_eq!(
        call.parts[2]["mediaType"],
        "application/vnd.vymalo.pages+json"
    );
}

#[tokio::test]
async fn a_steer_to_a_card_that_does_not_take_the_parts_is_refused() {
    let fake = agent(&[STEER_EXTENSION], &["text/plain"]).await;
    let ep = fake.endpoint("steerable", None);
    let mut steer = request(&ep, "and this one");
    steer.task_id = Some("t-1".to_owned());
    steer.steer = true;
    steer.files = vec![photo()];

    let error = refused(&client(), steer).await;

    assert!(matches!(error, AgentError::Unsupported(_)), "{error:?}");
}

#[tokio::test]
async fn a_message_with_no_part_is_the_message_it_was() {
    let fake = agent(&[FILE_REFS_EXTENSION], &["text/plain"]).await;
    drain(
        client()
            .send_stream(request(&fake.endpoint("coder", None), "plain"))
            .await
            .unwrap(),
    )
    .await;
    let call = fake.executions().pop().unwrap();
    assert_eq!(call.parts.len(), 1);
}
