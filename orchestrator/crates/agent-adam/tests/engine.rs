//! The embedded build (ADR 0076 decision 5): `EngineAgentClient` over an `adam_engine::Engine` on adam's
//! SQLite store, with adam's scripted model (`adam_model::MockModel`). A message's reasoning and answer
//! reach the envelopes the A2A mapping gives a remote agent's, a picked model reaches the model and its
//! usage report names it, a host
//! tool is called with the root run, an approval waits for the person and is answered by the next
//! message, a waiting run is cancelled, and what the agent does not take is refused, never dropped.
#![cfg(feature = "embedded")]
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures::StreamExt as _;
use orch_agent_adam::adam_engine::adam_agent_fs::{Dir, Strictness};
use orch_agent_adam::adam_engine::adam_assembly::AgentDef;
use orch_agent_adam::adam_engine::adam_core::{DynStore, TurnKeys};
use orch_agent_adam::adam_engine::adam_llm_agent::{
    Decision as PluginDecision, HookResult, HookedCall, Plugin,
};
use orch_agent_adam::adam_engine::adam_model::{
    DynModel, InputModalities, MockModel, ModelClient, ModelDelta, ModelError, ModelJobs,
    ModelProfile, ModelProfiles, ModelRequest, ModelResponse, ReasoningEffort as EngineEffort,
    Serves, ToolCall, Wire,
};
use orch_agent_adam::adam_engine::{Engine, EngineBuilder};
use orch_agent_adam::adam_store_sqlite::SqliteStore;
use orch_agent_adam::{
    EngineAgentClient, HostToolCall, HostToolOutcome, HostToolSpec, HostTools, RunFollower,
    host_tools,
};
use orch_core::{
    AgentId, AgentTaskState, AgentUpdate, Classify as _, ErrorClass, KnownExtension, LiveEnd,
    LiveKind, MessagePurpose, ModelId, ModelPick, ReasoningEffort, StepState, ThreadId,
    UsageUpdate,
};
use orch_ports::{
    AgentClient as _, AgentEndpoint, AgentEnvelope, AgentError, IdemKey, SendContent, SendRequest,
    TaskHandle,
};
use serde_json::json;
use tokio::sync::Mutex;

const WAIT: Duration = Duration::from_secs(30);
const NAME: &str = "adam";

/// The agent's folder, written to a directory of its own.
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

/// The models the person may pick: `m`, the engine's own, and `fast`.
fn profiles() -> ModelProfiles {
    let mut profiles = ModelProfiles::default();
    for alias in ["m", "fast"] {
        profiles
            .profiles
            .insert(alias.to_owned(), ModelProfile::default());
    }
    profiles
}

/// The scripted model behind a gate. The engine's live pieces are best effort: a subscriber gets
/// what the run said since it last changed state, so a run that finishes before the stream is
/// attached says its words whole and no live piece. Held, the model answers only after
/// [`World::send`] has the stream, which is what a test of the live pieces needs on a loaded host.
struct Gated {
    inner: Arc<MockModel>,
    open: tokio::sync::watch::Sender<bool>,
}

impl Gated {
    async fn through(&self) {
        let mut open = self.open.subscribe();
        // `wait_for` returns at once when the gate is open; the sender outlives every receiver.
        let _ = open.wait_for(|open| *open).await;
    }
}

#[async_trait]
impl ModelClient for Gated {
    async fn complete(&self, req: ModelRequest) -> Result<ModelResponse, ModelError> {
        self.through().await;
        self.inner.complete(req).await
    }

    async fn stream(
        &self,
        req: ModelRequest,
    ) -> Result<futures::stream::BoxStream<'static, Result<ModelDelta, ModelError>>, ModelError>
    {
        self.through().await;
        self.inner.stream(req).await
    }

    fn wire(&self) -> Wire {
        self.inner.wire()
    }

    fn endpoint(&self) -> Option<&str> {
        self.inner.endpoint()
    }

    fn provider(&self) -> Option<&str> {
        self.inner.provider()
    }

    fn context_window(&self, model: &str) -> Option<u64> {
        self.inner.context_window(model)
    }

    fn input_modalities(&self, model: &str) -> InputModalities {
        self.inner.input_modalities(model)
    }

