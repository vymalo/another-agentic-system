//! Shared projects (ADR 0139) are not built: every procedure of the contract answers 404 `projects_off` to a signed-in
//! person, no cache keeps it, and nobody else learns even that.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig, Policy, RoleGrant};
use orch_core::UserId;
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{FixedRegistry, NoModel, PortSet, Principal, Role, SystemClock};
use serde_json::Value;
use tokio::task::JoinHandle;

type Stack = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    NoModel,
    FixedRegistry,
    MemoryAuth,
>;

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn start() -> Api {
    let auth = MemoryAuth::new();
    auth.allow(
        "ana",
        Principal {
            roles: [Role::new("user")].into_iter().collect(),
            ..Principal::of(UserId::new("ana-sub"))
        },
    );
    let policy = Policy::new(
        BTreeMap::from([(Role::new("user"), RoleGrant::user())]),
        Some(Role::new("user")),
    )
    .unwrap();
    let directory = AgentDirectory::new(vec![]);
    let app: Arc<App<Stack>> = Arc::new(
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
                policy,
                ..AppConfig::default()
            },
        )
        .expect("a valid gate"),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = orch_api::router_with_surfaces(app, ApiConfig::default(), Vec::new());
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Api {
        base,
        client: orch_rpc::testing::Client::new(),
        server,
    }
}

/// The example calls of the contract, one for each procedure (`orch-rpc`'s `tests/project_examples.rs` checks that).
fn examples() -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/api/examples/shared-projects/calls.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

async fn call(api: &Api, example: &Value, token: Option<&str>) -> reqwest::Response {
    let method = example["method"].as_str().unwrap().parse().unwrap();
    let url = format!("{}{}", api.base, example["path"].as_str().unwrap());
    let mut request = api.client.request(method, url);
    if let Some(body) = example.get("body") {
        request = request.json(body);
    }
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    request.send().await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_procedure_is_projects_off() {
    let api = start().await;
    for example in examples() {
        let name = &example["procedure"];
        let response = call(&api, &example, Some("ana")).await;
        assert_eq!(response.status().as_u16(), 404, "{name}");
        let cache = response.headers()["cache-control"].to_str().unwrap();
        assert!(cache.contains("no-store"), "{name}: {cache}");
        let body: Value = serde_json::from_slice(&response.bytes().await.unwrap()).unwrap();
        assert_eq!(body["code"], "projects_off", "{name}: {body}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nobody_else_is_told_that_projects_are_off() {
    let api = start().await;
    for example in examples() {
        let response = call(&api, &example, None).await;
        assert_eq!(response.status().as_u16(), 401, "{}", example["procedure"]);
    }
}
