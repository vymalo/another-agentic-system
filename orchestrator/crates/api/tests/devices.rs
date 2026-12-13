//! A person's own push devices (ADR 0077, slice N3b) over real HTTP against the in-memory stack, through the
//! procedures that serve them (`listMyDevices`, `registerDevice`, `deleteDevice`) and `getConfig`. What is
//! tested here is who may call, what each answer says, that no answer or log-bound text holds an address, a
//! key or a digest, that the address is sealed and the store keeps none, and the problems and their codes.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, App, AppConfig, DeviceSettings, NotificationsPublic, Permission, Policy,
    RoleGrant, SealedByStore,
};
use orch_core::UserId;
use orch_ports::memory::{
    MemoryAuth, MemorySecretStore, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    Channel, FixedRegistry, NoModel, NotificationStore, PortSet, Principal, Role, SystemClock,
};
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

/// Made-up values that no answer, `Debug` or stored row may show.
const SECRET: &str = "sentinel-endpoint-test-only";
const P256DH: &str = "sentinel-p256dh-test-only";
const AUTH: &str = "sentinel-auth-test-only";
const VAPID_PUBLIC: &str = "BTestOnlyVapidPublicKey";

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
    store: MemoryStore,
    secrets: MemorySecretStore,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `ana` and `bob` read threads; `eve` holds no permission at all.