    fn profile(&self, model: &str) -> Option<&ModelProfile> {
        self.inner.profile(model)
    }

    fn serves(&self, model: &str) -> Serves {
        self.inner.serves(model)
    }

    fn jobs(&self) -> Option<&dyn ModelJobs> {
        self.inner.jobs()
    }
}

struct World {
    _dir: tempfile::TempDir,
    mock: Arc<MockModel>,
    gate: tokio::sync::watch::Sender<bool>,
    client: EngineAgentClient,
}

impl World {
    async fn new(build: impl FnOnce(EngineBuilder) -> EngineBuilder) -> Self {
        Self::with_profiles(profiles(), build).await
    }

    async fn with_profiles(
        profiles: ModelProfiles,
        build: impl FnOnce(EngineBuilder) -> EngineBuilder,
    ) -> Self {
        Self::assembled(profiles, build, &[]).await
    }

    /// A world whose card lists `input_modes`: the types of file it takes (`file-refs/v1`).
    async fn taking(
        build: impl FnOnce(EngineBuilder) -> EngineBuilder,
        input_modes: &[&str],
    ) -> Self {
        Self::assembled(profiles(), build, input_modes).await
    }

    async fn assembled(
        profiles: ModelProfiles,
        build: impl FnOnce(EngineBuilder) -> EngineBuilder,
        input_modes: &[&str],
    ) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store: DynStore = Arc::new(SqliteStore::open(dir.path().join("agent.sqlite")).unwrap());
        let mock = Arc::new(MockModel::new());
        let (gate, _) = tokio::sync::watch::channel(true);
        let model: DynModel = Arc::new(Gated {
            inner: mock.clone(),
            open: gate.clone(),
        });
        let engine = build(
            Engine::builder(store, agent(dir.path()), model, "m")
                .models(profiles.clone())
                .turn_keys(<dyn TurnKeys>::ephemeral().unwrap()),
        )
        .start()
        .await
        .unwrap();
        let client = EngineAgentClient::new(engine, NAME)
            .with_description("adam, on this device")
            .with_models(&profiles, "m");
        let client = if input_modes.is_empty() {
            client
        } else {
            client.with_input_modes(input_modes.iter().map(|mode| (*mode).to_owned()).collect())
        };
        Self {
            _dir: dir,
            mock,
            gate,
            client,
        }
    }

    /// The model waits until [`send`](Self::send) holds the stream of the run, so none of the run's
    /// live pieces is said before anyone listens.
    fn hold_the_model(&self) {
        self.gate.send_replace(false);
    }

    fn endpoint(&self) -> AgentEndpoint {
        self.client.endpoint(AgentId::new("helper"))
    }

    fn request(&self, message_id: &str, context: Option<&str>, text: &str) -> SendRequest {
        SendRequest {
            endpoint: self.endpoint(),
            message_id: message_id.to_owned(),
            context_id: context.map(str::to_owned),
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

    async fn send(&self, req: SendRequest) -> Vec<AgentEnvelope> {
        let stream = self.client.send_stream(req).await.unwrap();
        self.gate.send_replace(true);
        tokio::time::timeout(WAIT, stream.map(Result::unwrap).collect::<Vec<_>>())
            .await
            .expect("the stream ended in time")
    }
}

fn last_state(envelopes: &[AgentEnvelope]) -> Option<AgentTaskState> {
    envelopes.iter().rev().find_map(|e| e.task_state)
}

#[tokio::test]
async fn the_card_lists_the_models_and_what_the_engine_takes() {
    let world = World::new(|b| b).await;
    let card = world.client.read_card(&world.endpoint()).await.unwrap();
    let offer = card.pick.model.offer().expect("model-pick/v1 is offered");
    assert_eq!(offer.ids(), ["fast", "m"]);
    assert_eq!(
        offer.default.as_ref().map(ToString::to_string).as_deref(),
        Some("m")
    );
    assert!(
        card.pick.effort.offer().is_none(),
        "no model lists a level, so no effort per message"
    );
    assert!(card.offers(KnownExtension::Steer));
    assert!(card.offers(KnownExtension::TextStream));
    assert!(
        card.offers(KnownExtension::Usage),
        "each model call is reported"
    );
    assert!(
        !card.offers(KnownExtension::FileRefs),
        "no input mode given"
    );
    let other = AgentEndpoint::local(AgentId::new("x"), "echo");
    assert_eq!(
        world.client.read_card(&other).await.unwrap_err().class(),
        ErrorClass::Transient
    );
}

#[tokio::test]
async fn reasoning_and_the_answer_reach_the_envelopes_of_a_remote_agent_and_the_pick_the_model() {
    let world = World::new(|b| b).await;
    // live pieces are best effort: a run done before the stream is attached has none
    world.hold_the_model();
    let mut answer = ModelResponse::text("Paris.");
    answer.reasoning = Some("The capital of France.".to_owned());
    world.mock.push_response(answer);

    let mut req = world.request("m-1", None, "Capital of France?");
    req.pick = Some(ModelPick::model("fast").unwrap());
    let envelopes = world.send(req).await;

    assert_eq!(world.mock.requests()[0].model, "fast", "the picked model");
    let run = envelopes[0].task_id.clone();
    assert_eq!(envelopes[0].task_state, Some(AgentTaskState::Submitted));
    assert_eq!(
        envelopes[1].key,
        IdemKey::Turn(format!("{}:status:working", envelopes[0].task_id)),
        "the engine took it: the run works"
    );
    assert!(envelopes.iter().all(|e| e.task_id == run));

    // the run says it works before its first piece, as an A2A agent does
    let first_live = envelopes
        .iter()
        .position(|e| e.live.is_some())
        .unwrap_or_else(|| panic!("no live piece: {envelopes:#?}"));
    assert!(
        envelopes[..first_live]
            .iter()
            .any(|e| e.task_state == Some(AgentTaskState::Working)),
        "{envelopes:#?}"
    );

    // reasoning: live pieces, then the whole, keyed as the A2A mapping keys it
    let live_reasoning: Vec<_> = envelopes
        .iter()
        .filter_map(|e| {
            e.live
                .as_ref()
                .filter(|c| c.kind == LiveKind::Reasoning)
                .map(|c| (e, c))
        })
        .collect();
    assert!(!live_reasoning.is_empty(), "{envelopes:#?}");
    let (first, chunk) = live_reasoning[0];
    assert!(first.update.is_none());
    assert_eq!(
        first.key,
        IdemKey::Turn(format!("{run}:live:{}:{}", chunk.message_id, chunk.offset))
    );
    let stream = chunk.message_id.clone();
    let whole = envelopes
        .iter()
        .find(|e| matches!(e.update, Some(AgentUpdate::Reasoning { .. })))
        .expect("the whole reasoning");
    assert_eq!(
        whole.key,
        IdemKey::Task(format!("a2a:{run}:reasoning:{stream}"))
    );
    assert_eq!(
        whole.update,
        Some(AgentUpdate::Reasoning {
            message_id: stream,
            text: "The capital of France.".to_owned(),
            truncated: false,
        })
    );

    // the answer: live pieces, the whole under the stream's id, then `completed` with it
    let reply = envelopes
        .iter()
        .find_map(|e| e.live.as_ref().filter(|c| c.kind == LiveKind::Reply))
        .expect("the reply streams");
    assert!(
        envelopes
            .iter()
            .filter_map(|e| e.live.as_ref())
            .any(|c| c.kind == LiveKind::Reply && c.end == LiveEnd::Last)
    );
    let message = envelopes
        .iter()
        .find(|e| matches!(e.update, Some(AgentUpdate::Message { .. })))
        .expect("the answer as a message");
    assert_eq!(
        message.key,
        IdemKey::Task(format!("a2a:msg:{}", reply.message_id))
    );
    assert_eq!(
        message.update,
        Some(AgentUpdate::Message {
            message_id: reply.message_id.clone(),
            text: "Paris.".to_owned(),
            is_final: true,
            purpose: Some(MessagePurpose::Answer),
        })
    );
    let end = envelopes.last().unwrap();
    assert_eq!(end.key, IdemKey::Turn(format!("{run}:status:completed")));
    assert_eq!(
        end.update,
        Some(AgentUpdate::Status {
            network_tier: None,
            state: AgentTaskState::Completed,
            detail: Some("Paris.".to_owned()),
            tier: None,
        })
    );

    // the model call is reported with the model that served it, under the A2A mapping's key, before the end
    let (at, call) = envelopes
        .iter()
        .enumerate()
        .find_map(|(at, e)| match &e.update {
            Some(AgentUpdate::Usage(UsageUpdate::Call(call))) => Some((at, call)),
            _ => None,
        })
        .expect("the call's usage report");
    assert_eq!(call.model, "fast", "the picked model, not the agent's own");
    assert_eq!(call.task, run);
    assert_eq!(call.step, None, "the agent's own call");
    assert_eq!(
        envelopes[at].key,
        IdemKey::Task(format!("a2a:{run}:usage:{}", call.call))
    );
    assert!(at < envelopes.len() - 1);

    // a poll says the same end
    let handle = TaskHandle {
        endpoint: world.endpoint(),
        task_id: run.clone(),
        person: None,
    };
    let snapshot = world.client.get_task(&handle).await.unwrap();
    assert_eq!(snapshot.state, AgentTaskState::Completed);
    assert_eq!(snapshot.envelopes[0].key, end.key);
    // and a finished task is not re-attached to
    assert!(matches!(
        world.client.resubscribe(&handle).await.err(),
        Some(AgentError::TaskNotFound(_))
    ));
}

/// The application's tool: it records each call, and answers with the run it was called for.
#[derive(Default)]
struct Browser(Mutex<Vec<HostToolCall>>);

#[async_trait]
impl HostTools for Browser {
    async fn call(&self, call: HostToolCall) -> HostToolOutcome {
        let answer = HostToolOutcome::Text(format!("opened for {}", call.run));
        self.0.lock().await.push(call);
        answer
    }
}

/// Asks the person before every call of `open_page`.
struct AsksBeforeOpening;

impl Plugin for AsksBeforeOpening {
    fn name(&self) -> &str {
        "asks"
    }

    fn before_tool(&self, call: &mut HookedCall<'_>) -> HookResult {
        Ok(if call.tool == "open_page" {
            PluginDecision::Ask("Open the page?".into())
        } else {
            PluginDecision::Continue
        })
    }
}

/// A run that was followed, and the thread it was followed for.
type Follow = (String, Option<ThreadId>);

/// Which runs were followed, for which thread.
#[derive(Default)]
struct Followed(Arc<Mutex<Vec<Follow>>>);

impl RunFollower for Followed {
    fn follow(&self, run: &str, thread: Option<&ThreadId>) -> Option<Box<dyn Send>> {
        self.0
            .try_lock()
            .expect("one stream at a time")
            .push((run.to_owned(), thread.copied()));
        None
    }
}

#[tokio::test]
async fn a_host_tool_waits_for_the_persons_approval_and_is_called_with_the_root_run() {
    let browser = Arc::new(Browser::default());
    let tools = host_tools(
        [HostToolSpec {
            name: "open_page".to_owned(),
            description: "Opens a page in the app's browser.".to_owned(),
            parameters: json!({"type": "object", "properties": {"url": {"type": "string"}}}),
        }],
        browser.clone(),
    );
    let world = World::new(|b| b.tools(tools).plugin(AsksBeforeOpening)).await;
    let followed = Followed::default();
    let seen = followed.0.clone();
    let world = World {
        client: world.client.clone().with_run_follower(Arc::new(followed)),
        ..world
    };
    world
        .mock
        .push_response(ModelResponse::tool_calls(vec![ToolCall::new(
            "call-1",
            "open_page",
            json!({"url": "https://example.com"}),
        )]));
    world.mock.push_text("The page is open.");

    let mut req = world.request("m-1", None, "Open example.com");
    let thread = ThreadId(uuid::Uuid::now_v7());
    req.thread_tools = Some(orch_core::ToolsGrant::main(
        thread,
        1,
        AgentId::new("helper"),
    ));
    let asked = world.send(req).await;
    let run = asked[0].task_id.clone();
    let context = asked[0].context_id.clone();
    assert_eq!(last_state(&asked), Some(AgentTaskState::InputRequired));
    assert!(
        matches!(
            &asked.last().unwrap().update,
            Some(AgentUpdate::Status { detail: Some(q), .. }) if q.contains("Open the page?")
        ),
        "{asked:#?}"
    );
    assert!(
        browser.0.lock().await.is_empty(),
        "nothing runs before the yes"
    );
    assert_eq!(seen.lock().await.as_slice(), [(run.clone(), Some(thread))]);

    // the person's answer is the next message of the conversation
    let mut yes = world.request("m-2", Some(&context), "yes");
    yes.task_id = Some(run.clone());
    let answered = world.send(yes).await;
    assert!(
        answered.iter().all(|e| e.task_id == run),
        "the same run goes on"
    );
    assert_eq!(last_state(&answered), Some(AgentTaskState::Completed));
    let calls = browser.0.lock().await.clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].run, run, "called with the root run");
    assert_eq!(calls[0].arguments, json!({"url": "https://example.com"}));
    let steps: Vec<_> = answered
        .iter()
        .filter_map(|e| match &e.update {
            Some(AgentUpdate::Step(step)) => Some(step),
            _ => None,
        })
        .collect();
    assert!(
        steps
            .iter()
            .any(|s| s.id.starts_with(&format!("{run}/")) && s.state == StepState::Completed),
        "{steps:#?}"
    );
}

