//! The model key procedures over real HTTP against the in-memory stack (a person's own model key), through
//! the routes the procedures forward to: off by default, what each answer says and its code, that a person
//! reaches their own keys alone, that no answer is cached, and that no answer ever holds the key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, App, AppConfig, ModelKeyService, ModelKeySettings, Policy, RoleGrant,
};
use orch_core::{ProviderId, UserId};
use orch_ports::KeyCheckFailure;
use orch_ports::memory::{
    MemoryAuth, MemoryModelKeyStore, MemoryModelKeys, MemoryStore, MemoryWakeup, ScriptedAgent,
    SeqIds,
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

fn principal(user: &str) -> Principal {
    Principal {
        roles: [Role::new("user")].into_iter().collect(),
        ..Principal::of(UserId::new(user))
    }
}

struct Resp {
    status: u16,
    headers: reqwest::header::HeaderMap,
    body: Value,
}

impl Resp {
    fn no_store(&self) -> bool {
        self.headers
            .get("cache-control")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("no-store"))
    }

    fn message(&self) -> String {
        self.body["detail"].as_str().unwrap_or_default().to_owned()
    }
}

const KEY: &str = "sk-SENTINEL-KEY-0123456789";

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    server: JoinHandle<()>,
    keys: MemoryModelKeys,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn start(on: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("ana", principal("ana-sub"));
    auth.allow("ben", principal("ben-sub"));
    let policy = Policy::new(
        BTreeMap::from([(Role::new("user"), RoleGrant::user())]),
        Some(Role::new("user")),
    )
    .unwrap();
    let keys = MemoryModelKeys::new();
    keys.accept(KEY);
    keys.list_models("openai", &["gpt-5"]);
    let model_keys = on.then(|| {
        let providers = ["openai", "anthropic"]
            .iter()
            .map(|p| ProviderId::parse(p).unwrap())
            .collect();
        ModelKeyService::new(
            MemoryModelKeyStore::new(),
            keys.clone(),
            keys.clone(),
            ModelKeySettings::new(providers),
        )
    });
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
                model_keys,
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
        keys,
    }
}

impl Api {
    async fn call(&self, token: &str, method: &str, path: &str, body: Option<Value>) -> Resp {
        let mut request = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(token);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let resp = request.send().await.unwrap();
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let bytes = resp.bytes().await.unwrap();
        Resp {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }
}

fn set_body(key: &str) -> Value {
    json!({ "key": key })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_no_section_every_procedure_is_model_keys_off() {
    let api = start(false).await;
    for (method, path, body) in [
        ("GET", "/api/me/model-keys", None),
        ("PUT", "/api/me/model-keys/openai", Some(set_body(KEY))),
        ("DELETE", "/api/me/model-keys/openai", None),
        (
            "PUT",
            "/api/me/model-keys/openai/cap",
            Some(json!({"dailyTokens": 5})),
        ),
    ] {
        let resp = api.call("ana", method, path, body).await;
        assert_eq!(resp.status, 404, "{method} {path}");
        assert_eq!(resp.body["code"], "model_keys_off", "{method} {path}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_person_sets_lists_caps_and_deletes_their_own_key() {
    let api = start(true).await;
    let none = api.call("ana", "GET", "/api/me/model-keys", None).await;
    assert_eq!(none.status, 200);
    assert!(none.no_store());
    let states: Vec<&str> = none
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["state"].as_str().unwrap())
        .collect();
    assert_eq!(states, ["none", "none"]);

    let set = api
        .call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai",
            Some(set_body(KEY)),
        )
        .await;
    assert_eq!(set.status, 200, "{:?}", set.body);
    assert!(set.no_store());
    assert_eq!(set.body["provider"], "openai");
    assert_eq!(set.body["state"], "ready");
    assert_eq!(
        set.body["models"],
        json!([{"name": "own.openai.gpt-5", "label": "Model gpt-5"}])
    );
    assert!(set.body["setAt"].is_string());
    assert!(set.body.get("dailyTokens").is_none(), "no default cap");

    let capped = api
        .call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai/cap",
            Some(json!({"dailyTokens": 250_000})),
        )
        .await;
    assert_eq!(capped.status, 200, "{:?}", capped.body);
    assert_eq!(capped.body["dailyTokens"], 250_000);
    assert_eq!(
        api.keys.cap_of(&UserId::new("ana-sub"), "openai"),
        Some(250_000)
    );
    let cleared = api
        .call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai/cap",
            Some(json!({})),
        )
        .await;
    assert_eq!(cleared.status, 200);
    assert!(cleared.body.get("dailyTokens").is_none());