async fn start(push: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("ana", principal("ana@example.com", &["user"]));
    auth.allow("bob", principal("bob@example.com", &["user"]));
    auth.allow("eve", principal("eve@example.com", &["nobody"]));
    let policy = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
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
    let secrets = MemorySecretStore::new();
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
                devices: push.then(|| {
                    DeviceSettings::new(
                        Arc::new(SealedByStore(secrets.clone())),
                        b"test-only-address-digest-key-0123456789".to_vec(),
                        NotificationsPublic {
                            channels: vec![Channel::WebPush, Channel::UnifiedPush],
                            vapid_public_key: Some(VAPID_PUBLIC.to_owned()),
                        },
                    )
                }),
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
        store,
        secrets,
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

fn subscription(path: &str) -> Value {
    json!({
        "channel": "webpush",
        "platform": "web",
        "label": "Laptop",
        "subscription": {
            "endpoint": format!("https://push.example.test/{path}/{SECRET}"),
            "keys": { "p256dh": P256DH, "auth": AUTH }
        }
    })
}

#[tokio::test]
async fn a_deployment_that_sends_no_push_says_so_and_config_has_no_notifications() {
    let api = start(false).await;
    let config = api.call("ana", "GET", "/api/config", None).await;
    assert_eq!(config.status, 200);
    assert!(
        config.body.get("notifications").is_none(),
        "{}",
        config.text
    );
    for (method, path, body) in [
        ("GET", "/api/me/devices", None),
        ("POST", "/api/me/devices", Some(subscription("a"))),
        (
            "DELETE",
            "/api/me/devices/0198c2d4-0000-7000-8000-000000000001",
            None,
        ),
    ] {
        let resp = api.call("ana", method, path, body.as_ref()).await;
        assert_eq!(resp.status, 404, "{method} {path}");
        assert_eq!(
            resp.body["code"], "notifications_disabled",
            "{method} {path}"
        );
    }
}

#[tokio::test]
async fn config_gives_the_channels_and_the_public_key_and_never_a_private_one() {
    let api = start(true).await;
    let config = api.call("bob", "GET", "/api/config", None).await;
    assert_eq!(config.status, 200);
    assert_eq!(
        config.body["notifications"],
        json!({"channels": ["webpush", "unifiedpush"], "vapidPublicKey": VAPID_PUBLIC})
    );
}

#[tokio::test]
async fn a_device_registers_lists_and_is_removed_and_no_answer_holds_the_address() {
    let api = start(true).await;
    let created = api
        .call("ana", "POST", "/api/me/devices", Some(&subscription("a")))
        .await;
    assert!(matches!(created.status, 200 | 201), "{}", created.text);
    assert!(created.no_store);
    let id = created.body["id"].as_str().unwrap().to_owned();
    assert_eq!(created.body.as_object().unwrap().len(), 1);

    let listed = api.call("ana", "GET", "/api/me/devices", None).await;
    assert_eq!(listed.status, 200);
    assert!(listed.no_store);
    let devices = listed.body["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0]["id"], id);
    assert_eq!(devices[0]["channel"], "webpush");
    assert_eq!(devices[0]["platform"], "web");
    assert_eq!(devices[0]["label"], "Laptop");
    assert!(devices[0]["createdAt"].is_string());
    for word in [SECRET, P256DH, AUTH] {
        assert!(
            !created.text.contains(word) && !listed.text.contains(word),
            "{word}"
        );
    }

    // sealed in the secret store; the notification store holds a digest and no word of the address
    assert_eq!(api.secrets.len(), 1);
    let ana = UserId::new("ana@example.com");
    let held = format!("{:?}", api.store.list_devices(&ana).await.unwrap());
    assert!(!held.contains(SECRET) && !held.contains(P256DH) && !held.contains(AUTH));

    let removed = api
        .call("ana", "DELETE", &format!("/api/me/devices/{id}"), None)
        .await;
    assert!(matches!(removed.status, 200 | 204), "{}", removed.text);
    assert!(api.secrets.is_empty());
    let after = api.call("ana", "GET", "/api/me/devices", None).await;
    assert_eq!(after.body, json!({"devices": []}));
}

#[tokio::test]
async fn the_same_subscription_again_is_the_same_device() {
    let api = start(true).await;
    let first = api
        .call("ana", "POST", "/api/me/devices", Some(&subscription("a")))
        .await;
    let again = api
        .call("ana", "POST", "/api/me/devices", Some(&subscription("a")))
        .await;
    assert!(matches!(first.status, 200 | 201));
    assert!(matches!(again.status, 200 | 201));
    assert_eq!(first.body["id"], again.body["id"]);
    let listed = api.call("ana", "GET", "/api/me/devices", None).await;
    assert_eq!(listed.body["devices"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn another_persons_device_is_a_404_and_nobody_lists_it() {
    let api = start(true).await;
    let created = api
        .call("ana", "POST", "/api/me/devices", Some(&subscription("a")))
        .await;
    let id = created.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        api.call("bob", "GET", "/api/me/devices", None).await.body,
        json!({"devices": []})
    );
    let stranger = api
        .call("bob", "DELETE", &format!("/api/me/devices/{id}"), None)
        .await;
    assert_eq!(stranger.status, 404);
    let junk = api
        .call("bob", "DELETE", "/api/me/devices/not-an-id", None)
        .await;
    assert_eq!(junk.status, 404);
    assert_eq!(api.secrets.len(), 1, "a stranger erased nothing");
}

#[tokio::test]
async fn a_person_without_thread_read_is_forbidden() {
    let api = start(true).await;
    for (method, path, body) in [
        ("GET", "/api/me/devices", None),
        ("POST", "/api/me/devices", Some(subscription("a"))),
    ] {
        let resp = api.call("eve", method, path, body.as_ref()).await;
        assert_eq!(resp.status, 403, "{method} {path}");
    }
    assert!(api.secrets.is_empty());
}

#[tokio::test]
async fn an_endpoint_that_is_not_public_https_is_422_and_is_not_echoed() {
    let api = start(true).await;
    for endpoint in [
        "http://push.example.test/a",
        "https://127.0.0.1/a",
        "https://192.168.1.5/a",
        "https://169.254.169.254/a",
    ] {
        let mut body = subscription("a");
        body["subscription"]["endpoint"] = json!(endpoint);
        let resp = api
            .call("ana", "POST", "/api/me/devices", Some(&body))
            .await;
        assert_eq!(resp.status, 422, "{endpoint}: {}", resp.text);
        assert_eq!(resp.body["code"], "invalid_endpoint");
        assert!(!resp.text.contains(endpoint), "{endpoint}");
    }
    assert!(api.secrets.is_empty());
}

#[tokio::test]
async fn a_body_that_is_wrong_is_400_with_fixed_words_and_a_channel_not_taken_is_422() {
    let api = start(true).await;
    let mut bad_channel = subscription("a");
    bad_channel["channel"] = json!(SECRET);
    let mut no_keys = subscription("a");
    no_keys["subscription"]
        .as_object_mut()
        .unwrap()
        .remove("keys");
    let mut no_sub = subscription("a");
    no_sub.as_object_mut().unwrap().remove("subscription");
    for body in [&bad_channel, &no_keys, &no_sub] {
        let resp = api.call("ana", "POST", "/api/me/devices", Some(body)).await;
        assert_eq!(resp.status, 400, "{}", resp.text);
        assert!(!resp.text.contains(SECRET), "{}", resp.text);
    }
    let mut ntfy = subscription("a");
    ntfy["channel"] = json!("ntfy");
    let resp = api
        .call("ana", "POST", "/api/me/devices", Some(&ntfy))
        .await;
    assert_eq!(resp.status, 422);
    assert_eq!(resp.body["code"], "channel_unavailable");
}

#[tokio::test]
async fn the_eleventh_device_is_409() {
    let api = start(true).await;
    for n in 0..10 {
        let resp = api
            .call(
                "ana",
                "POST",
                "/api/me/devices",
                Some(&subscription(&format!("d{n}"))),
            )
            .await;
        assert!(matches!(resp.status, 200 | 201), "{}", resp.text);
    }
    let resp = api
        .call(
            "ana",
            "POST",
            "/api/me/devices",
            Some(&subscription("eleventh")),
        )
        .await;
    assert_eq!(resp.status, 409);
    assert_eq!(resp.body["code"], "too_many_devices");
}

#[tokio::test]
async fn a_secret_store_that_is_down_is_503_with_a_retry_and_keeps_no_device() {
    let api = start(true).await;
    api.secrets.set_down(true);
    let resp = api
        .call("ana", "POST", "/api/me/devices", Some(&subscription("a")))
        .await;
    assert_eq!(resp.status, 503);
    assert_eq!(resp.body["code"], "notifications_unavailable");
    api.secrets.set_down(false);
    let listed = api.call("ana", "GET", "/api/me/devices", None).await;
    assert_eq!(listed.body, json!({"devices": []}));
}