#[tokio::test]
async fn a_waiting_run_is_cancelled_and_a_steer_into_an_ended_run_is_refused() {
    let world = World::new(|b| {
        b.tools(host_tools(
            [HostToolSpec {
                name: "open_page".to_owned(),
                description: "Opens a page.".to_owned(),
                parameters: json!({"type": "object"}),
            }],
            Arc::new(Browser::default()),
        ))
        .plugin(AsksBeforeOpening)
    })
    .await;
    world
        .mock
        .push_response(ModelResponse::tool_calls(vec![ToolCall::new(
            "call-1",
            "open_page",
            json!({}),
        )]));
    let asked = world.send(world.request("m-1", None, "Open it")).await;
    let run = asked[0].task_id.clone();
    let handle = TaskHandle {
        endpoint: world.endpoint(),
        task_id: run.clone(),
        person: None,
    };
    let cancelled = world.client.cancel(&handle).await.unwrap();
    assert_eq!(cancelled.state, AgentTaskState::Canceled);

    let mut steer = world.request("m-2", Some(&asked[0].context_id), "faster");
    steer.steer = true;
    steer.task_id = Some(run);
    let refused = world
        .client
        .send_stream(steer)
        .await
        .err()
        .expect("refused");
    assert!(matches!(refused, AgentError::Rejected(_)), "{refused:?}");
}

