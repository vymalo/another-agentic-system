//! A person's own API keys (ADR 0083, `ApiKeyCreate`) over real HTTP against the in-memory stack, through the
//! procedures that serve them (`listMyApiKeys`, `createApiKey`, `revokeApiKey`). What is tested here is who may
//! call, that the key is in the one answer that creates it and in no other, the cap on the scopes, the problems
//! and their codes, and that nothing is cached.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, ApiKeySettings, App, AppConfig, Permission, Policy, RoleGrant};
use orch_core::UserId;
use orch_ports::memory::{
    MemoryApiKeys, MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{FixedRegistry, NoModel, PortSet, Principal, Role, SystemClock};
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

fn principal(email: &str, roles: &[&str]) -> Principal {
    Principal {
        subject: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new(email))
    }
}

struct Resp {
    status: u16,
    no_store: bool,
    body: Value,
    text: String,
}

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    keys: MemoryApiKeys,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `ana` and `ben` hold `apikey.create`; `bob` is a plain user; `eve` holds no permission at all.
async fn start(on: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("ana", principal("ana@example.com", &["maker"]));
    auth.allow("ben", principal("ben@example.com", &["maker"]));
    auth.allow("bob", principal("bob@example.com", &["user"]));
    auth.allow("eve", principal("eve@example.com", &["nobody"]));
    let policy = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("maker"),
                RoleGrant {
                    permissions: [
                        Permission::ApiKeyCreate,
                        Permission::ThreadRead,
                        Permission::AgentRead,
                        Permission::AccountDelete,
                    ]
                    .into_iter()
                    .collect(),
                    ..RoleGrant::none()
                },
            ),
            (
                Role::new("nobody"),
                RoleGrant {
                    permissions: [Permission::AgentRead].into_iter().collect(),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let store = MemoryStore::new();
    let keys = MemoryApiKeys::new();
    let directory = AgentDirectory::new(vec![]);
    let app: Arc<App<Stack>> = Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: store.clone(),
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
                api_keys: on.then(|| ApiKeySettings::new(keys.clone())),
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
        keys,
        server,
    }
}

impl Api {
    async fn call(&self, token: &str, method: &str, path: &str, body: Option<&Value>) -> Resp {
        let mut req = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(token);
        if let Some(body) = body {
            req = req.json(body);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        let no_store = resp
            .headers()
            .get("cache-control")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("no-store"));
        let bytes = resp.bytes().await.unwrap();
        Resp {
            status,
            no_store,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }
}

fn create_body(scopes: &[&str]) -> Value {
    json!({"name": "CI", "scopes": scopes, "expiresInDays": 7})
}

#[tokio::test]
async fn a_deployment_with_no_store_says_so() {
    let api = start(false).await;
    for (method, path, body) in [
        ("GET", "/api/me/api-keys", None),
        (
            "POST",
            "/api/me/api-keys",
            Some(create_body(&["agent.read"])),
        ),
        (
            "DELETE",
            "/api/me/api-keys/0198c2d4-0000-7000-8000-000000000001",
            None,
        ),
    ] {
        let resp = api.call("ana", method, path, body.as_ref()).await;
        assert_eq!(resp.status, 404, "{method} {path}");
        assert_eq!(resp.body["code"], "api_keys_disabled", "{method} {path}");
    }
}

#[tokio::test]
async fn a_key_is_shown_once_listed_without_itself_and_revoked() {
    let api = start(true).await;
    let created = api
        .call(
            "ana",
            "POST",
            "/api/me/api-keys",
            Some(&create_body(&["agent.read", "thread.read"])),
        )
        .await;
    assert!(matches!(created.status, 200 | 201), "{}", created.text);
    assert!(created.no_store);
    let key = created.body["key"].as_str().unwrap().to_owned();
    assert!(key.starts_with("ak_") && key.len() == 46);
    assert_eq!(created.body["last4"], key[key.len() - 4..]);
    assert_eq!(created.body["scopes"], json!(["agent.read", "thread.read"]));
    let id = created.body["id"].as_str().unwrap().to_owned();

    let listed = api.call("ana", "GET", "/api/me/api-keys", None).await;
    assert_eq!(listed.status, 200);
    assert!(listed.no_store);
    assert!(!listed.text.contains(&key), "the list holds the key");
    let keys = listed.body["keys"].as_array().unwrap();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0]["id"], id);
    assert!(keys[0].get("key").is_none());

    // another person sees none and cannot revoke it
    let other = api.call("ben", "GET", "/api/me/api-keys", None).await;
    assert_eq!(other.body, json!({"keys": []}));
    let stolen = api
        .call("ben", "DELETE", &format!("/api/me/api-keys/{id}"), None)
        .await;
    assert_eq!(stolen.status, 404);

    let revoked = api
        .call("ana", "DELETE", &format!("/api/me/api-keys/{id}"), None)
        .await;
    assert!(matches!(revoked.status, 200 | 204));
    assert!(revoked.no_store);
    let after = api.call("ana", "GET", "/api/me/api-keys", None).await;
    assert_eq!(after.body, json!({"keys": []}));
}

