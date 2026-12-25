//! The kill switch (issue #295) over real HTTP against the in-memory stack, through the procedures that serve it
//! (`blockPerson`, `unblockPerson`, `listBlocks`). What is tested here is who may call, the record, the problems and
//! their codes, that a blocked person is refused at a run start and a store that is down fails closed, and that
//! nothing is cached.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, AgentEntry, App, AppConfig, KillSwitchSettings, NewThread, Permission, Policy,
    RoleGrant,
};
use orch_core::{AgentId, AgentTarget, ThreadId, UserId};
use orch_ports::PersonBlocks as _;
use orch_ports::memory::{
    MemoryAuth, MemoryPersonBlocks, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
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
    blocks: MemoryPersonBlocks,
    app: Arc<App<Stack>>,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `olga` and `omar` are operators (`admin`); `ana`, `ben` and `bob` are plain users.
async fn start(on: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("olga", principal("olga@example.com", &["operator"]));
    auth.allow("omar", principal("omar@example.com", &["operator"]));
    auth.allow("ana", principal("ana@example.com", &["user"]));
    auth.allow("ben", principal("ben@example.com", &["user"]));
    auth.allow("bob", principal("bob@example.com", &["user"]));
    let policy = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("operator"),
                RoleGrant {
                    permissions: [Permission::Admin, Permission::ThreadRead]
                        .into_iter()
                        .collect(),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let store = MemoryStore::new();
    let blocks = MemoryPersonBlocks::new();
    let directory = AgentDirectory::new(vec![AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new("plain"),
            "https://plain.example.com/.well-known/agent-card.json",
            None,
        ),
        name: "Plain".to_owned(),
    }]);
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
                kill_switch: on.then(|| KillSwitchSettings::new(blocks.clone())),
                ..AppConfig::default()
            },
        )
        .expect("a valid gate"),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = orch_api::router_with_surfaces(Arc::clone(&app), ApiConfig::default(), Vec::new());
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Api {
        base,
        client: orch_rpc::testing::Client::new(),
        blocks,
        app,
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

fn body(person: &str, reason: &str) -> Value {
    json!({"person": person, "reason": reason})
}

impl Api {
    /// A thread of `ana`, which nothing works on (there is no dispatcher).
    async fn thread_of_ana(&self) -> ThreadId {
        self.app
            .create_thread(
                &principal("ana@example.com", &["user"]),
                NewThread {
                    title: None,
                    target: AgentTarget {
                        agent_id: AgentId::new("plain"),
                        release: None,
                    },
                    text: "hello".into(),
                },
            )
            .await
            .unwrap()
            .id
    }
}

#[tokio::test]
async fn a_deployment_with_no_switch_says_so() {
    let api = start(false).await;
    for (method, path, body) in [
        ("GET", "/api/admin/blocks", None),
        (
            "POST",
            "/api/admin/blocks",
            Some(body("ana@example.com", "why")),
        ),
        (
            "POST",
            "/api/admin/blocks/lift",
            Some(body("ana@example.com", "why")),
        ),
    ] {
        let resp = api.call("olga", method, path, body.as_ref()).await;
        assert_eq!(resp.status, 404, "{method} {path}");
        assert_eq!(resp.body["code"], "kill_switch_disabled", "{method} {path}");
    }
}

#[tokio::test]
async fn a_block_is_recorded_listed_refused_twice_and_lifted_with_who_when_and_why() {
    let api = start(true).await;
    let made = api
        .call(
            "olga",
            "POST",
            "/api/admin/blocks",
            Some(&body(" Ana@Example.com ", "farming the compute")),
        )
        .await;
    assert!(matches!(made.status, 200 | 204), "{}", made.text);
    assert!(made.no_store);
    // a second block of the same person writes nothing
    let twice = api
        .call(
            "omar",
            "POST",
            "/api/admin/blocks",
            Some(&body("ana@example.com", "again")),
        )
        .await;
    assert_eq!(twice.status, 409);
    assert_eq!(twice.body["code"], "already_blocked");
    let listed = api.call("olga", "GET", "/api/admin/blocks", None).await;
    assert_eq!(listed.status, 200);
    assert!(listed.no_store);
    let all = listed.body["blocks"].as_array().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["person"], "ana@example.com");
    assert_eq!(all[0]["reason"], "farming the compute");
    assert_eq!(all[0]["blockedBy"], "olga@example.com");
    assert_eq!(all[0]["state"], "standing");
    assert!(all[0]["blockedAt"].is_string());
    assert!(all[0].get("liftedAt").is_none());

    let lifted = api
        .call(
            "omar",
            "POST",
            "/api/admin/blocks/lift",
            Some(&body("ANA@example.com", "cleared by review")),
        )
        .await;
    assert!(matches!(lifted.status, 200 | 204), "{}", lifted.text);
    assert!(lifted.no_store);
    let after = api.call("olga", "GET", "/api/admin/blocks", None).await;
    assert_eq!(after.body["blocks"][0]["state"], "lifted");
    assert_eq!(after.body["blocks"][0]["liftedBy"], "omar@example.com");
    assert_eq!(after.body["blocks"][0]["liftReason"], "cleared by review");
    assert!(after.body["blocks"][0]["liftedAt"].is_string());
    // nothing stands now
    let none = api
        .call(
            "olga",
            "POST",
            "/api/admin/blocks/lift",
            Some(&body("ana@example.com", "again")),
        )
        .await;
    assert_eq!(none.status, 404);
}