/// `m` (the engine's own) takes `low` and `high`, and starts at `low`; `fast` takes `low` only.
fn leveled() -> ModelProfiles {
    ModelProfiles::parse_json(
        r#"{ "profiles": {
            "m": { "reasoningEfforts": ["low", "high"], "reasoningWire": "reasoning_effort",
                   "reasoningEffort": "low" },
            "fast": { "reasoningEfforts": ["low"], "reasoningWire": "reasoning_effort" }
        } }"#,
    )
    .unwrap()
}

#[tokio::test]
async fn the_card_lists_each_models_levels_and_a_listed_level_reaches_the_model() {
    let world = World::with_profiles(leveled(), |b| b).await;
    let card = world.client.read_card(&world.endpoint()).await.unwrap();
    let models = card.pick.model.offer().expect("model-pick/v1 is offered");
    let fast = ModelId::parse("fast").unwrap();
    assert_eq!(
        models.efforts_of(&fast),
        Some([ReasoningEffort::Low].as_slice())
    );
    assert_eq!(
        models.default_efforts,
        [ReasoningEffort::Low, ReasoningEffort::High]
    );
    let own = card.pick.effort.offer().expect("reasoning/v1 is offered");
    assert_eq!(own.efforts, [ReasoningEffort::Low, ReasoningEffort::High]);
    assert_eq!(own.default, Some(ReasoningEffort::Low));
    card.pick
        .check(&ModelPick::effort(ReasoningEffort::High))
        .expect("the dispatcher's check takes the agent's own level");

    world.mock.push_text("thought");
    let mut req = world.request("m-1", None, "think");
    req.pick = Some(ModelPick::effort(ReasoningEffort::High));
    let envelopes = world.send(req).await;
    assert_eq!(last_state(&envelopes), Some(AgentTaskState::Completed));
    let sent = world.mock.requests();
    assert_eq!(
        (sent[0].model.as_str(), sent[0].reasoning_effort),
        ("m", Some(EngineEffort::High))
    );
}

