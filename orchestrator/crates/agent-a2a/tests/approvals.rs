//! `approvals/v1` over A2A (ADR 0135, `docs/api/approvals-v1.md`) against the in-process agent over
//! real HTTP: when the extension is activated, what the answer carries, and that an ask nobody
//! activated is not believed.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::time::Duration;

use futures::StreamExt;
use orch_agent_a2a::{A2aAgentClient, A2aConfig};
use orch_core::{
    APPROVALS_EXTENSION, AgentTaskState, AgentUpdate, STEER_EXTENSION, STEPS_EXTENSION,
    TOOL_APPROVAL_ANSWER_MEDIA_TYPE, ToolApprovalAsked, ToolApprovalDecision,
};
use orch_ports::{
    AgentClient, AgentEndpoint, AgentEnvelope, AgentError, SendContent, SendRequest, TaskHandle,
};
use orch_testsupport::{Call, CallKind, FakeAgent, FakeAgentOptions, approval_ask};
use serde_json::json;

fn client(approvals: bool) -> A2aAgentClient {
    A2aAgentClient::new(A2aConfig {
        use_system_proxy: false,
        approvals,
        ..A2aConfig::default()
    })
    .unwrap()
}

async fn agent(extensions: &[&str]) -> FakeAgent {
    FakeAgent::spawn(FakeAgentOptions {
        extensions: extensions.iter().map(|u| (*u).to_owned()).collect(),
        ..FakeAgentOptions::default()
    })
    .await
}