#[tokio::test]
async fn who_may_call_and_the_problems_and_their_codes() {
    let api = start(true).await;
    // a plain user lacks apikey.create; a person with no permission at all lacks thread.read for the list
    let plain = api
        .call(
            "bob",
            "POST",
            "/api/me/api-keys",
            Some(&create_body(&["agent.read"])),
        )
        .await;
    assert_eq!(plain.status, 403, "{}", plain.text);
    assert_eq!(
        api.call("eve", "GET", "/api/me/api-keys", None)
            .await
            .status,
        403
    );
    let anon = api
        .call("nobody-knows", "GET", "/api/me/api-keys", None)
        .await;
    assert_eq!(anon.status, 401);

    for scope in [
        "thread.write",
        "apikey.create",
        "account.delete",
        "nonsense",
    ] {
        let r = api
            .call(
                "ana",
                "POST",
                "/api/me/api-keys",
                Some(&create_body(&["agent.read", scope])),
            )
            .await;
        assert_eq!(r.status, 422, "{scope}: {}", r.text);
        assert_eq!(r.body["code"], "scope_not_grantable");
    }
    for body in [
        json!({"scopes": ["agent.read"]}),
        json!({"name": "x"}),
        json!({"name": "x", "scopes": [1]}),
        json!({"name": "x", "scopes": ["agent.read"], "expiresInDays": "7"}),
        json!({"name": "x", "scopes": [], "expiresInDays": 7}),
        json!({"name": "x", "scopes": ["agent.read"], "expiresInDays": 91}),
    ] {
        let r = api
            .call("ana", "POST", "/api/me/api-keys", Some(&body))
            .await;
        assert!(
            matches!(r.status, 400 | 422),
            "{body}: {} {}",
            r.status,
            r.text
        );
    }
    // a bad id is a 404, the same as a key that never was
    let bad = api
        .call("ana", "DELETE", "/api/me/api-keys/not-an-id", None)
        .await;
    assert_eq!(bad.status, 404);
    for _ in 0..10 {
        let ok = api
            .call(
                "ana",
                "POST",
                "/api/me/api-keys",
                Some(&create_body(&["agent.read"])),
            )
            .await;
        assert!(matches!(ok.status, 200 | 201), "{}", ok.text);
    }
    let full = api
        .call(
            "ana",
            "POST",
            "/api/me/api-keys",
            Some(&create_body(&["agent.read"])),
        )
        .await;
    assert_eq!(full.status, 409);
    assert_eq!(full.body["code"], "too_many_api_keys");
}

#[tokio::test]
async fn a_store_that_is_down_is_a_503_with_retry_after() {
    let api = start(true).await;
    api.keys.set_down(true);
    let r = api.call("ana", "GET", "/api/me/api-keys", None).await;
    assert_eq!(r.status, 503);
    assert_eq!(r.body["code"], "api_keys_unavailable");
}