#[tokio::test]
async fn a_level_the_models_do_not_list_is_refused_never_dropped() {
    let world = World::with_profiles(leveled(), |b| b).await;
    // `m` lists no `max`; `fast`, picked, lists no `high` though `m` does.
    let mut own = world.request("m-1", None, "hi");
    own.pick = Some(ModelPick::effort(ReasoningEffort::Max));
    let mut picked = world.request("m-2", None, "hi");
    picked.pick = Some(ModelPick {
        model: Some(ModelId::parse("fast").unwrap()),
        reasoning_effort: Some(ReasoningEffort::High),
        limit: None,
    });
    for req in [own, picked] {
        let error = world.client.send_stream(req).await.err().expect("refused");
        assert_eq!(error.class(), ErrorClass::Unsupported, "{error:?}");
    }
    assert!(
        world.mock.requests().is_empty(),
        "nothing reached the model"
    );

    // A conversation on `fast`: a level that names no model is checked by the engine against
    // `fast`, which lists no `high`, and the send is refused.
    world.mock.push_text("on fast");
    let mut first = world.request("m-3", None, "hi");
    first.pick = Some(ModelPick::model("fast").unwrap());
    let envelopes = world.send(first).await;
    let context = envelopes
        .first()
        .map(|e| e.context_id.clone())
        .expect("the run names its conversation");
    let mut next = world.request("m-4", Some(&context), "think");
    next.pick = Some(ModelPick::effort(ReasoningEffort::High));
    let error = world.client.send_stream(next).await.err().expect("refused");
    assert!(matches!(error, AgentError::Rejected(_)), "{error:?}");
    assert_eq!(world.mock.requests().len(), 1, "only the first call");
}