    // nobody else's
    let other = api.call("ben", "GET", "/api/me/model-keys", None).await;
    assert!(
        other
            .body
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["state"] == "none")
    );

    let gone = api
        .call("ana", "DELETE", "/api/me/model-keys/openai", None)
        .await;
    assert_eq!(gone.status, 200, "{:?}", gone.body);
    assert_eq!(gone.body, json!({}));
    let again = api
        .call("ana", "DELETE", "/api/me/model-keys/openai", None)
        .await;
    assert_eq!(again.status, 200);
    let list = api.call("ana", "GET", "/api/me/model-keys", None).await;
    assert!(
        list.body
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["state"] == "none")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_answer_of_any_route_holds_the_key() {
    let api = start(true).await;
    let mut seen = Vec::new();
    seen.push(
        api.call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai",
            Some(set_body(KEY)),
        )
        .await,
    );
    seen.push(api.call("ana", "GET", "/api/me/model-keys", None).await);
    seen.push(
        api.call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai/cap",
            Some(json!({"dailyTokens": 1})),
        )
        .await,
    );
    seen.push(
        api.call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai",
            Some(set_body("short")),
        )
        .await,
    );
    seen.push(
        api.call(
            "ana",
            "PUT",
            "/api/me/model-keys/nowhere",
            Some(set_body(KEY)),
        )
        .await,
    );
    api.keys.fail_checks(Some(KeyCheckFailure::Auth));
    seen.push(
        api.call(
            "ana",
            "PUT",
            "/api/me/model-keys/anthropic",
            Some(set_body(KEY)),
        )
        .await,
    );
    api.keys.fail_checks(None);
    seen.push(
        api.call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai",
            Some(json!({"key": KEY, "extra": KEY})),
        )
        .await,
    );
    seen.push(
        api.call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai",
            Some(json!({"key": 5})),
        )
        .await,
    );
    for resp in &seen {
        let text = format!("{:?} {}", resp.body, resp.body);
        assert!(!text.contains("SENTINEL"), "{text}");
        assert!(resp.no_store() || resp.status == 415);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_key_that_breaks_a_rule_or_that_the_provider_refuses_is_422_with_its_field_or_class() {
    let api = start(true).await;
    let bad = api
        .call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai",
            Some(set_body("has a space")),
        )
        .await;
    assert_eq!(bad.status, 422);
    assert_eq!(bad.body["code"], "model_key_invalid");
    assert_eq!(bad.body["field"], "key");
    let unknown = api
        .call(
            "ana",
            "PUT",
            "/api/me/model-keys/nowhere",
            Some(set_body(KEY)),
        )
        .await;
    assert_eq!(
        (unknown.status, unknown.body["field"].as_str()),
        (422, Some("provider"))
    );
    let zero = api
        .call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai/cap",
            Some(json!({"dailyTokens": 0})),
        )
        .await;
    assert_eq!(
        (zero.status, zero.body["field"].as_str()),
        (422, Some("dailyTokens"))
    );
    for (failure, class) in [
        (KeyCheckFailure::Auth, "refused"),
        (KeyCheckFailure::Quota, "refused"),
        (KeyCheckFailure::Unreachable, "unreachable"),
    ] {
        api.keys.fail_checks(Some(failure));
        let refused = api
            .call(
                "ana",
                "PUT",
                "/api/me/model-keys/openai",
                Some(set_body(KEY)),
            )
            .await;
        assert_eq!(refused.status, 422, "{class}");
        assert_eq!(refused.body["code"], "model_key_refused");
        assert_eq!(refused.body["class"], class);
    }
    assert_eq!(api.keys.versions_held(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cap_on_a_key_that_is_not_set_is_404_and_a_deployment_that_is_down_is_503() {
    let api = start(true).await;
    let none = api
        .call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai/cap",
            Some(json!({"dailyTokens": 5})),
        )
        .await;
    assert_eq!(
        (none.status, none.body["code"].as_str()),
        (404, Some("model_key_not_found"))
    );
    api.keys.set_gateway_down(true);
    let down = api
        .call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai",
            Some(set_body(KEY)),
        )
        .await;
    assert_eq!(down.status, 503);
    api.keys.set_gateway_down(false);
    api.keys.set_vault_down(true);
    let down = api
        .call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai",
            Some(set_body(KEY)),
        )
        .await;
    assert_eq!(down.status, 503);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_body_that_is_not_the_request_is_400_in_fixed_words() {
    let api = start(true).await;
    for body in [json!({"key": 5}), json!({"secret": KEY}), json!({})] {
        let resp = api
            .call("ana", "PUT", "/api/me/model-keys/openai", Some(body))
            .await;
        assert_eq!(resp.status, 400, "{:?}", resp.body);
        let text = resp.body.to_string();
        assert!(!text.contains("SENTINEL"), "{text}");
    }
    assert_eq!(api.keys.writes(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_set_route_is_not_a_bulk_key_checking_oracle() {
    let api = start(true).await;
    api.keys.fail_checks(Some(KeyCheckFailure::Auth));
    for n in 0..10 {
        let resp = api
            .call(
                "ana",
                "PUT",
                "/api/me/model-keys/openai",
                Some(set_body(KEY)),
            )
            .await;
        assert_eq!(resp.status, 422, "offer {n}: {:?}", resp.body);
        // `refused` and nothing more: the provider's reason is not told
        assert_eq!(resp.body["class"], "refused");
    }
    let limited = api
        .call(
            "ana",
            "PUT",
            "/api/me/model-keys/openai",
            Some(set_body(KEY)),
        )
        .await;
    assert_eq!(limited.status, 429, "{:?}", limited.body);
    assert_eq!(limited.body["code"], "model_key_rate_limited");
    let writes = api.keys.writes();
    api.call(
        "ana",
        "PUT",
        "/api/me/model-keys/openai",
        Some(set_body(KEY)),
    )
    .await;
    assert_eq!(api.keys.writes(), writes);
    // another person is not limited
    api.keys.fail_checks(None);
    let other = api
        .call(
            "ben",
            "PUT",
            "/api/me/model-keys/openai",
            Some(set_body(KEY)),
        )
        .await;
    assert_eq!(other.status, 200);
}