fn request(ep: &AgentEndpoint, message_id: &str, content: SendContent) -> SendRequest {
    SendRequest {
        endpoint: ep.clone(),
        message_id: message_id.to_owned(),
        context_id: Some("ctx-1".to_owned()),
        task_id: None,
        reference_task_ids: Vec::new(),
        content,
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

fn answer(ep: &AgentEndpoint, task: Option<&str>, decision: ToolApprovalDecision) -> SendRequest {
    SendRequest {
        task_id: task.map(str::to_owned),
        ..request(
            ep,
            "m-answer",
            SendContent::Approval {
                call_id: "call-1".to_owned(),
                decision,
            },
        )
    }
}

async fn all(c: &A2aAgentClient, req: SendRequest) -> Vec<AgentEnvelope> {
    let stream = c.send_stream(req).await.unwrap();
    tokio::time::timeout(Duration::from_secs(10), stream.collect::<Vec<_>>())
        .await
        .expect("the stream ends in time")
        .into_iter()
        .map(Result::unwrap)
        .collect()
}

fn asks(envelopes: &[AgentEnvelope]) -> Vec<&ToolApprovalAsked> {
    envelopes
        .iter()
        .filter_map(|e| match &e.update {
            Some(AgentUpdate::ToolApprovalAsked(asked)) => Some(asked),
            _ => None,
        })
        .collect()
}

/// The task a stream ended on, waiting for the person.
fn waiting(envelopes: &[AgentEnvelope]) -> String {
    let last = envelopes.last().unwrap();
    assert_eq!(last.task_state, Some(AgentTaskState::InputRequired));
    last.task_id.clone()
}

fn executed(fake: &FakeAgent) -> Vec<Call> {
    fake.calls()
        .into_iter()
        .filter(|c| c.kind == CallKind::Execute)
        .collect()
}

fn handle(ep: &AgentEndpoint, task: &str) -> TaskHandle {
    TaskHandle {
        endpoint: ep.clone(),
        task_id: task.to_owned(),
        person: None,
    }
}

#[tokio::test]
async fn an_activated_ask_is_read_and_its_answer_is_the_only_part_of_a_message_on_the_task() {
    for (decision, wire) in [
        (ToolApprovalDecision::Allow, json!({"type": "allow"})),
        (
            ToolApprovalDecision::Refuse {
                reason: Some("not this file".to_owned()),
            },
            json!({"type": "refuse", "reason": "not this file"}),
        ),
    ] {
        let fake = agent(&[APPROVALS_EXTENSION, STEPS_EXTENSION]).await;
        let ep = fake.endpoint("approver", None);
        let c = client(true);
        let first = all(&c, request(&ep, "m-1", SendContent::Text("approve".into()))).await;
        assert_eq!(
            asks(&first),
            [&ToolApprovalAsked::from_value(&approval_ask()).unwrap()]
        );
        let task = waiting(&first);

        // the task read again says the same call
        let snap = c.get_task(&handle(&ep, &task)).await.unwrap();
        assert_eq!(asks(&snap.envelopes).len(), 1);

        let done = all(&c, answer(&ep, Some(&task), decision)).await;
        assert_eq!(
            done.last().unwrap().task_state,
            Some(AgentTaskState::Completed)
        );
        let calls = executed(&fake);
        assert_eq!(calls.len(), 2);
        for call in &calls {
            assert!(call.activates(APPROVALS_EXTENSION));
            assert!(
                call.message_extensions
                    .iter()
                    .any(|e| e == APPROVALS_EXTENSION)
            );
        }
        let sent = &calls[1];
        assert_eq!(sent.requested_task.as_deref(), Some(task.as_str()));
        assert_eq!(sent.message_id.as_deref(), Some("m-answer"));
        assert_eq!(sent.text, "", "never words");
        let [part] = sent.parts.as_slice() else {
            panic!("not one part: {:?}", sent.parts);
        };
        assert_eq!(part["mediaType"], TOOL_APPROVAL_ANSWER_MEDIA_TYPE);
        assert_eq!(part["data"], json!({"callId": "call-1", "decision": wire}));
    }
}

#[tokio::test]
async fn without_the_switch_or_the_card_nothing_is_activated_believed_or_answered() {
    for (switch, card) in [(false, true), (true, false), (false, false)] {
        let extensions: &[&str] = if card { &[APPROVALS_EXTENSION] } else { &[] };
        let fake = agent(extensions).await;
        let ep = fake.endpoint("approver", None);
        let c = client(switch);
        // this agent sends its ask whatever the request activated
        let first = all(&c, request(&ep, "m-1", SendContent::Text("approve".into()))).await;
        assert!(asks(&first).is_empty(), "switch {switch}, card {card}");
        let task = waiting(&first);
        // the words of the pause stay the ask
        assert!(first.iter().any(|e| matches!(
            &e.update,
            Some(AgentUpdate::Status { detail: Some(words), .. }) if words == "Write notes.md?"
        )));
        let snap = c.get_task(&handle(&ep, &task)).await.unwrap();
        assert!(asks(&snap.envelopes).is_empty());
        assert!(!executed(&fake)[0].activates(APPROVALS_EXTENSION));

        let refused = c
            .send_stream(answer(&ep, Some(&task), ToolApprovalDecision::Allow))
            .await;
        assert!(matches!(refused, Err(AgentError::Unsupported(_))));
        assert_eq!(executed(&fake).len(), 1, "nothing was sent");
    }
}

#[tokio::test]
async fn an_answer_that_names_no_task_is_not_sent() {
    let fake = agent(&[APPROVALS_EXTENSION]).await;
    let ep = fake.endpoint("approver", None);
    let refused = client(true)
        .send_stream(answer(&ep, None, ToolApprovalDecision::Allow))
        .await;
    assert!(matches!(refused, Err(AgentError::Rejected(_))));
    assert!(executed(&fake).is_empty());
}

#[tokio::test]
async fn a_steer_activates_approvals_too() {
    let fake = agent(&[APPROVALS_EXTENSION, STEER_EXTENSION]).await;
    let ep = fake.endpoint("approver", None);
    let c = client(true);
    let mut stream = c
        .send_stream(request(
            &ep,
            "m-1",
            SendContent::Text("steerable work".into()),
        ))
        .await
        .unwrap();
    let task = loop {
        let env = stream.next().await.unwrap().unwrap();
        if env.task_state == Some(AgentTaskState::Working) {
            break env.task_id;
        }
    };
    let steer = SendRequest {
        task_id: Some(task),
        steer: true,
        ..request(&ep, "m-2", SendContent::Text("the other file".into()))
    };
    drop(c.send_stream(steer).await.unwrap());
    let calls = fake.calls();
    let steered = calls.iter().find(|c| c.kind == CallKind::Steer).unwrap();
    assert!(steered.activates(APPROVALS_EXTENSION));
    fake.release_gate();
}

/// Adam wakes a run that waits on its model by the metadata alone (`adam.resume`, its ADR 0067).
#[tokio::test]
async fn a_task_is_asked_to_go_on_with_no_words_and_never_without_a_task() {
    let fake = agent(&[]).await;
    let ep = fake.endpoint("coder", None);
    let c = client(false);
    let resume = |task: Option<String>| SendRequest {
        task_id: task,
        ..request(&ep, "m-resume", SendContent::Resume)
    };
    let refused = c.send_stream(resume(None)).await;
    assert!(matches!(refused, Err(AgentError::Rejected(_))));
    assert!(executed(&fake).is_empty());

    let first = all(&c, request(&ep, "m-1", SendContent::Text("ask".into()))).await;
    let task = waiting(&first);
    all(&c, resume(Some(task.clone()))).await;
    let calls = executed(&fake);
    assert_eq!(calls.len(), 2);
    let resumes = |call: &Call| {
        let metadata = call.message_metadata.as_ref()?;
        metadata.get("adam.resume").cloned()
    };
    assert_eq!(resumes(&calls[0]), None);
    assert_eq!(calls[1].requested_task, Some(task));
    assert_eq!(resumes(&calls[1]), Some(json!(true)));
    assert!(calls[1].parts.is_empty(), "{:?}", calls[1].parts);
}