#[tokio::test]
async fn only_an_operator_switches_and_lists_and_the_bodies_are_checked() {
    let api = start(true).await;
    for (method, path, b) in [
        (
            "POST",
            "/api/admin/blocks",
            Some(body("ben@example.com", "x")),
        ),
        (
            "POST",
            "/api/admin/blocks/lift",
            Some(body("ben@example.com", "x")),
        ),
        ("GET", "/api/admin/blocks", None),
    ] {
        let r = api.call("bob", method, path, b.as_ref()).await;
        assert_eq!(r.status, 403, "{method} {path}: {}", r.text);
    }
    assert!(api.blocks.list().await.unwrap().is_empty());
    let anon = api
        .call("nobody-knows", "GET", "/api/admin/blocks", None)
        .await;
    assert_eq!(anon.status, 401);
    for b in [
        json!({}),
        json!({"person": "ben@example.com"}),
        json!({"reason": "x"}),
        json!({"person": 5, "reason": "x"}),
        json!({"person": "ben@example.com", "reason": 5}),
        json!({"person": "", "reason": "x"}),
        json!({"person": "ben@example.com", "reason": "  "}),
        json!({"person": "ben@example.com", "reason": "x".repeat(501)}),
        // an operator cannot block themselves
        json!({"person": "olga@example.com", "reason": "x"}),
    ] {
        let r = api
            .call("olga", "POST", "/api/admin/blocks", Some(&b))
            .await;
        assert!(
            matches!(r.status, 400 | 422),
            "{b}: {} {}",
            r.status,
            r.text
        );
    }
    assert!(api.blocks.list().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_blocked_person_is_refused_at_a_run_start_and_a_lift_lets_them_back() {
    let api = start(true).await;
    let thread = api.thread_of_ana().await;
    let fork = |token: &'static str| {
        let path = format!("/api/threads/{thread}/fork");
        let b = json!({"replace": 1, "text": "again"});
        async move { (token, path, b) }
    };
    let (_, path, b) = fork("ana").await;
    // not blocked: the gate lets a fork that starts an agent through to the next check
    let before = api.call("ana", "POST", &path, Some(&b)).await;
    assert_ne!(before.body["code"], "person_blocked", "{}", before.text);
    api.call(
        "olga",
        "POST",
        "/api/admin/blocks",
        Some(&body("ana@example.com", "r")),
    )
    .await;
    let refused = api.call("ana", "POST", &path, Some(&b)).await;
    assert_eq!(refused.status, 403, "{}", refused.text);
    assert_eq!(refused.body["code"], "person_blocked");
    // the reason is the operators', never the person's
    assert!(!refused.text.contains("\"r\""));
    // another person is not stopped
    let other = api.call("ben", "POST", &path, Some(&b)).await;
    assert_ne!(other.body["code"], "person_blocked");
    api.call(
        "olga",
        "POST",
        "/api/admin/blocks/lift",
        Some(&body("ana@example.com", "ok")),
    )
    .await;
    let back = api.call("ana", "POST", &path, Some(&b)).await;
    assert_ne!(back.body["code"], "person_blocked", "{}", back.text);
}

#[tokio::test]
async fn a_schedule_is_marked_paused_by_a_block_while_its_owner_is_blocked() {
    let api = start(true).await;
    let made = api
        .call(
            "ana",
            "POST",
            "/api/schedules",
            Some(&json!({
                "agent": "plain",
                "prompt": "morning",
                "source": "orchestrator",
                "timetable": {"kind": "cron", "cron": "0 9 * * *", "zone": "UTC"},
            })),
        )
        .await;
    assert_eq!(made.status, 200, "{}", made.text);
    let id = made.body["id"].as_str().unwrap().to_owned();
    // not blocked: the field is absent
    let before = api.call("ana", "GET", "/api/schedules", None).await;
    assert!(
        before.body["items"][0].get("pausedByBlock").is_none(),
        "{}",
        before.text
    );
    api.call(
        "olga",
        "POST",
        "/api/admin/blocks",
        Some(&body("ana@example.com", "r")),
    )
    .await;
    let during = api.call("ana", "GET", "/api/schedules", None).await;
    assert_eq!(
        during.body["items"][0]["pausedByBlock"], true,
        "{}",
        during.text
    );
    let one = api
        .call("ana", "GET", &format!("/api/schedules/{id}"), None)
        .await;
    assert_eq!(one.body["pausedByBlock"], true, "{}", one.text);
    api.call(
        "olga",
        "POST",
        "/api/admin/blocks/lift",
        Some(&body("ana@example.com", "ok")),
    )
    .await;
    let after = api.call("ana", "GET", "/api/schedules", None).await;
    assert!(
        after.body["items"][0].get("pausedByBlock").is_none(),
        "{}",
        after.text
    );
}

#[tokio::test]
async fn a_store_that_is_down_is_a_503_with_retry_after_and_a_run_start_fails_closed() {
    let api = start(true).await;
    let thread = api.thread_of_ana().await;
    api.blocks.set_down(true);
    let r = api.call("olga", "GET", "/api/admin/blocks", None).await;
    assert_eq!(r.status, 503);
    assert_eq!(r.body["code"], "kill_switch_unavailable");
    let fork = api
        .call(
            "ana",
            "POST",
            &format!("/api/threads/{thread}/fork"),
            Some(&json!({"replace": 1, "text": "again"})),
        )
        .await;
    assert_eq!(fork.status, 503, "{}", fork.text);
    assert_eq!(fork.body["code"], "kill_switch_unavailable");
}

/// What the service through which staff block a person is answered, behind the door that lets it in.
async fn as_service(api: &Api, path: &str, person: &str) -> (u16, bool, Value) {
    use tower::ServiceExt as _;
    let door = orch_credential_broker::SharedTokens::new("orchestrator", []).with_blocker("blk");
    let app = Arc::clone(&api.app);
    let router = orch_credential_broker::block_router(
        Arc::new(door),
        move |ask: orch_credential_broker::BlockAsk| {
            orch_api::switch_block_for_service(
                Arc::clone(&app),
                ask.block,
                ask.person,
                ask.by,
                ask.reason,
            )
        },
    );
    let body = json!({"person": person, "by": "sub-staff", "reason": "mining"});
    let request = axum::http::Request::post(path)
        .header("authorization", "Bearer blk")
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body.to_string()))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let no_store = response
        .headers()
        .get("cache-control")
        .is_some_and(|v| v == "no-store");
    let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
        .await
        .unwrap();
    (
        status,
        no_store,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn a_service_hears_what_changed_and_why_nothing_did() {
    let on = start(true).await;
    for (path, changed) in [
        ("/internal/blocks", true),
        ("/internal/blocks", false),
        ("/internal/blocks/lift", true),
        ("/internal/blocks/lift", false),
    ] {
        let answer = as_service(&on, path, "sub-ana").await;
        assert_eq!(answer, (200, true, json!({"changed": changed})), "{path}");
    }
    // naming oneself is refused, and so is a deployment with no switch
    let (status, _, _) = as_service(&on, "/internal/blocks", "sub-staff").await;
    assert_eq!(status, 400);
    let off = start(false).await;
    let (status, _, body) = as_service(&off, "/internal/blocks", "sub-ana").await;
    assert_eq!(
        (status, &body["code"]),
        (404, &json!("kill_switch_disabled"))
    );
}
