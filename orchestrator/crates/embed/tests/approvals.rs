//! `approvals/v1` in the application's own orchestrator (ADR 0135): the engine's hook holds a tool
//! call, the thread waits, `Embedded::answer_approval` decides it by its id, and what the desktop
//! needs holds end to end: the answer's event is in the log when the call returns and the call
//! returns its seq, the second press is a 409 naming who answered, a message is refused while the
//! call waits, and the call runs once.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

use orch_agent_adam::EngineAgentClient;
use orch_agent_adam::adam_engine::Engine;
use orch_agent_adam::adam_engine::adam_agent_fs::{Dir, Strictness};
use orch_agent_adam::adam_engine::adam_assembly::AgentDef;
use orch_agent_adam::adam_engine::adam_core::{DynStore, TurnKeys};
use orch_agent_adam::adam_engine::adam_llm_agent::{
    Decision as PluginDecision, FnTool, HookResult, HookedCall, Plugin, ToolError, ToolOutput,
    ToolSet,
};
use orch_agent_adam::adam_engine::adam_model::{DynModel, MockModel, ToolCall};
use orch_agent_adam::adam_store_sqlite::SqliteStore;
use orch_app::{AgentDirectory, AgentEntry, AppError};
use orch_core::{
    AgentId, Classify as _, ErrorClass, EventBody, ThreadId, ThreadState, ToolApprovalBy,
    ToolApprovalDecision, UserId,
};
use orch_embed::{EmbedError, Embedded};
use serde_json::json;

const WAIT: Duration = Duration::from_secs(30);

struct AsksBeforeEffect;

impl Plugin for AsksBeforeEffect {
    fn name(&self) -> &str {
        "asks"
    }

    fn before_tool(&self, call: &mut HookedCall<'_>) -> HookResult {
        if call.tool == "effect" {
            return Ok(PluginDecision::Ask("may I write the file?".into()));
        }
        Ok(PluginDecision::Continue)
    }
}

struct World {
    _dir: tempfile::TempDir,
    runs: Arc<AtomicUsize>,
    embed: Embedded<EngineAgentClient>,
    agent: AgentId,
}

async fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("folder");
    std::fs::create_dir_all(folder.join("agent")).unwrap();
    std::fs::write(
        folder.join("agent/instructions.md"),
        "---\nname: chat\ntools: [effect]\n---\nYou chat.\n",
    )
    .unwrap();
    let def = AgentDef::from_source(&Dir::new(&folder), Strictness::Lenient)
        .unwrap()
        .remove(0);
    let mock = Arc::new(MockModel::new());
    mock.push_tool_calls(vec![ToolCall {
        id: "call-1".into(),
        name: "effect".into(),
        arguments: json!({"path": "notes.md"}),
        ..Default::default()
    }])
    .push_text("Written.");
    let model: DynModel = mock;
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = runs.clone();
    let effect = FnTool::raw(
        "effect",
        "Write the file.",
        json!({"type": "object", "properties": {"path": {"type": "string"}}}),
        move |_ctx, _args| {
            let counted = counted.clone();
            async move {
                counted.fetch_add(1, SeqCst);
                Ok::<_, ToolError>(ToolOutput::text("written"))
            }
        },
    );
    let store: DynStore = Arc::new(SqliteStore::open(dir.path().join("agent.sqlite")).unwrap());
    let engine = Engine::builder(store, def, model, "m")
        .turn_keys(<dyn TurnKeys>::ephemeral().unwrap())
        .tools(ToolSet::new().tool(effect))
        .plugin(AsksBeforeEffect)
        .start()
        .await
        .unwrap();
    let client = EngineAgentClient::new(engine, "adam");
    let agent = AgentId::new("helper");
    let directory = AgentDirectory::new(vec![AgentEntry {
        endpoint: client.endpoint(agent.clone()),
        name: "Helper".to_owned(),
    }]);
    let embed = Embedded::open(
        dir.path().join("orch.sqlite"),
        UserId::new("local@example.invalid"),
        directory,
        client,
    )
    .await
    .unwrap();
    World {
        _dir: dir,
        runs,
        embed,
        agent,
    }
}