#[tokio::test]
async fn a_level_for_a_model_that_lists_none_is_refused_by_the_card_check_with_nothing_offered() {
    let profiles = ModelProfiles::parse_json(
        r#"{ "profiles": {
            "m": { "reasoningEfforts": ["low", "high"], "reasoningWire": "reasoning_effort" },
            "plain": {}
        } }"#,
    )
    .unwrap();
    let world = World::with_profiles(profiles, |b| b).await;
    let card = world.client.read_card(&world.endpoint()).await.unwrap();
    let plain = ModelId::parse("plain").unwrap();
    let models = card.pick.model.offer().expect("model-pick/v1 is offered");
    assert_eq!(models.efforts_of(&plain), Some([].as_slice()));
    let refusal = card
        .pick
        .check(&ModelPick {
            model: Some(plain),
            reasoning_effort: Some(ReasoningEffort::Low),
            limit: None,
        })
        .expect_err("the dispatcher refuses it, the agent's own levels do not stand for `plain`");
    assert_eq!(refusal.code(), "reasoning_not_offered");
    assert!(refusal.offered().is_empty());
    // the model alone, and the agent's own model with a level it lists, are fine
    card.pick
        .check(&ModelPick::model("plain").unwrap())
        .unwrap();
    card.pick
        .check(&ModelPick {
            model: Some(ModelId::parse("m").unwrap()),
            reasoning_effort: Some(ReasoningEffort::High),
            limit: None,
        })
        .unwrap();
}

