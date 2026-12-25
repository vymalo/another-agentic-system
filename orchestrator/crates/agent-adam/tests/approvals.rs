//! `approvals/v1` through the embedded engine (ADR 0135, `docs/api/approvals-v1.md`): a hook gates a
//! tool call, the run parks `AwaitingApproval`, the adapter says the held call as data beside the
//! unchanged `input_required` status, the pure core opens its ledger, and the person's decision goes
//! back to the run typed, by the call's id. The call runs at most once, whatever is sent again.
#![cfg(feature = "embedded")]
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

use futures::StreamExt as _;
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
use orch_core::{
    AgentId, AgentTaskState, AgentUpdate, AnsweredCall, Command, GatePolicy, Input, KnownExtension,
    Origin, Snapshot, ThreadState, ToolApprovalAsked, ToolApprovalBy, ToolApprovalDecision, UserId,
    start_thread, transition,
};
use orch_ports::{
    AgentClient as _, AgentEndpoint, AgentEnvelope, AgentError, SendContent, SendRequest,
};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(30);
const NAME: &str = "adam";
const QUESTION: &str = "may I write the file?";
const CALL: &str = "call-1";

/// A hook that asks before every call of `effect`, and counts how often it was consulted.
struct AsksBeforeEffect(Arc<AtomicUsize>);

impl Plugin for AsksBeforeEffect {
    fn name(&self) -> &str {
        "asks"
    }

    fn before_tool(&self, call: &mut HookedCall<'_>) -> HookResult {
        if call.tool != "effect" {
            return Ok(PluginDecision::Continue);
        }
        self.0.fetch_add(1, SeqCst);
        Ok(PluginDecision::Ask(QUESTION.into()))
    }
}

struct World {
    _dir: tempfile::TempDir,
    client: EngineAgentClient,
    /// How often the tool with the side effect ran.
    runs: Arc<AtomicUsize>,
    /// How often the hook was asked whether it may.
    asked: Arc<AtomicUsize>,
}

