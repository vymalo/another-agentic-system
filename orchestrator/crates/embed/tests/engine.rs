//! The application's own agent, through the adapter it links (`orch-agent-adam`'s `EngineAgentClient`,
//! ADR 0076 decision 5): a model the person picks for a thread's first message reaches the model, one
//! the agent does not offer is refused before anything is written, a later message picks for itself,
//! and the reasoning and the words of the reply reach the live AG-UI stream while the agent writes
//! them, then the log.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures::StreamExt as _;
use futures::stream::BoxStream;
use orch_agent_adam::EngineAgentClient;
use orch_agent_adam::adam_engine::Engine;
use orch_agent_adam::adam_engine::adam_agent_fs::{Dir, Strictness};
use orch_agent_adam::adam_engine::adam_assembly::AgentDef;
use orch_agent_adam::adam_engine::adam_core::{DynStore, TurnKeys};
use orch_agent_adam::adam_engine::adam_model::{
    DynModel, MockModel, ModelClient, ModelDelta, ModelError, ModelProfile, ModelProfiles,
    ModelRequest, ModelResponse,
};
use orch_agent_adam::adam_store_sqlite::SqliteStore;
use orch_agui_projection::Frame;
use orch_app::{AgentDirectory, AgentEntry, AppError};
use orch_core::{AgentId, EventBody, ModelPick, UserId};
use orch_embed::{EmbedError, Embedded};
use tokio::sync::Semaphore;

const WAIT: Duration = Duration::from_secs(30);

/// The scripted model, held until the test lets each call through.
struct Held {
    mock: Arc<MockModel>,
    gate: Arc<Semaphore>,
}

#[async_trait]
impl ModelClient for Held {
    async fn complete(&self, req: ModelRequest) -> Result<ModelResponse, ModelError> {
        let _pass = self.gate.acquire().await.expect("the gate is open");
        self.mock.complete(req).await
    }

    async fn stream(
        &self,
        req: ModelRequest,
    ) -> Result<BoxStream<'static, Result<ModelDelta, ModelError>>, ModelError> {
        let _pass = self.gate.acquire().await.expect("the gate is open");
        // The reasoning in two pieces, a moment apart, as a model writes it: the first is live well
        // before the whole is logged. The scripted response's own reasoning delta is left out.
        let reply = self
            .mock
            .stream(req)
            .await?
            .filter(|delta| std::future::ready(!matches!(delta, Ok(ModelDelta::Reasoning(_)))));
        let pieces =
            futures::stream::iter(["The capital ", "of France."]).then(|piece| async move {
                tokio::time::sleep(Duration::from_millis(200)).await;
                Ok(ModelDelta::Reasoning(piece.to_owned()))
            });
        Ok(pieces.chain(reply).boxed())
    }
}

struct World {
    _dir: tempfile::TempDir,
    mock: Arc<MockModel>,
    gate: Arc<Semaphore>,
    embed: Embedded<EngineAgentClient>,
    agent: AgentId,
}

async fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("folder");
    std::fs::create_dir_all(folder.join("agent")).unwrap();
    std::fs::write(
        folder.join("agent/instructions.md"),
        "---\nname: chat\ndescription: Talks with the person.\n---\nYou chat.\n",
    )
    .unwrap();
    let agent = AgentDef::from_source(&Dir::new(&folder), Strictness::Lenient)
        .unwrap()
        .remove(0);
    let mut profiles = ModelProfiles::default();
    for alias in ["m", "fast"] {
        profiles
            .profiles
            .insert(alias.to_owned(), ModelProfile::default());
    }
    let mock = Arc::new(MockModel::new());
    let gate = Arc::new(Semaphore::new(0));
    let model: DynModel = Arc::new(Held {
        mock: mock.clone(),
        gate: gate.clone(),
    });
    let store: DynStore = Arc::new(SqliteStore::open(dir.path().join("agent.sqlite")).unwrap());
    let engine = Engine::builder(store, agent, model, "m")
        .models(profiles.clone())
        .turn_keys(<dyn TurnKeys>::ephemeral().unwrap())
        .start()
        .await
        .unwrap();
    let client = EngineAgentClient::new(engine, "adam").with_models(&profiles, "m");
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
        mock,
        gate,
        embed,
        agent,
    }
}