#[tokio::test]
async fn a_picked_model_takes_its_level_while_the_agents_own_model_lists_none() {
    let profiles = ModelProfiles::parse_json(
        r#"{ "profiles": {
            "m": {},
            "deep": { "reasoningEfforts": ["low", "high"], "reasoningWire": "reasoning_effort" }
        } }"#,
    )
    .unwrap();
    let world = World::with_profiles(profiles, |b| b).await;
    let card = world.client.read_card(&world.endpoint()).await.unwrap();
    let own = card
        .pick
        .effort
        .offer()
        .expect("reasoning/v1 is listed because a choice lists levels");
    assert!(own.efforts.is_empty(), "the agent's own model lists none");
    let deep = |level| ModelPick {
        model: Some(ModelId::parse("deep").unwrap()),
        reasoning_effort: Some(level),
        limit: None,
    };
    card.pick.check(&deep(ReasoningEffort::High)).unwrap();
    card.pick
        .check(&ModelPick::effort(ReasoningEffort::High))
        .expect_err("the agent's own model takes no level");

    world.mock.push_text("thought");
    let mut req = world.request("m-1", None, "think");
    req.pick = Some(deep(ReasoningEffort::High));
    let envelopes = world.send(req).await;
    assert_eq!(last_state(&envelopes), Some(AgentTaskState::Completed));
    let sent = world.mock.requests();
    assert_eq!(
        (sent[0].model.as_str(), sent[0].reasoning_effort),
        ("deep", Some(EngineEffort::High))
    );
}

#[tokio::test]
async fn a_message_with_no_level_keeps_the_models_default() {
    let world = World::with_profiles(leveled(), |b| b).await;
    world.mock.push_text("plain");
    let envelopes = world.send(world.request("m-1", None, "hi")).await;
    assert_eq!(last_state(&envelopes), Some(AgentTaskState::Completed));
    let sent = world.mock.requests();
    // A conversation's first message with no level: the request carries only what the profile itself
    // sets, never a level the person did not choose (`high`). adam keeps a level a later message
    // chose for the conversation: that is its rule, and the card says so to the app.
    assert_ne!(sent[0].reasoning_effort, Some(EngineEffort::High));
}

#[tokio::test]
async fn switching_the_model_does_not_carry_a_level_the_new_model_does_not_list() {
    let world = World::with_profiles(leveled(), |b| b).await;
    world.mock.push_text("first").push_text("second");
    let mut first = world.request("m-1", None, "think");
    first.pick = Some(ModelPick::effort(ReasoningEffort::High));
    let envelopes = world.send(first).await;
    let context = envelopes
        .first()
        .map(|e| e.context_id.clone())
        .expect("the run names its conversation");
    // The next message switches to `fast`, which lists no `high`, and names no level.
    let mut next = world.request("m-2", Some(&context), "again");
    next.pick = Some(ModelPick::model("fast").unwrap());
    let parked = world.send(next).await;
    // adam asks before it switches the model of a conversation: the run waits for a yes
    assert_eq!(last_state(&parked), Some(AgentTaskState::InputRequired));
    assert_eq!(world.mock.requests().len(), 1, "nothing reached `fast` yet");
    let mut yes = world.request("m-3", Some(&context), "yes");
    yes.task_id = Some(parked[0].task_id.clone());
    let envelopes = world.send(yes).await;
    assert_eq!(last_state(&envelopes), Some(AgentTaskState::Completed));
    let sent = world.mock.requests();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].reasoning_effort, Some(EngineEffort::High));
    assert_eq!(sent[1].model.as_str(), "fast");
    assert_ne!(
        sent[1].reasoning_effort,
        Some(EngineEffort::High),
        "`fast` lists no `high`"
    );
}

#[tokio::test]
async fn what_the_agent_does_not_take_is_refused_never_dropped() {
    let world = World::new(|b| b).await;
    let mut effort = world.request("m-1", None, "hi");
    effort.pick = Some(ModelPick::effort(ReasoningEffort::High));
    let mut unknown = world.request("m-2", None, "hi");
    unknown.pick = Some(ModelPick::model("deep").unwrap());
    let mut release = world.request("m-3", None, "hi");
    release.release = Some("canary".to_owned());
    for req in [effort, unknown, release] {
        let error = world.client.send_stream(req).await.err().expect("refused");
        assert!(
            matches!(error.class(), ErrorClass::Unsupported | ErrorClass::Invalid),
            "{error:?}"
        );
    }
    assert!(
        world.mock.requests().is_empty(),
        "nothing reached the model"
    );
}

