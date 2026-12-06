//! `/readyz` follows the orchestrator's own leaf (ADR 0126): 503 while a configured leaf has not arrived and after the
//! last one ended, 200 with a valid one, and nothing depends on a leaf when no source is configured. `/healthz` is the
//! liveness check and does not move.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig};
use orch_auth_header::HeaderAuth;
use orch_leaf::testkit::TestLeaf;
use orch_leaf::{LeafConfig, Signing};
use orch_ports::memory::{MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{PortSet, SystemClock};
use tokio::task::JoinHandle;

struct Server {
    base: String,
    task: JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    async fn status(&self, path: &str) -> u16 {
        reqwest::get(format!("{}{path}", self.base))
            .await
            .unwrap()
            .status()
            .as_u16()
    }

    async fn until(&self, path: &str, want: u16) {
        for _ in 0..200 {
            if self.status(path).await == want {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{path} never answered {want}");
    }
}

async fn serve(signing: Option<Signing>) -> Server {
    let directory = AgentDirectory::new(Vec::new());
    let app = Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: MemoryStore::new(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: HeaderAuth::new(),
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig::default(),
        )
        .expect("a valid gate"),
    );
    // What the composition root does when a source is configured.
    if let Some(signing) = signing {
        app.set_leaf_probe(Arc::new(move || signing.ready()));
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = orch_api::router_with_surfaces(app, ApiConfig::default(), vec![]);
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Server {
        base: format!("http://{addr}"),
        task,
    }
}

/// With a configured source the process is not ready until the leaf arrives; with the leaf it is.
#[tokio::test]
async fn it_is_not_ready_without_a_leaf_and_ready_with_a_files_leaf() {
    let dir = tempfile::tempdir().unwrap();
    let (chain, key) = (dir.path().join("chain.pem"), dir.path().join("key.pem"));
    let signing = Signing::start(&LeafConfig::Files { chain, key })
        .unwrap()
        .expect("a source");
    let s = serve(Some(signing.clone())).await;

    // The files are not there: the process is alive, and not ready.
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(s.status("/healthz").await, 200);
    assert_eq!(s.status("/readyz").await, 503, "no leaf yet");

    // The leaf arrives (the holder asks again after its first backoff).
    TestLeaf::new().write(dir.path(), -60, 3600);
    s.until("/readyz", 200).await;
    assert!(signing.ready());
    assert_eq!(s.status("/healthz").await, 200);
}

/// A leaf that has ended is no leaf: the process is not ready, though it held one before.
#[tokio::test]
async fn a_leaf_that_ended_makes_the_process_not_ready() {
    let dir = tempfile::tempdir().unwrap();
    let (chain, key) = TestLeaf::new().write(dir.path(), -3600, -1);
    let signing = Signing::start(&LeafConfig::Files { chain, key })
        .unwrap()
        .unwrap();
    let s = serve(Some(signing)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(s.status("/readyz").await, 503);
    assert_eq!(s.status("/healthz").await, 200);
}

/// No source, no probe: readiness depends on no leaf.
#[tokio::test]
async fn with_no_leaf_source_readiness_depends_on_no_leaf() {
    assert!(Signing::start(&LeafConfig::None).unwrap().is_none());
    let s = serve(None).await;
    assert_eq!(s.status("/readyz").await, 200);
}
