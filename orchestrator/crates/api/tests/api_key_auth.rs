//! An API key as a credential (ADR 0083, issue #430), over real HTTP through the real router: `Authorization:
//! Bearer ak_…` beside the OAuth token, no DPoP, the maker's roles cut to the key's scopes, the three permissions
//! no key holds, one refusal for a key that is revoked, never made or malformed, and 503 for a store that is down.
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
                        Permission::ThreadWrite,
                        Permission::AgentRead,
                        Permission::AccountDelete,
                        Permission::ToolsUserAdd,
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

struct Raw {
    status: u16,
    www_authenticate: Vec<String>,
    retry_after: Option<String>,
    body: Value,
    text: String,
}

impl Api {
    async fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        json: Option<&Value>,
    ) -> Raw {
        let mut req = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base));
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        if let Some(json) = json {
            req = req.json(json);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        let www_authenticate = resp
            .headers()
            .get_all("www-authenticate")
            .iter()
            .map(|v| v.to_str().unwrap().to_owned())
            .collect();
        let retry_after = resp
            .headers()
            .get("retry-after")
            .map(|v| v.to_str().unwrap().to_owned());
        let bytes = resp.bytes().await.unwrap();
        Raw {
            status,
            www_authenticate,
            retry_after,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    async fn with_key(&self, key: &str, method: &str, path: &str) -> Raw {
        self.send(
            method,
            path,
            &[("authorization", &format!("Bearer {key}"))],
            None,
        )
        .await
    }

    /// Makes a key as `ana`, with an OAuth token, holding `scopes`.
    async fn make_key(&self, scopes: &[&str]) -> (String, String) {
        let made = self
            .send(
                "POST",
                "/api/me/api-keys",
                &[("authorization", "Bearer ana")],
                Some(&json!({"name": "CI", "scopes": scopes, "expiresInDays": 7})),
            )
            .await;
        assert!(matches!(made.status, 200 | 201), "{}", made.text);
        (
            made.body["key"].as_str().unwrap().to_owned(),
            made.body["id"].as_str().unwrap().to_owned(),
        )
    }
}

fn permissions(me: &Value) -> Vec<String> {
    me["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["permission"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn a_key_is_a_bearer_beside_the_oauth_token_and_acts_as_its_maker_cut_to_its_scopes() {
    let api = start(true).await;
    let (key, _) = api.make_key(&["agent.read", "thread.read"]).await;

    // the OAuth token still serves, with everything the maker's roles grant
    let me = api
        .send("GET", "/api/me", &[("authorization", "Bearer ana")], None)
        .await;
    assert_eq!(me.status, 200);
    assert!(permissions(&me.body).contains(&"thread.write".to_owned()));

    // the key is the same person, with the same roles, and only what its scopes name
    let me = api.with_key(&key, "GET", "/api/me").await;
    assert_eq!(me.status, 200, "{}", me.text);
    assert_eq!(me.body["user"], "ana@example.com");
    assert_eq!(me.body["roles"], json!(["maker"]));
    assert_eq!(permissions(&me.body), ["agent.read", "thread.read"]);
    assert!(!me.text.contains(&key), "the answer repeats the key");

    // what the scopes name works; what they do not is a 403 from the permission check
    assert_eq!(api.with_key(&key, "GET", "/api/threads").await.status, 200);
    assert_eq!(api.with_key(&key, "GET", "/api/agents").await.status, 200);
    // cancelling is thread.write: the maker's token passes the permission and finds no such thread, the key is
    // refused at the permission
    let path = "/api/threads/0198c2d4-0000-7000-8000-000000000001/cancel";
    let token = api
        .send("POST", path, &[("authorization", "Bearer ana")], None)
        .await;
    assert_eq!(token.status, 404, "{}", token.text);
    let write = api
        .send(
            "POST",
            path,
            &[("authorization", &format!("Bearer {key}"))],
            None,
        )
        .await;
    assert_eq!(write.status, 403, "{}", write.text);
}

#[tokio::test]
async fn a_key_needs_no_dpop_and_a_proof_beside_it_counts_for_nothing() {
    let api = start(true).await;
    let (key, _) = api.make_key(&["agent.read"]).await;
    let plain = api.with_key(&key, "GET", "/api/me").await;
    assert_eq!(plain.status, 200);
    let proofed = api
        .send(
            "GET",
            "/api/me",
            &[
                ("authorization", &format!("Bearer {key}")),
                ("dpop", "not.a.proof"),
            ],
            None,
        )
        .await;
    assert_eq!(proofed.status, 200, "{}", proofed.text);
    // a key is a bearer: under the DPoP scheme it is not a key
    let dpop = api
        .send(
            "GET",
            "/api/me",
            &[("authorization", &format!("DPoP {key}"))],
            None,
        )
        .await;
    assert_eq!(dpop.status, 401);
}

#[tokio::test]
async fn a_key_never_holds_what_no_key_may_hold_and_never_works_the_keys() {
    let api = start(true).await;
    // the maker holds all three, and a key may not be made with any of them
    for scope in ["apikey.create", "account.delete", "tools.user.add"] {
        let made = api
            .send(
                "POST",
                "/api/me/api-keys",
                &[("authorization", "Bearer ana")],
                Some(&json!({"name": "x", "scopes": ["agent.read", scope], "expiresInDays": 7})),
            )
            .await;
        assert_eq!(made.status, 422, "{scope}: {}", made.text);
        assert_eq!(made.body["code"], "scope_not_grantable");
    }
    // a key with every scope the maker may give it
    let (key, id) = api
        .make_key(&["agent.read", "thread.read", "thread.write"])
        .await;
    let me = api.with_key(&key, "GET", "/api/me").await;
    let held = permissions(&me.body);
    for never in ["apikey.create", "account.delete", "tools.user.add"] {
        assert!(!held.contains(&never.to_owned()), "{never} in {held:?}");
    }
    // it makes no key, lists none and revokes none, though it holds thread.read
    let auth = format!("Bearer {key}");
    let made = api
        .send(
            "POST",
            "/api/me/api-keys",
            &[("authorization", &auth)],
            Some(&json!({"name": "child", "scopes": ["agent.read"], "expiresInDays": 7})),
        )
        .await;
    assert_eq!(made.status, 403, "{}", made.text);
    assert_eq!(
        api.with_key(&key, "GET", "/api/me/api-keys").await.status,
        403
    );
    assert_eq!(
        api.with_key(&key, "DELETE", &format!("/api/me/api-keys/{id}"))
            .await
            .status,
        403
    );
    // the maker's keys are all still there
    let listed = api
        .send(
            "GET",
            "/api/me/api-keys",
            &[("authorization", "Bearer ana")],
            None,
        )
        .await;
    assert_eq!(listed.body["keys"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_revoked_a_made_up_and_a_malformed_key_get_the_same_401() {
    let api = start(true).await;
    let (key, id) = api.make_key(&["agent.read"]).await;
    assert_eq!(api.with_key(&key, "GET", "/api/me").await.status, 200);
    let revoked = api
        .send(
            "DELETE",
            &format!("/api/me/api-keys/{id}"),
            &[("authorization", "Bearer ana")],
            None,
        )
        .await;
    assert!(matches!(revoked.status, 200 | 204));

    let after_revoke = api.with_key(&key, "GET", "/api/me").await;
    let made_up = api
        .with_key(&format!("ak_{}", "Z".repeat(43)), "GET", "/api/me")
        .await;
    let too_short = api.with_key("ak_short", "GET", "/api/me").await;
    let bare_prefix = api.with_key("ak_", "GET", "/api/me").await;
    for refused in [&after_revoke, &made_up, &too_short, &bare_prefix] {
        assert_eq!(refused.status, 401, "{}", refused.text);
        assert_eq!(
            refused.www_authenticate,
            ["Bearer realm=\"orchestrator\", error=\"invalid_token\""]
        );
        assert_eq!(
            refused.body, after_revoke.body,
            "the answer says nothing of why"
        );
        assert!(!refused.text.contains(&key));
    }
}

#[tokio::test]
async fn a_store_that_is_down_is_a_503_and_never_a_pass() {
    let api = start(true).await;
    let (key, _) = api.make_key(&["agent.read"]).await;
    api.keys.set_down(true);
    let down = api.with_key(&key, "GET", "/api/me").await;
    assert_eq!(down.status, 503);
    assert_eq!(down.retry_after.as_deref(), Some("5"));
    // the OAuth token does not depend on the store of keys
    assert_eq!(
        api.send("GET", "/api/me", &[("authorization", "Bearer ana")], None)
            .await
            .status,
        200
    );
    api.keys.set_down(false);
    assert_eq!(api.with_key(&key, "GET", "/api/me").await.status, 200);
}

#[tokio::test]
async fn a_deployment_that_keeps_no_keys_refuses_an_ak_bearer_as_any_bad_token() {
    let api = start(false).await;
    let refused = api
        .with_key(&format!("ak_{}", "Y".repeat(43)), "GET", "/api/me")
        .await;
    assert_eq!(refused.status, 401);
    // and a request with no credential at all is the same 401 it always was
    assert_eq!(api.send("GET", "/api/me", &[], None).await.status, 401);
}