/// A tool that does not answer until the test lets it, so the run is working while a message is
/// steered into it.
struct Held {
    reached: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

#[async_trait]
impl HostTools for Held {
    async fn call(&self, _: HostToolCall) -> HostToolOutcome {
        self.reached.notify_one();
        self.release.notified().await;
        HostToolOutcome::Text("done".to_owned())
    }
}

fn photo(file_id: &str) -> orch_ports::SendFile {
    orch_ports::SendFile {
        file_id: file_id.parse().unwrap(),
        media_type: "image/png".to_owned(),
        size: 2048,
        filename: Some("shot.png".to_owned()),
    }
}

const PHOTO_ID: &str = "file-0190c0de-0000-7000-8000-000000000001-0000000000000000000000000000000000000000000000000000000000000001";

/// A steer carries the message's file into the running task, which reads it at its next step:
/// the model's next request holds the file's id, and the card said it takes the type.
#[tokio::test]
async fn a_steer_carries_its_files_into_the_running_task() {
    let held = Arc::new(Held {
        reached: tokio::sync::Notify::new(),
        release: tokio::sync::Notify::new(),
    });
    let world = World::taking(
        |b| {
            b.tools(host_tools(
                [HostToolSpec {
                    name: "wait".to_owned(),
                    description: "Waits.".to_owned(),
                    parameters: json!({"type": "object"}),
                }],
                held.clone(),
            ))
        },
        &["image/*"],
    )
    .await;
    world
        .mock
        .push_response(ModelResponse::tool_calls(vec![ToolCall::new(
            "call-1",
            "wait",
            json!({}),
        )]));
    world.mock.push_response(ModelResponse::text("seen"));
    let first = world.request("m-1", None, "start");
    let mut stream = world.client.send_stream(first).await.unwrap();
    let task = stream.next().await.unwrap().unwrap().task_id;
    held.reached.notified().await;
    let mut steer = world.request("m-2", None, "and this picture");
    // the run the first send started is the task the steer names
    steer.steer = true;
    steer.task_id = Some(task);
    steer.files = vec![photo(PHOTO_ID)];
    let answer = world.send(steer).await;
    assert_eq!(last_state(&answer), Some(AgentTaskState::Working));
    held.release.notify_one();
    tokio::time::timeout(WAIT, stream.collect::<Vec<_>>())
        .await
        .expect("the run ended");
    let requests = world.mock.requests();
    assert_eq!(requests.len(), 2, "the run took one more step");
    let last = format!("{:?}", requests[1].messages.last().unwrap());
    assert!(last.contains("and this picture"), "{last}");
    assert!(
        last.contains("image/png"),
        "the file reached the model: {last}"
    );
}

/// A data part is never judged by the card's input modes: the engine carries it to the model, and an
/// app that never listed its type has always sent it.
#[tokio::test]
async fn a_data_part_is_carried_whatever_the_input_modes_say() {
    for modes in [&[][..], &["image/*"][..]] {
        let world = World::taking(|b| b, modes).await;
        world.mock.push_text("ok");
        let mut req = world.request("m-1", None, "look");
        req.data = vec![orch_ports::SendData {
            media_type: "application/vnd.another.pages+json".to_owned(),
            data: serde_json::json!({"pages": [1, 2]}),
        }];
        let stream = world.client.send_stream(req).await.expect("not refused");
        tokio::time::timeout(WAIT, stream.map(Result::unwrap).collect::<Vec<_>>())
            .await
            .expect("the run ends");
        assert_eq!(world.mock.requests().len(), 1, "the model was asked");
    }
}

/// An agent that takes no files, or not this type, is sent none: the message is refused before the
/// engine is asked, for a steer as for a first message, and never read without the file.
#[tokio::test]
async fn a_message_with_a_file_the_card_does_not_take_is_refused_before_the_engine() {
    for modes in [&[][..], &["application/pdf"][..]] {
        let world = World::taking(|b| b, modes).await;
        for steer in [false, true] {
            let mut req = world.request("m-1", None, "look");
            req.steer = steer;
            req.task_id = steer.then(|| "run".to_owned());
            req.files = vec![photo(PHOTO_ID)];
            let refused = world.client.send_stream(req).await.err().expect("refused");
            assert!(matches!(refused, AgentError::Unsupported(_)), "{refused:?}");
            assert!(!format!("{refused}").contains(PHOTO_ID), "{refused}");
        }
        assert!(
            world.mock.requests().is_empty(),
            "nothing reached the model"
        );
    }
}