/// The frame as its JSON text, to look for an event type and a member.
fn json(frame: &Frame) -> String {
    serde_json::to_string(&frame.event).unwrap()
}

#[tokio::test]
async fn the_picked_model_reaches_the_model_and_reasoning_streams_live_then_into_the_log() {
    let w = world().await;
    let mut answer = ModelResponse::text("Paris.");
    answer.reasoning = Some("The capital of France.".to_owned());
    w.mock.push_response(answer);

    let thread = w.embed.new_thread_id();
    w.embed
        .create_thread_with_pick(
            thread,
            &w.agent,
            "Capital of France?",
            Vec::new(),
            Some(ModelPick::model("fast").unwrap()),
        )
        .await
        .unwrap();
    // The model writes once the agent's invocation is open on the stream, as a model that takes a
    // moment to start does.
    let mut stream = w.embed.stream_agui_live(thread).await.unwrap();
    let mut frames = Vec::new();
    tokio::time::timeout(WAIT, async {
        while let Some(frame) = stream.next().await {
            let opened = json(&frame).contains("SUBAGENT_STARTED");
            frames.push(frame);
            if opened {
                return;
            }
        }
    })
    .await
    .expect("the agent's invocation opened");
    w.gate.add_permits(1);
    tokio::time::timeout(WAIT, async {
        while let Some(frame) = stream.next().await {
            frames.push(frame);
        }
    })
    .await
    .expect("the run finished in time");

    assert_eq!(w.mock.requests()[0].model, "fast", "the picked model");
    let live: Vec<String> = frames
        .iter()
        .filter(|f| f.resume_id.is_none())
        .map(json)
        .filter(|text| text.contains("vymalo.live"))
        .collect();
    assert!(
        live.iter().any(|t| t.contains("REASONING_MESSAGE_CONTENT")),
        "live reasoning: {live:#?}"
    );
    assert!(
        live.iter().any(|t| t.contains("TEXT_MESSAGE_CONTENT")),
        "live words: {live:#?}"
    );
    let all: Vec<String> = frames.iter().map(json).collect();
    assert!(all.last().unwrap().contains("RUN_FINISHED"), "{all:#?}");

    // The log holds the reasoning and the answer whole.
    let events = w.embed.events(thread).await.unwrap();
    assert!(events.iter().any(|e| matches!(
        &e.body,
        EventBody::AgentReasoning(r) if r.text == "The capital of France."
    )));
    assert!(
        events
            .iter()
            .any(|e| format!("{:?}", e.body).contains("Paris."))
    );

    // A later message picks for itself, under the client's id.
    w.mock.push_text("Berlin.");
    w.gate.add_permits(1);
    w.embed
        .post_message_with_pick(
            thread,
            Some("c-2"),
            "And Germany?",
            Vec::new(),
            Some(ModelPick::model("fast").unwrap()),
        )
        .await
        .unwrap();
    tokio::time::timeout(WAIT, async {
        while w.mock.requests().len() < 2 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the second message reached the model");
    assert_eq!(w.mock.requests()[1].model, "fast");
}

#[tokio::test]
async fn a_model_the_agent_does_not_offer_is_refused_before_anything_is_written() {
    let w = world().await;
    let thread = w.embed.new_thread_id();
    let refused = w
        .embed
        .create_thread_with_pick(
            thread,
            &w.agent,
            "hi",
            Vec::new(),
            Some(ModelPick::model("deep").unwrap()),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(refused, EmbedError::App(AppError::PickNotOffered(_))),
        "{refused:?}"
    );
    assert!(w.embed.read_thread(thread).await.is_err(), "no thread");
    assert!(w.mock.requests().is_empty());
}
