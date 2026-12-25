//! A stopped schedule over real HTTP (draft ADR amendment to the schedules ADR, S4 of the design "API key roles and
//! schedule binding"): revoking the key that made a schedule stops it, and the record says `state`, `stoppedReason`
//! and `stoppedAt`, keeps its credential, has no `nextDue`, and stays listed until the person deletes it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, AgentEntry, AgentScope, ApiKeySettings, App, AppConfig, Permission, Policy,
    RoleGrant,
};
use orch_core::{AgentId, UserId};
use orch_ports::memory::{
    MemoryApiKeys, MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{AgentEndpoint, FixedRegistry, NoModel, PortSet, Principal, Role, SystemClock};
use serde_json::{Value, json};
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

struct Resp {
    status: u16,
    body: Value,
}

async fn start() -> Api {
    let auth = MemoryAuth::new();
    auth.allow(
        "ana",
        Principal {
            roles: [Role::new("maker")].into(),
            ..Principal::of(UserId::new("ana@example.com"))
        },
    );
    let policy = Policy::new(
        BTreeMap::from([(
            Role::new("maker"),
            RoleGrant {
                max_network_tier: None,
                permissions: [
                    Permission::ApiKeyCreate,
                    Permission::ThreadRead,
                    Permission::ThreadWrite,
                    Permission::AgentRead,
                    Permission::AgentInvoke,
                ]
                .into(),
                agents: AgentScope::All,
                max_tier: None,
                models: None,
            },
        )]),
        None,
    )
    .unwrap();
    let directory = AgentDirectory::new(vec![AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new("coder"),
            "https://coder.example.com/.well-known/agent-card.json",
            None,
        ),
        name: "Coder".to_owned(),
    }]);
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
                api_keys: Some(ApiKeySettings::new(MemoryApiKeys::new())),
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

impl Api {
    async fn call(&self, bearer: &str, method: &str, path: &str, body: Option<&Value>) -> Resp {
        let mut req = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(bearer);
        if let Some(body) = body {
            req = req.json(body);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        let bytes = resp.bytes().await.unwrap();
        Resp {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }
}

#[tokio::test]
async fn revoking_the_key_stops_its_schedule_and_the_record_says_why() {
    let api = start().await;
    let made = api
        .call(
            "ana",
            "POST",
            "/api/me/api-keys",
            Some(&json!({"name": "CI", "scopes": ["thread.write", "agent.invoke"], "expiresInDays": 7})),
        )
        .await;
    assert!(matches!(made.status, 200 | 201), "{}", made.body);
    let secret = made.body["key"].as_str().unwrap().to_owned();
    let key_id = made.body["id"].as_str().unwrap().to_owned();

    let schedule = api
        .call(
            &secret,
            "POST",
            "/api/schedules",
            Some(&json!({
                "agent": "coder",
                "prompt": "news",
                "timetable": {"kind": "cron", "cron": "0 9 * * *", "zone": "UTC"}
            })),
        )
        .await;
    assert!(matches!(schedule.status, 200 | 201), "{}", schedule.body);
    assert_eq!(schedule.body["state"], "active");
    assert_eq!(schedule.body["credential"]["kind"], "api_key");
    assert_eq!(schedule.body["credential"]["id"], key_id);
    let id = schedule.body["id"].as_str().unwrap().to_owned();

    let revoked = api
        .call("ana", "DELETE", &format!("/api/me/api-keys/{key_id}"), None)
        .await;
    assert!(matches!(revoked.status, 200 | 204));

    let got = api
        .call("ana", "GET", &format!("/api/schedules/{id}"), None)
        .await;
    assert_eq!(got.status, 200, "{}", got.body);
    assert_eq!(got.body["state"], "stopped");
    assert_eq!(got.body["stoppedReason"], "key_gone");
    assert!(got.body["stoppedAt"].is_string());
    assert!(
        got.body.get("nextDue").is_none(),
        "a stopped schedule has no next time"
    );
    assert_eq!(got.body["credential"]["id"], key_id);

    // still listed, until the person deletes it
    let list = api.call("ana", "GET", "/api/schedules", None).await;
    assert_eq!(list.body["held"], 1);
    assert_eq!(list.body["items"][0]["state"], "stopped");
    let gone = api
        .call("ana", "DELETE", &format!("/api/schedules/{id}"), None)
        .await;
    assert!(matches!(gone.status, 200 | 204));
    assert_eq!(
        api.call("ana", "GET", "/api/schedules", None).await.body["held"],
        0
    );
}
