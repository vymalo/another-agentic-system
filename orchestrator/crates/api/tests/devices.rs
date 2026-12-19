//! A person's own push devices (ADR 0077, slice N3b) over real HTTP against the in-memory stack, through the
//! procedures that serve them (`listMyDevices`, `registerDevice`, `deleteDevice`) and `getConfig`. What is
//! tested here is who may call, what each answer says, that no answer or log-bound text holds an address, a
//! key or a digest, that the address is sealed and the store keeps none, and the problems and their codes.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, App, AppConfig, Delivering, DeviceSettings, NotificationsPublic, Permission,
    Policy, RoleGrant, SealedByStore,
};
use orch_core::{
    Actor, AgentId, AgentTarget, EventBody, ThreadId, ThreadState, UserId, UserMessageData,
};
use orch_ports::memory::{
    MemoryAuth, MemoryPushSender, MemorySecretStore, MemoryStore, MemoryWakeup, ScriptedAgent,
    SeqIds,
};
use orch_ports::{
    Channel, Commit, FixedRegistry, NewEvent, NewThreadRecord, NoModel, NotificationStore, PortSet,
    Principal, Role, SystemClock, ThreadStore,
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
    sender: MemoryPushSender,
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
    let sender = MemoryPushSender::new();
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
                    .with_delivery(Arc::new(Delivering(sender.clone())))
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
        sender,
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

// ---------------------------------------------------------------------------- slice N3d: settings and the test push

impl Api {
    async fn thread(&self, owner: &str) -> ThreadId {
        let at: jiff::Timestamp = "2026-12-14T12:00:00Z".parse().unwrap();
        let owner = UserId::new(owner);
        let id = ThreadId(uuid::Uuid::now_v7());
        self.store
            .create_thread(
                NewThreadRecord {
                    id,
                    owner: owner.clone(),
                    title: "t".into(),
                    description: None,
                    target: AgentTarget {
                        agent_id: AgentId::new("coder"),
                        release: None,
                    },
                    context_id: None,
                    rail_parent: None,
                    child_of: None,
                    now: at,
                    temporary: false,
                    main: false,
                    hook: None,
                },
                Commit {
                    new_state: ThreadState::Done,
                    job: None,
                    events: vec![NewEvent {
                        at,
                        actor: Actor::user(&owner),
                        body: EventBody::UserMessage(UserMessageData::new("hi")),
                        idempotency_key: None,
                    }],
                    outbox: Vec::new(),
                    binding: None,
                    now: at,
                    lease: None,
                    watches: Vec::new(),
                    timers: Vec::new(),
                    inbox: None,
                    finishes_outbox: None,
                    title: None,
                    description: None,
                    sharing: None,
                    skip_unsent_delegates: false,
                },
            )
            .await
            .unwrap();
        id
    }

    async fn registered(&self, token: &str, path: &str) -> String {
        let created = self
            .call(token, "POST", "/api/me/devices", Some(&subscription(path)))
            .await;
        created.body["id"].as_str().unwrap().to_owned()
    }
}

#[tokio::test]
async fn the_settings_are_all_and_english_until_changed_then_what_was_put() {
    let api = start(true).await;
    let first = api
        .call("ana", "GET", "/api/me/notification-settings", None)
        .await;
    assert_eq!(first.status, 200);
    assert!(first.no_store);
    assert_eq!(first.body, json!({"level": "all", "language": "en"}));
    let put = api
        .call(
            "ana",
            "PUT",
            "/api/me/notification-settings",
            Some(&json!({"level": "needs_you"})),
        )
        .await;
    assert_eq!(put.status, 200, "{}", put.text);
    assert_eq!(put.body, json!({"level": "needs_you", "language": "en"}));
    let again = api
        .call("ana", "GET", "/api/me/notification-settings", None)
        .await;
    assert_eq!(again.body, put.body);
    let other = api
        .call("bob", "GET", "/api/me/notification-settings", None)
        .await;
    assert_eq!(other.body, json!({"level": "all", "language": "en"}));
}

#[tokio::test]
async fn a_bad_level_or_language_is_422_with_its_code_and_a_bad_body_is_400() {
    let api = start(true).await;
    for (body, code) in [
        (json!({"level": "inherit"}), "invalid_level"),
        (json!({"level": "loud"}), "invalid_level"),
        (
            json!({"level": "all", "language": "fr"}),
            "invalid_language",
        ),
        (
            json!({"level": "all", "language": "EN"}),
            "invalid_language",
        ),
    ] {
        let resp = api
            .call("ana", "PUT", "/api/me/notification-settings", Some(&body))
            .await;
        assert_eq!(resp.status, 422, "{body}: {}", resp.text);
        assert_eq!(resp.body["code"], code, "{body}");
    }
    for body in [json!({}), json!({"level": 1})] {
        let resp = api
            .call("ana", "PUT", "/api/me/notification-settings", Some(&body))
            .await;
        assert_eq!(resp.status, 400, "{body}");
    }
    let kept = api
        .call("ana", "GET", "/api/me/notification-settings", None)
        .await;
    assert_eq!(kept.body, json!({"level": "all", "language": "en"}));
}

#[tokio::test]
async fn a_thread_level_is_inherit_until_set_and_inherit_puts_it_back() {
    let api = start(true).await;
    let thread = api.thread("ana@example.com").await;
    let path = format!("/api/threads/{thread}/notifications");
    let first = api.call("ana", "GET", &path, None).await;
    assert_eq!(first.status, 200, "{}", first.text);
    assert!(first.no_store);
    assert_eq!(first.body, json!({"level": "inherit"}));
    for level in ["off", "needs_you", "all", "inherit"] {
        let put = api
            .call("ana", "PUT", &path, Some(&json!({"level": level})))
            .await;
        assert_eq!(put.status, 200, "{level}: {}", put.text);
        assert_eq!(put.body, json!({"level": level}));
        assert_eq!(api.call("ana", "GET", &path, None).await.body, put.body);
    }
    let bad = api
        .call("ana", "PUT", &path, Some(&json!({"level": "loud"})))
        .await;
    assert_eq!(bad.status, 422);
    assert_eq!(bad.body["code"], "invalid_level");
}

#[tokio::test]
async fn a_thread_of_another_person_or_a_bad_id_is_404_for_both_calls() {
    let api = start(true).await;
    let thread = api.thread("ana@example.com").await;
    let path = format!("/api/threads/{thread}/notifications");
    assert_eq!(api.call("bob", "GET", &path, None).await.status, 404);
    assert_eq!(
        api.call("bob", "PUT", &path, Some(&json!({"level": "off"})))
            .await
            .status,
        404
    );
    assert_eq!(
        api.call("ana", "GET", &path, None).await.body,
        json!({"level": "inherit"})
    );
    for junk in ["not-an-id", "0198c2d4-0000-7000-8000-000000000001"] {
        let path = format!("/api/threads/{junk}/notifications");
        assert_eq!(api.call("ana", "GET", &path, None).await.status, 404);
    }
}

#[tokio::test]
async fn a_test_push_is_202_and_reaches_the_device_without_a_thread() {
    let api = start(true).await;
    let id = api.registered("ana", "a").await;
    let resp = api
        .call("ana", "POST", &format!("/api/me/devices/{id}/test"), None)
        .await;
    assert!(matches!(resp.status, 200 | 202), "{}", resp.text);
    assert!(resp.no_store);
    let listed = api.call("ana", "GET", "/api/me/devices", None).await;
    assert!(listed.body["devices"][0]["lastPushAt"].is_string());
    for word in [SECRET, P256DH, AUTH] {
        assert!(!resp.text.contains(word));
    }
}

#[tokio::test]
async fn a_test_push_to_a_device_that_is_not_the_callers_or_does_not_exist_is_404() {
    let api = start(true).await;
    let id = api.registered("ana", "a").await;
    let stranger = api
        .call("bob", "POST", &format!("/api/me/devices/{id}/test"), None)
        .await;
    assert_eq!(stranger.status, 404);
    for junk in ["not-an-id", "0198c2d4-0000-7000-8000-000000000001"] {
        let resp = api
            .call("ana", "POST", &format!("/api/me/devices/{junk}/test"), None)
            .await;
        assert_eq!(resp.status, 404, "{junk}");
    }
}

#[tokio::test]
async fn a_test_push_is_limited_to_five_in_a_burst_with_a_retry_after() {
    let api = start(true).await;
    let id = api.registered("ana", "a").await;
    let path = format!("/api/me/devices/{id}/test");
    for n in 0..5 {
        let resp = api.call("ana", "POST", &path, None).await;
        assert!(matches!(resp.status, 200 | 202), "{n}: {}", resp.text);
    }
    let limited = api.call("ana", "POST", &path, None).await;
    assert_eq!(limited.status, 429);
    assert_eq!(limited.body["code"], "rate_limited");
    // the limit is the person's own
    let other = api.registered("bob", "b").await;
    let resp = api
        .call(
            "bob",
            "POST",
            &format!("/api/me/devices/{other}/test"),
            None,
        )
        .await;
    assert!(matches!(resp.status, 200 | 202));
}

#[tokio::test]
async fn a_test_push_that_cannot_go_says_why() {
    let api = start(true).await;
    let id = api.registered("ana", "half-made").await;
    let ana = UserId::new("ana@example.com");
    use orch_ports::{SecretServer, SecretStore};
    api.secrets
        .delete(
            &ana,
            &SecretServer::device(orch_ports::DeviceId(id.parse().unwrap())),
        )
        .await
        .unwrap();
    let resp = api
        .call("ana", "POST", &format!("/api/me/devices/{id}/test"), None)
        .await;
    assert_eq!(resp.status, 409);
    assert_eq!(resp.body["code"], "no_sealed_address");

    let id = api.registered("bob", "dead").await;
    let address = orch_ports::DeviceAddress::new(
        &format!("https://push.example.test/dead/{SECRET}"),
        Some(orch_ports::DeviceKeys::new(P256DH, AUTH).unwrap()),
    )
    .unwrap();
    for (outcome, status, code) in [
        (
            orch_ports::testkit::notifications::PushOutcome::Refuses,
            409,
            "push_refused",
        ),
        (
            orch_ports::testkit::notifications::PushOutcome::Busy {
                retry_after: Some(std::time::Duration::from_secs(30)),
            },
            503,
            "push_unavailable",
        ),
        (
            orch_ports::testkit::notifications::PushOutcome::Gone,
            409,
            "device_gone",
        ),
    ] {
        api.sender.script(&address, outcome);
        let resp = api
            .call("bob", "POST", &format!("/api/me/devices/{id}/test"), None)
            .await;
        assert_eq!(resp.status, status, "{code}: {}", resp.text);
        assert_eq!(resp.body["code"], code);
        assert!(!resp.text.contains(SECRET));
    }
    // a gone device was removed
    let listed = api.call("bob", "GET", "/api/me/devices", None).await;
    assert_eq!(listed.body, json!({"devices": []}));
}

#[tokio::test]
async fn the_new_procedures_say_not_enabled_without_push_and_forbid_a_person_without_thread_read() {
    let off = start(false).await;
    let thread = off.thread("ana@example.com").await;
    for (method, path, body) in [
        ("GET", "/api/me/notification-settings".to_owned(), None),
        (
            "PUT",
            "/api/me/notification-settings".to_owned(),
            Some(json!({"level": "all"})),
        ),
        ("GET", format!("/api/threads/{thread}/notifications"), None),
        (
            "PUT",
            format!("/api/threads/{thread}/notifications"),
            Some(json!({"level": "all"})),
        ),
        (
            "POST",
            "/api/me/devices/0198c2d4-0000-7000-8000-000000000001/test".to_owned(),
            None,
        ),
    ] {
        let resp = off.call("ana", method, &path, body.as_ref()).await;
        assert_eq!(resp.status, 404, "{method} {path}");
        assert_eq!(resp.body["code"], "notifications_disabled", "{path}");
    }
    let on = start(true).await;
    for (method, path, body) in [
        ("GET", "/api/me/notification-settings", None),
        (
            "PUT",
            "/api/me/notification-settings",
            Some(json!({"level": "all"})),
        ),
        (
            "POST",
            "/api/me/devices/0198c2d4-0000-7000-8000-000000000001/test",
            None,
        ),
    ] {
        let resp = on.call("eve", method, path, body.as_ref()).await;
        assert_eq!(resp.status, 403, "{method} {path}");
    }
}

// ---------------------------------------------------------------------------- a notification read back by id

/// Records a notification of `owner` for `thread` in the store, as the application does when it tells.
async fn record(
    api: &Api,
    owner: &str,
    thread: ThreadId,
    expires: Option<jiff::Timestamp>,
) -> orch_ports::NotificationId {
    use orch_core::{NotifyClass, NotifyIntent, NotifyKind};
    let id = orch_ports::NotificationId(uuid::Uuid::now_v7());
    let intent = NotifyIntent {
        class: NotifyClass::NeedsYou,
        kind: NotifyKind::NeedsYou,
        thread,
        count: 2,
        cause: 5,
        expires,
    };
    api.store
        .record_notification(&UserId::new(owner), id, &intent, jiff::Timestamp::now())
        .await
        .unwrap();
    id
}

#[tokio::test]
async fn a_person_reads_their_own_notification_and_it_holds_ids_and_a_count_and_no_word() {
    let api = start(true).await;
    let thread = api.thread("ana@example.com").await;
    let soon = jiff::Timestamp::now() + jiff::SignedDuration::from_hours(1);
    let id = record(&api, "ana@example.com", thread, Some(soon)).await;
    let got = api
        .call("ana", "GET", &format!("/api/me/notifications/{id}"), None)
        .await;
    assert_eq!(got.status, 200, "{}", got.text);
    assert!(got.no_store);
    let mut members: Vec<&str> = got
        .body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    members.sort_unstable();
    assert_eq!(members, ["at", "count", "id", "kind", "thread"]);
    assert_eq!(got.body["id"], id.to_string());
    assert_eq!(got.body["kind"], "needs_you");
    assert_eq!(got.body["thread"], thread.to_string());
    assert_eq!(got.body["count"], 2);
    assert!(
        got.body["at"]
            .as_str()
            .unwrap()
            .parse::<jiff::Timestamp>()
            .is_ok()
    );
    // the thread's own title is "t": nothing of the thread is in the answer but its id
    assert!(!got.text.contains("title"), "{}", got.text);
}

#[tokio::test]
async fn another_persons_notification_a_missing_one_and_a_bad_id_are_the_same_404() {
    let api = start(true).await;
    let thread = api.thread("ana@example.com").await;
    let id = record(&api, "ana@example.com", thread, None).await;
    let theirs = api
        .call("bob", "GET", &format!("/api/me/notifications/{id}"), None)
        .await;
    let never = api
        .call(
            "ana",
            "GET",
            "/api/me/notifications/0198c2d4-0000-7000-8000-000000000001",
            None,
        )
        .await;
    let junk = api
        .call("ana", "GET", "/api/me/notifications/not-an-id", None)
        .await;
    for resp in [&theirs, &never, &junk] {
        assert_eq!(resp.status, 404, "{}", resp.text);
    }
    assert_eq!(
        theirs.body, never.body,
        "a 404 that tells them apart is a leak"
    );
    assert!(!theirs.text.contains(&id.to_string()));
}

#[tokio::test]
async fn an_expired_notification_is_a_404() {
    let api = start(true).await;
    let thread = api.thread("ana@example.com").await;
    let gone = jiff::Timestamp::now() - jiff::SignedDuration::from_secs(60);
    let id = record(&api, "ana@example.com", thread, Some(gone)).await;
    let got = api
        .call("ana", "GET", &format!("/api/me/notifications/{id}"), None)
        .await;
    assert_eq!(got.status, 404, "{}", got.text);
}

#[tokio::test]
async fn reading_a_notification_needs_push_and_thread_read() {
    let off = start(false).await;
    let resp = off
        .call(
            "ana",
            "GET",
            "/api/me/notifications/0198c2d4-0000-7000-8000-000000000001",
            None,
        )
        .await;
    assert_eq!(resp.status, 404);
    assert_eq!(resp.body["code"], "notifications_disabled");
    let on = start(true).await;
    let resp = on
        .call(
            "eve",
            "GET",
            "/api/me/notifications/0198c2d4-0000-7000-8000-000000000001",
            None,
        )
        .await;
    assert_eq!(resp.status, 403);
}
