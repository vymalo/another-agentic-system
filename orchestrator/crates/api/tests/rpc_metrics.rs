//! ADR 0127: `/metrics` shows how long each procedure took, under its own name.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, AgentEntry, App, AppConfig};
use orch_core::{AgentId, UserId};
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{AgentEndpoint, NoModel, PortSet, Principal, Role, SystemClock};

#[tokio::test]
async fn a_procedure_call_is_counted_under_its_name_on_the_metrics_page() {
    let directory = AgentDirectory::new(vec![AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new("plain"),
            "https://plain.example.com/.well-known/agent-card.json".to_owned(),
            None,
        ),
        name: "plain".to_owned(),
    }]);
    let auth = MemoryAuth::new();
    let alice = Principal {
        subject: None,
        roles: [Role::new("user")].into_iter().collect(),
        ..Principal::of(UserId::new("alice@example.com"))
    };
    auth.allow("alice", alice);
    let app = Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: MemoryStore::new(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: NoModel,
                auth,
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig {
                stream_poll: Duration::from_millis(100),
                ..AppConfig::default()
            },
        )
        .unwrap(),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = orch_api::router_with_surfaces(app, ApiConfig::default(), Vec::new());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = orch_rpc::testing::Client::new();

    for _ in 0..2 {
        let answer = client
            .post(format!("{base}/rpc/procedure.listAgents"))
            .bearer_auth("alice")
            .header("Accept", "application/json")
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap();
        assert!(answer.status().is_success(), "{}", answer.status());
    }
    let page = client
        .get(format!("{base}/metrics"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    server.abort();
    assert!(
        page.contains("orch_rpc_duration_seconds_count{procedure=\"listAgents\"} 2\n"),
        "{page}"
    );
    assert!(
        page.contains("orch_rpc_duration_seconds_bucket{procedure=\"listAgents\",le=\"+Inf\"} 2\n"),
        "{page}"
    );
    // the metrics page itself is no procedure
    assert!(!page.contains("procedure=\"metrics\""), "{page}");
}
