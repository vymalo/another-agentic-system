//! Test harness: the real router on a real TCP port over the in-memory stack with the model relay
//! mounted, tokens minted the way the A2A adapter mints them, and a scripted endpoint behind it.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, AgentEntry, AgentScope, App, AppConfig, Inbound, LimitsSettings,
    ModelRelaySettings, NewThread,
};
use orch_core::{
    AgentId, AgentTarget, Caller, Event, EventKind, ModelId, RelayModel, SignedPrompt, ThreadId,
    UserId,
};
use orch_ports::memory::{
    MemoryProfileAssignments, MemoryStore, MemoryWakeup, ScriptedAgent, ScriptedForwarder, SeqIds,
};
use orch_ports::{AgentEndpoint, IdGen, PortSet, SystemClock};
use orch_surface_model_relay::{ModelRelayConfig, Timeouts, Upstream};
use orch_thread_token::{Claims, RelayClaims, ThreadToolsKeys, mint_relay};
use reqwest::{RequestBuilder, Response};
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

pub type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    orch_ports::NoModel,
    orch_ports::FixedRegistry,
    orch_auth_header::HeaderAuth,
>;

pub const ALICE: &str = "alice@example.com";
pub const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
pub const ENDPOINT: &str = "gateway";

pub fn keys() -> ThreadToolsKeys {
    ThreadToolsKeys::new(SecretString::from(KEY.to_owned()), None).unwrap()
}

pub fn model(id: &str) -> ModelId {
    ModelId::parse(id).unwrap()
}

/// What a test changes of the deployment.
pub struct Setup {
    pub thread_tokens: Option<u64>,
    pub limits: Option<orch_ports::LimitTable>,
    pub timeouts: Timeouts,
    pub max_request_bytes: usize,
    pub max_concurrent: usize,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            thread_tokens: None,
            limits: None,
            timeouts: Timeouts::default(),
            max_request_bytes: orch_surface_model_relay::DEFAULT_MAX_REQUEST_BYTES,
            max_concurrent: orch_surface_model_relay::DEFAULT_MAX_CONCURRENT_PER_THREAD,
        }
    }
}

pub struct Harness {
    pub base: String,
    pub http: reqwest::Client,
    pub app: Arc<App<Ports>>,
    pub forwarder: ScriptedForwarder,
    ids: SeqIds,
    server: JoinHandle<()>,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.server.abort();
    }
}

impl Harness {
    pub async fn start() -> Self {
        Self::with(Setup::default()).await
    }

    pub async fn with(setup: Setup) -> Self {
        let upstream = |name: &str| Upstream {
            endpoint: ENDPOINT.to_owned(),
            model: name.to_owned(),
        };
        let relayed = |id: &str, window| RelayModel {
            id: model(id),
            label: id.to_owned(),
            context_window: window,
        };
        let config = ModelRelayConfig::new(
            keys(),
            vec![
                (relayed("fast", Some(1000)), upstream("vendor/fast-1")),
                (relayed("deep", None), upstream("vendor/deep-9")),
            ],
            Some(model("fast")),
            ["127.0.0.1", "localhost"],
        )
        .unwrap()
        .with_timeouts(setup.timeouts)
        .with_limits(setup.max_request_bytes, setup.max_concurrent);
        let entry = |id: &str| AgentEntry {
            endpoint: AgentEndpoint::a2a(
                AgentId::new(id),
                format!("https://{id}.example.com/.well-known/agent-card.json"),
                None,
            ),
            name: id.to_owned(),
        };
        let directory = AgentDirectory::new(vec![entry("plain"), entry("coder")]);
        let (ids, store) = (SeqIds::default(), MemoryStore::new());
        let app_config = AppConfig {
            model_relay: Some(ModelRelaySettings {
                offer: config.offer().clone(),
                agents: AgentScope::All,
                thread_tokens: setup.thread_tokens,
            }),
            limits: setup
                .limits
                .map(|t| LimitsSettings::new(t, MemoryProfileAssignments::default())),
            ..AppConfig::default()
        };
        let app = Arc::new(
            App::new(
                PortSet {
                    artifacts: orch_ports::NoArtifacts,
                    store,
                    wakeup: MemoryWakeup::new(),
                    agents: ScriptedAgent::new(),
                    clock: SystemClock,
                    ids: ids.clone(),
                    model: orch_ports::NoModel,
                    auth: orch_auth_header::HeaderAuth::new(),
                    registry: directory.fixed_registry(),
                    user_tools: orch_ports::NoUserTools::off(),
                    files: orch_ports::NoPersonFiles,
                },
                directory,
                app_config,
            )
            .unwrap(),
        );
        let forwarder = ScriptedForwarder::new(ENDPOINT);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let router = orch_api::router_with_surfaces(
            Arc::clone(&app),
            ApiConfig::default(),
            vec![orch_surface_model_relay::routes(
                Arc::clone(&app),
                config,
                forwarder.clone(),
            )],
        );
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        Harness {
            base: format!("http://{addr}"),
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            app,
            forwarder,
            ids,
            server,
        }
    }

