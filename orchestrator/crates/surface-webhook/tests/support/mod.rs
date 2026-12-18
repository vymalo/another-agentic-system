//! A running router with one webhook surface, on the in-memory store and a clock the test holds.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use orch_api::{ApiConfig, SurfaceRoutes, router_with_surfaces};
use orch_app::{AgentDirectory, App, AppConfig};
use orch_ports::memory::{FixedClock, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{InboxItem, PortSet, ThreadStore};

/// 2026-09-30T12:00:00Z, the time the clock starts at.
pub const NOW: i64 = 1_790_769_600;

pub type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    FixedClock,
    SeqIds,
    orch_ports::NoModel,
    orch_ports::FixedRegistry,
    orch_auth_header::HeaderAuth,
>;

pub struct Rig {
    pub app: Arc<App<Ports>>,
    pub base: String,
    pub store: MemoryStore,
    pub clock: FixedClock,
    pub client: reqwest::Client,
}

impl Rig {
    /// Serves the router of `routes(app)` (plus the resource API) on a free port.
    pub async fn start(routes: impl FnOnce(Arc<App<Ports>>) -> SurfaceRoutes) -> Rig {
        Self::start_with(
            AgentDirectory::new(Vec::new()),
            AppConfig::default(),
            routes,
        )
        .await
    }

    /// [`start`](Self::start) over `directory` and `cfg`: for a test that follows a delivery into a thread.
    pub async fn start_with(
        directory: AgentDirectory,
        cfg: AppConfig,
        routes: impl FnOnce(Arc<App<Ports>>) -> SurfaceRoutes,
    ) -> Rig {
        let store = MemoryStore::new();
        let clock = FixedClock::new(Timestamp::from_second(NOW).unwrap());
        let app: Arc<App<Ports>> = Arc::new(
            App::new(
                PortSet {
                    artifacts: orch_ports::NoArtifacts,
                    store: store.clone(),
                    wakeup: MemoryWakeup::new(),
                    agents: ScriptedAgent::new(),
                    clock: clock.clone(),
                    ids: SeqIds::default(),
                    model: orch_ports::NoModel,
                    auth: orch_auth_header::HeaderAuth::new(),
                    registry: directory.fixed_registry(),
                    user_tools: orch_ports::NoUserTools::off(),
                    files: orch_ports::NoPersonFiles,
                },
                directory,
                cfg,
            )
            .unwrap(),
        );
        let router = router_with_surfaces(
            Arc::clone(&app),
            ApiConfig::default(),
            vec![routes(Arc::clone(&app))],
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await });
        Rig {
            app,
            base,
            store,
            clock,
            client: reqwest::Client::builder().no_proxy().build().unwrap(),
        }
    }

    pub fn now(&self) -> Timestamp {
        orch_ports::Clock::now(&self.clock)
    }

    /// Whether the store holds any inbox row at all (a probe claim finds every due row).
    pub async fn holds_a_row(&self) -> bool {
        !self
            .store
            .claim_inbox("probe", self.now(), Duration::from_secs(1), 10)
            .await
            .unwrap()
            .is_empty()
    }

    /// How many rows the store holds (claims them all).
    pub async fn rows(&self) -> usize {
        self.store
            .claim_inbox("probe", self.now(), Duration::from_secs(1), 100)
            .await
            .unwrap()
            .len()
    }

    /// Every inbox row, claimed (the clock a test holds is far ahead of any lease).
    pub async fn store_rows(&self) -> Vec<InboxItem> {
        self.store
            .claim_inbox("probe", self.now(), Duration::from_secs(1), 100)
            .await
            .unwrap()
    }

    /// Moves the clock the route reads forward.
    pub fn advance(&self, by: Duration) {
        self.clock.advance(by);
    }

    pub async fn find(&self, source: &str, key: &str) -> Option<InboxItem> {
        self.store.find_inbox(source, key).await.unwrap()
    }
}