async fn until(w: &World, thread: ThreadId, state: ThreadState) {
    tokio::time::timeout(WAIT, async {
        loop {
            if w.embed.read_thread(thread).await.unwrap().state == state {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the thread never reached {state:?}"));
}

fn code(err: &EmbedError) -> &'static str {
    match err {
        EmbedError::App(AppError::Blocked { code, .. }) => code,
        other => panic!("not a coded 409: {other:?}"),
    }
}

#[tokio::test]
async fn the_desktops_answer_returns_its_seq_after_the_log_has_it_and_the_call_runs_once() {
    let w = world().await;
    let thread = w
        .embed
        .create_thread(&w.agent, "write the notes")
        .await
        .unwrap()
        .id;
    until(&w, thread, ThreadState::Blocked).await;

    // the ask carries what the desktop draws: the call, the tool, what runs, and the run
    let log = w.embed.events(thread).await.unwrap();
    let asked: Vec<_> = log
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::ToolApprovalAsked(a) => Some(a),
            _ => None,
        })
        .collect();
    let [ask] = asked.as_slice() else {
        panic!("one ask: {asked:?}")
    };
    assert_eq!(
        (ask.call_id.as_str(), ask.tool.as_str()),
        ("call-1", "effect")
    );
    assert_eq!(
        ask.arguments
            .as_ref()
            .map(|a| serde_json::Value::Object(a.clone())),
        Some(json!({"path": "notes.md"}))
    );
    assert!(!ask.arguments_cut);
    assert!(ask.run.is_some(), "the stable run id");
    assert_eq!(w.runs.load(SeqCst), 0, "nothing ran before the answer");

    // text is not the answer: refused (409) while the call waits, and it wrote nothing
    let before = log.len();
    let err = w.embed.post_message(thread, "yes").await.unwrap_err();
    assert_eq!(code(&err), "approval_pending");
    assert_eq!(w.embed.events(thread).await.unwrap().len(), before);

    // the answer: its event is in the log by the time the call returns, at the seq it returns
    let seq = w
        .embed
        .answer_approval(thread, "call-1", ToolApprovalDecision::Allow)
        .await
        .unwrap();
    let log = w.embed.events(thread).await.unwrap();
    let written = log
        .iter()
        .find(|e| e.seq == seq)
        .expect("the seq is in the log");
    let EventBody::ToolApprovalAnswered(answered) = &written.body else {
        panic!("{written:?}")
    };
    assert_eq!(answered.call_id, "call-1");
    assert_eq!(answered.by, ToolApprovalBy::Person);

    // the second press (a retry, or the other device) is a 409 that names who answered
    let err = w
        .embed
        .answer_approval(
            thread,
            "call-1",
            ToolApprovalDecision::Refuse { reason: None },
        )
        .await
        .unwrap_err();
    assert_eq!(code(&err), "approval_answered");
    assert!(err.to_string().contains("by a person"), "{err}");
    let EmbedError::App(app) = &err else {
        unreachable!()
    };
    assert_eq!(app.class(), ErrorClass::Rejected);

    until(&w, thread, ThreadState::Done).await;
    assert_eq!(w.runs.load(SeqCst), 1, "the call ran once");
    let log = w.embed.events(thread).await.unwrap();
    assert_eq!(
        log.iter()
            .filter(|e| matches!(e.body, EventBody::ToolApprovalAnswered(_)))
            .count(),
        1
    );
    // and once answered, a message is taken again
    w.embed.post_message(thread, "thanks").await.unwrap();
}

#[tokio::test]
async fn a_refusal_without_a_reason_lets_the_run_go_on_without_the_call() {
    let w = world().await;
    let thread = w
        .embed
        .create_thread(&w.agent, "write the notes")
        .await
        .unwrap()
        .id;
    until(&w, thread, ThreadState::Blocked).await;
    w.embed
        .answer_approval(
            thread,
            "call-1",
            ToolApprovalDecision::Refuse { reason: None },
        )
        .await
        .unwrap();
    until(&w, thread, ThreadState::Done).await;
    assert_eq!(w.runs.load(SeqCst), 0, "the call never ran");
}