    /// A thread of Alice's with the agent `plain`, whose job has not ended. No dispatcher runs: the
    /// thread stays as it is until a test moves it.
    pub async fn thread(&self) -> ThreadId {
        self.thread_signed(Some(SignedPrompt::new(
            "oEBAWEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA_-Zz09".to_owned(),
            "hmFhomFiYWNk_-Zz09".to_owned(),
        )))
        .await
    }

    pub async fn thread_signed(&self, signed_prompt: Option<SignedPrompt>) -> ThreadId {
        let id = ThreadId(self.ids.new_id());
        self.app
            .create_thread_as(
                &UserId::new(ALICE),
                id,
                NewThread {
                    title: None,
                    target: AgentTarget {
                        agent_id: AgentId::new("plain"),
                        release: None,
                    },
                    text: "echo hi".to_owned(),
                },
                Inbound {
                    signed_prompt,
                    ..Inbound::default()
                },
            )
            .await
            .unwrap();
        id
    }

    pub async fn cancel(&self, thread: ThreadId) {
        self.app.cancel(&UserId::new(ALICE), thread).await.unwrap();
        // what the dispatcher says of a job no agent has begun
        self.app
            .apply(
                thread,
                orch_core::Input::CancelledBeforeStart,
                None,
                None,
                None,
            )
            .await
            .unwrap();
    }

    pub async fn agent_says(&self, thread: ThreadId, state: orch_core::AgentTaskState) {
        let input = orch_core::Input::Agent {
            agent: AgentId::new("plain"),
            revision: None,
            update: orch_core::AgentUpdate::Status {
                network_tier: None,
                state,
                detail: None,
                tier: None,
            },
        };
        self.app
            .apply(thread, input, None, None, None)
            .await
            .unwrap();
    }

    pub fn url(&self, thread: ThreadId, path: &str) -> String {
        format!("{}/model-relay/{thread}/v1/{path}", self.base)
    }

    /// A call under `token`, not yet sent.
    pub fn post(&self, thread: ThreadId, token: &str, body: &Value) -> RequestBuilder {
        self.http
            .post(self.url(thread, "chat/completions"))
            .bearer_auth(token)
            .json(body)
    }

    /// Sends `body` under a token for both models and no pick.
    pub async fn call(&self, thread: ThreadId, body: &Value) -> Response {
        self.post(thread, &token(&claims(thread)), body)
            .send()
            .await
            .unwrap()
    }

    pub async fn events(&self, thread: ThreadId, kind: EventKind) -> Vec<Event> {
        self.app
            .list_events(&UserId::new(ALICE), thread, 0, 500)
            .await
            .unwrap()
            .into_iter()
            .filter(|e| e.kind() == kind)
            .collect()
    }

    /// The data of the only `model_usage` event, once it is there.
    pub async fn usage(&self, thread: ThreadId) -> Value {
        orch_testsupport::eventually("the call is on record", || async {
            let events = self.events(thread, EventKind::ModelUsage).await;
            (!events.is_empty()).then_some(events)
        })
        .await
        .iter()
        .map(|e| serde_json::to_value(e).unwrap()["data"].clone())
        .next()
        .unwrap()
    }
}

/// The claims of a token of the first message of `thread`: both models and no pick.
pub fn claims(thread: ThreadId) -> RelayClaims {
    let now = Timestamp::from_second(Timestamp::now().as_second()).unwrap();
    RelayClaims {
        base: Claims {
            thread,
            job: 1,
            agent: AgentId::new("plain"),
            caller: Caller::Main,
            depth: 0,
            message_id: "m-1".to_owned(),
            issued_at: now,
            expires_at: now + jiff::SignedDuration::from_hours(1),
        },
        models: vec![model("fast"), model("deep")],
        pick: None,
    }
}

pub fn token(claims: &RelayClaims) -> String {
    mint_relay(&keys(), claims)
        .unwrap()
        .expose_secret()
        .to_owned()
}

pub fn hello() -> Value {
    json!({"messages": [{"role": "user", "content": "hello"}]})
}

pub fn streamed() -> Value {
    json!({"stream": true, "messages": [{"role": "user", "content": "hello"}]})
}

/// An answer that says it cost 14 tokens.
pub const ANSWER: &str = r#"{"id":"c1","model":"vendor/fast-1","choices":[{"message":{"role":"assistant","content":"hi","reasoning_content":"hm","tool_calls":[]}}],"usage":{"prompt_tokens":10,"completion_tokens":4,"total_tokens":14}}"#;

/// The `error.code` of a refusal and its status.
pub async fn refusal(response: Response) -> (u16, String) {
    let status = response.status().as_u16();
    let body: Value = response.json().await.unwrap();
    (status, body["error"]["code"].as_str().unwrap().to_owned())
}

pub fn millis(ms: u64) -> Duration {
    Duration::from_millis(ms)
}