fn agent(dir: &std::path::Path, more: &[(&str, &str)]) -> AgentDef {
    std::fs::create_dir_all(dir.join("agent")).unwrap();
    std::fs::write(
        dir.join("agent/instructions.md"),
        "---\nname: chat\ntools: [effect]\n---\nYou chat.\n",
    )
    .unwrap();
    for (path, text) in more {
        let at = dir.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    AgentDef::from_source(&Dir::new(dir), Strictness::Lenient)
        .unwrap()
        .remove(0)
}

fn effect_call(arguments: Value) -> ToolCall {
    ToolCall {
        id: CALL.into(),
        name: "effect".into(),
        arguments,
        ..Default::default()
    }
}

impl World {
    /// An engine whose model calls `effect` with `arguments`, then says `then` once the run goes on.
    async fn new(arguments: Value, then: &str) -> Self {
        let (arguments, then) = (arguments, then.to_owned());
        Self::build(&[], move |mock| {
            mock.push_tool_calls(vec![effect_call(arguments)])
                .push_text(then);
        })
        .await
    }

    /// An engine over an agent folder with `more` files, whose model is scripted by `script`.
    async fn build(more: &[(&str, &str)], script: impl FnOnce(&MockModel)) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store: DynStore = Arc::new(SqliteStore::open(dir.path().join("agent.sqlite")).unwrap());
        let mock = Arc::new(MockModel::new());
        script(&mock);
        let model: DynModel = mock;
        let runs = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(AtomicUsize::new(0));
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
        let engine = Engine::builder(store, agent(dir.path(), more), model, "m")
            .turn_keys(<dyn TurnKeys>::ephemeral().unwrap())
            .tools(ToolSet::new().tool(effect))
            .plugin(AsksBeforeEffect(asked.clone()))
            .start()
            .await
            .unwrap();
        Self {
            _dir: dir,
            client: EngineAgentClient::new(engine, NAME),
            runs,
            asked,
        }
    }

    fn endpoint(&self) -> AgentEndpoint {
        self.client.endpoint(AgentId::new("helper"))
    }

    fn request(&self, message_id: &str, content: SendContent) -> SendRequest {
        SendRequest {
            endpoint: self.endpoint(),
            message_id: message_id.to_owned(),
            context_id: None,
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

    async fn drain(&self, req: SendRequest) -> Vec<AgentEnvelope> {
        let stream = self.client.send_stream(req).await.unwrap();
        tokio::time::timeout(WAIT, stream.map(Result::unwrap).collect::<Vec<_>>())
            .await
            .expect("the stream ended in time")
    }

    /// The first send, which ends on the run's pause.
    async fn first_send(&self) -> Asked {
        let envelopes = self
            .drain(self.request("m-1", SendContent::Text("write the notes".into())))
            .await;
        let first = envelopes.first().expect("an envelope");
        Asked {
            task: first.task_id.clone(),
            context: first.context_id.clone(),
            envelopes,
        }
    }

    /// The decision, as the dispatcher sends it to the run `asked` is about.
    fn decision(
        &self,
        asked: &Asked,
        message_id: &str,
        call_id: &str,
        decision: ToolApprovalDecision,
    ) -> SendRequest {
        let mut req = self.request(
            message_id,
            SendContent::Approval {
                call_id: call_id.to_owned(),
                decision,
            },
        );
        req.context_id = Some(asked.context.clone());
        req.task_id = Some(asked.task.clone());
        req
    }
}

struct Asked {
    task: String,
    context: String,
    envelopes: Vec<AgentEnvelope>,
}

impl Asked {
    fn asks(&self) -> Vec<&ToolApprovalAsked> {
        self.envelopes
            .iter()
            .filter_map(|e| match &e.update {
                Some(AgentUpdate::ToolApprovalAsked(a)) => Some(a),
                _ => None,
            })
            .collect()
    }

    fn the_ask(&self) -> &ToolApprovalAsked {
        let asks = self.asks();
        assert_eq!(asks.len(), 1, "one ask, once: {asks:?}");
        asks[0]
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

/// Runs a thread's pure core over what the agent said, as the application does.
fn blocked_thread(asked: &Asked) -> Snapshot {
    let (mut snapshot, _) = start_thread(
        GatePolicy::default(),
        &Input::UserMessage {
            parts: vec![],
            edge: None,
            user: user(),
            text: "write the notes".into(),
            message_id: Some("m-1".into()),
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
        },
    )
    .unwrap();
    for envelope in &asked.envelopes {
        if let Some(update) = envelope.update.clone() {
            snapshot = transition(&snapshot, &agent_input(update)).unwrap().0;
        }
    }
    snapshot
}

fn completed(envelopes: &[AgentEnvelope]) -> bool {
    envelopes.iter().rev().find_map(|e| e.task_state) == Some(AgentTaskState::Completed)
}

#[tokio::test]
async fn the_card_lists_approvals_v1() {
    let world = World::new(json!({"path": "notes.md"}), "done").await;
    let card = world.client.read_card(&world.endpoint()).await.unwrap();
    assert!(card.extensions.contains(&KnownExtension::Approvals));
}

/// The ask is data, before the status that pauses the run, once; it carries what runs, and the run
/// does not run it before the answer. Allow runs the call exactly once, and sending the same answer
/// again (a lost reply, a restart) runs nothing more.
#[tokio::test]
async fn a_held_call_is_asked_as_data_and_allow_runs_it_once() {
    let world = World::new(json!({"path": "notes.md"}), "Written.").await;
    let asked = world.first_send().await;
    let ask = asked.the_ask();
    assert_eq!(ask.call_id, CALL);
    assert_eq!(ask.tool, "effect");
    assert_eq!(ask.question, QUESTION);
    assert_eq!(
        ask.arguments.as_ref().map(|a| Value::Object(a.clone())),
        Some(json!({"path": "notes.md"})),
        "the arguments are what will run"
    );
    assert!(!ask.arguments_cut);
    assert_eq!(ask.run.as_deref(), Some(asked.task.as_str()));
    let at = asked
        .envelopes
        .iter()
        .position(|e| matches!(e.update, Some(AgentUpdate::ToolApprovalAsked(_))))
        .unwrap();
    let blocks = asked
        .envelopes
        .iter()
        .position(|e| e.task_state == Some(AgentTaskState::InputRequired))
        .expect("the unchanged input_required status");
    assert!(at < blocks, "the ask precedes the status that pauses");
    assert_eq!(
        asked.envelopes[at].key,
        orch_ports::IdemKey::Task(format!("a2a:{}:approval:{CALL}", asked.task))
    );
    assert_eq!(world.runs.load(SeqCst), 0, "nothing ran before the answer");

    // the pure core: the thread waits, and its ledger holds the call
    let blocked = blocked_thread(&asked);
    assert_eq!(blocked.state, ThreadState::Blocked);
    assert_eq!(blocked.job.approval.open.as_deref(), Some(CALL));
    let (queued, cmds) = transition(
        &blocked,
        &Input::Approval {
            user: user(),
            call_id: CALL.into(),
            decision: ToolApprovalDecision::Allow,
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
        },
    )
    .unwrap();
    assert_eq!(queued.state, ThreadState::Queued);
    let Some(Command::DelegateApproval {
        call_id, decision, ..
    }) = cmds
        .iter()
        .find(|c| matches!(c, Command::DelegateApproval { .. }))
    else {
        panic!("no delegation of the decision")
    };

    // the adapter hands it to the run typed, and the run goes on to its end
    let after = world
        .drain(world.decision(&asked, "a-1", call_id, decision.clone()))
        .await;
    assert!(
        after
            .iter()
            .all(|e| !matches!(e.update, Some(AgentUpdate::ToolApprovalAsked(_)))),
        "the answered call is not asked again"
    );
    assert!(completed(&after), "{after:?}");
    assert_eq!(world.runs.load(SeqCst), 1, "the call ran");

    // the same answer again is delivered already: not an error, and nothing runs twice
    let again = world
        .drain(world.decision(&asked, "a-1b", CALL, ToolApprovalDecision::Allow))
        .await;
    assert!(completed(&again), "{again:?}");
    assert_eq!(world.runs.load(SeqCst), 1, "at most once");
}

/// Guard 4: a refusal with no reason is enough. The call never runs, and the run goes on.
#[tokio::test]
async fn a_refusal_without_a_reason_is_enough_and_the_run_goes_on() {
    let world = World::new(json!({"path": "notes.md"}), "Left alone.").await;
    let asked = world.first_send().await;
    asked.the_ask();
    let after = world
        .drain(world.decision(
            &asked,
            "a-1",
            CALL,
            ToolApprovalDecision::Refuse { reason: None },
        ))
        .await;
    assert!(completed(&after), "the run went on: {after:?}");
    assert_eq!(world.runs.load(SeqCst), 0, "the call never ran");
}

/// An answer for another call is refused and delivers nothing: the run keeps waiting for its own.
#[tokio::test]
async fn an_answer_for_another_call_is_refused_and_the_run_keeps_waiting() {
    let world = World::new(json!({"path": "notes.md"}), "Written.").await;
    let asked = world.first_send().await;
    let err = world
        .client
        .send_stream(world.decision(&asked, "a-1", "call-9", ToolApprovalDecision::Allow))
        .await
        .err()
        .expect("refused");
    assert!(matches!(err, AgentError::Rejected(_)), "{err:?}");
    assert_eq!(world.runs.load(SeqCst), 0);
    // still waiting: its own call, answered now, runs
    let after = world
        .drain(world.decision(&asked, "a-2", CALL, ToolApprovalDecision::Allow))
        .await;
    assert!(completed(&after));
    assert_eq!(world.runs.load(SeqCst), 1);
}

/// An answer that names no waiting task is refused: the adapter never guesses a run.
#[tokio::test]
async fn an_answer_without_a_task_is_refused() {
    let world = World::new(json!({"path": "notes.md"}), "Written.").await;
    world.first_send().await;
    let req = world.request(
        "a-1",
        SendContent::Approval {
            call_id: CALL.into(),
            decision: ToolApprovalDecision::Allow,
        },
    );
    let err = world.client.send_stream(req).await.err().expect("refused");
    assert!(matches!(err, AgentError::Rejected(_)), "{err:?}");
    assert_eq!(world.runs.load(SeqCst), 0);
}

/// Guard 6: the arguments shown are exactly what will run, else the ask says they are cut.
#[tokio::test]
async fn cut_arguments_are_flagged_and_exact_ones_are_not() {
    // a string past the engine's 512 characters: cut by the engine, ending in an ellipsis
    let long = World::new(json!({"path": "n".repeat(600)}), "x").await;
    let asked = long.first_send().await;
    let ask = asked.the_ask();
    let shown = ask.arguments.as_ref().unwrap()["path"].as_str().unwrap();
    assert_eq!(shown.chars().count(), 512);
    assert!(shown.ends_with('…'));
    assert!(ask.arguments_cut, "a cut string says so");

    // an input past its byte bound: the engine replaces it by its size
    let many: serde_json::Map<String, Value> = (0..12)
        .map(|n| (format!("k{n}"), Value::String("v".repeat(500))))
        .collect();
    let big = World::new(Value::Object(many), "x").await;
    let asked = big.first_send().await;
    let ask = asked.the_ask();
    assert_eq!(
        ask.arguments.as_ref().and_then(|a| a.get("_cut")),
        Some(&Value::Bool(true))
    );
    assert!(ask.arguments_cut, "a replaced input says so");

    // no arguments shown: the engine sends none for an empty call, and for a call whose steps
    // carry no input; the two cannot be told apart, so the ask never claims them exact
    let none = World::new(json!({}), "x").await;
    let asked = none.first_send().await;
    let ask = asked.the_ask();
    assert_eq!(ask.arguments, None);
    assert!(ask.arguments_cut, "missing arguments are not what runs");

    // exact arguments, even of 511 characters, are not cut
    let exact = World::new(json!({"path": "n".repeat(511)}), "x").await;
    let asked = exact.first_send().await;
    assert!(!asked.the_ask().arguments_cut);
}

/// What the ledger answers a late press, from the first answer, through the core (guard 2 over a
/// real run: the call ran once, the loser is told who answered).
#[tokio::test]
async fn the_loser_of_two_presses_is_told_who_answered_and_the_call_ran_once() {
    let world = World::new(json!({"path": "notes.md"}), "Written.").await;
    let asked = world.first_send().await;
    let blocked = blocked_thread(&asked);
    let press = |decision| Input::Approval {
        user: user(),
        call_id: CALL.into(),
        decision,
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
    };
    let (after, _) = transition(&blocked, &press(ToolApprovalDecision::Allow)).unwrap();
    assert_eq!(
        after.job.approval.answered,
        Some(AnsweredCall {
            call_id: CALL.into(),
            by: ToolApprovalBy::Person
        })
    );
    // the second press, from the same state the first read: the commit's version check makes the
    // loser re-run the transition on the committed job, which is `after`
    let err = transition(
        &after,
        &press(ToolApprovalDecision::Refuse { reason: None }),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        orch_core::TransitionError::ApprovalNotOpen {
            answered_by: Some(ToolApprovalBy::Person),
            ..
        }
    ));
    // only the winner's decision reaches the run
    let sent = world
        .drain(world.decision(&asked, "a-1", CALL, ToolApprovalDecision::Allow))
        .await;
    assert!(completed(&sent));
    assert_eq!(world.runs.load(SeqCst), 1);
}

/// Guard 1 and 5, at the engine: a schedule's firing and a helper's round are runs nobody can
/// approve. adam reads the hook's ask as a denial, so nothing parks, nothing hangs, the call never
/// runs, and an answer for such a run is refused: the parent has nothing to answer for.
#[tokio::test]
async fn a_schedules_firing_parks_nothing_and_its_answer_is_refused() {
    let world = World::build(
        &[(
            "agent/schedules/soon.md",
            "---\nafter: 1s\n---\nWrite the notes.\n",
        )],
        |mock| {
            mock.push_tool_calls(vec![effect_call(json!({"path": "notes.md"}))])
                .push_text("Could not write.");
        },
    )
    .await;
    let engine = world.client.engine();
    let fired = tokio::time::timeout(WAIT, async {
        loop {
            let firings = engine
                .firings(orch_agent_adam::adam_engine::FiringQuery::new())
                .await
                .unwrap();
            if let Some(f) = firings
                .items
                .into_iter()
                .find(|f| f.info.state.is_terminal())
            {
                return f.info;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the firing ended: nothing hangs on an ask nobody can answer");
    assert_eq!(world.asked.load(SeqCst), 1, "the hook was consulted");
    assert_eq!(world.runs.load(SeqCst), 0, "the call never ran");
    assert!(fired.approval.is_none(), "nothing parked");
    let run = fired.run.0.to_string();
    let mut req = world.request(
        "a-1",
        SendContent::Approval {
            call_id: CALL.into(),
            decision: ToolApprovalDecision::Allow,
        },
    );
    req.task_id = Some(run);
    let err = world.client.send_stream(req).await.err().expect("refused");
    assert!(matches!(err, AgentError::TaskNotFound(_)), "{err:?}");
    assert_eq!(world.runs.load(SeqCst), 0);
}

/// Guard 5, current behaviour: a helper session's round is a child, adam reads its ask as a denial,
/// and the parent's conversation is never asked to answer it.
#[tokio::test]
async fn a_helpers_ask_is_denied_by_the_engine_and_nothing_waits_for_the_parent() {
    use orch_agent_adam::adam_engine::{RunState, Say, StartSession};
    let world = World::build(
        &[(
            "agent/subagents/planner.md",
            "---\ndescription: Plans the work.\ntools: [effect]\n---\nYou plan.\n",
        )],
        |mock| {
            mock.push_text("Hello.")
                .push_tool_calls(vec![effect_call(json!({"path": "notes.md"}))])
                .push_text("Could not write.");
        },
    )
    .await;
    let engine = world.client.engine();
    let parent = engine.send(None, Say::new("hi")).await.unwrap();
    let wait = |run| async move {
        tokio::time::timeout(WAIT, async {
            loop {
                let info = engine.get(run).await.unwrap().expect("the run");
                if info.state.is_terminal() || info.state == RunState::AwaitingApproval {
                    return info;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("nothing hangs")
    };
    wait(parent.run).await;
    let session = engine
        .start_session(
            &parent.conversation,
            StartSession::new("planner", "Plan the notes"),
            Say::with_id("start-1", "write the notes"),
        )
        .await
        .unwrap();
    let round = wait(session.run).await;
    assert_ne!(
        round.state,
        RunState::AwaitingApproval,
        "a helper's ask never parks the run for a person"
    );
    assert!(round.approval.is_none());
    assert_eq!(world.runs.load(SeqCst), 0, "the call never ran");
    assert_eq!(
        world.asked.load(SeqCst),
        1,
        "the hook was consulted, and its ask read as a denial"
    );
    // An answer sent for the helper's run, as if it were the parent's, runs nothing: the run has
    // ended, and the engine has nothing to approve. (The orchestrator never sends one: the core
    // refuses an answer on a helper session's thread, `approval_of_helper`.)
    let mut req = world.request(
        "a-1",
        SendContent::Approval {
            call_id: CALL.into(),
            decision: ToolApprovalDecision::Allow,
        },
    );
    req.task_id = Some(session.run.0.to_string());
    let _ = world.client.send_stream(req).await;
    assert_eq!(world.runs.load(SeqCst), 0, "the call never ran");
}
