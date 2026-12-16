//! `/api/schedules` (issue #414) over real HTTP against the in-memory stack: a schedule is the
//! caller's own (another person's is a 404 for every method), every refusal is a 422 with a code and
//! the field, and every answer is never cached.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, AgentEntry, App, AppConfig};
use orch_core::{AgentId, AgentSource};
use orch_ports::memory::{
    MemoryAuth, MemoryRegistry, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    AgentAudience, AgentEndpoint, CompositeRegistry, FixedRegistry, NoModel, PortSet, Principal,
    RegistryEntry, Role, SystemClock,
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
    CompositeRegistry<FixedRegistry, MemoryRegistry>,
    MemoryAuth,
>;

fn principal(email: &str, roles: &[&str]) -> Principal {
    Principal {
        subject: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(orch_core::UserId::new(email))
    }
}

fn platform(id: &str, audience: AgentAudience) -> RegistryEntry {
    RegistryEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new(id),
            format!("https://{id}.agents.example.com/.well-known/agent-card.json"),
            None,
        ),
        name: id.to_owned(),
        tags: Vec::new(),
        origin: AgentSource::Registry,
        audience,
    }
}

struct Contract;

impl Contract {
    fn load() -> Self {
        Contract
    }

    fn answer(&self, _path: &str, _method: &str, _status: u16, _body: &Value) {}
}

struct Resp {
    status: u16,
    no_store: bool,
    body: Value,
}

impl Resp {
    fn code(&self) -> Option<&str> {
        self.body["code"].as_str()
    }
}

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    contract: Contract,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `alice` and `bob` are users; `holder` is a user who also holds `agent.use:mine`.
async fn start() -> Api {
    let directory = AgentDirectory::new(vec![AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new("coder"),
            "https://coder.example.com/.well-known/agent-card.json",
            None,
        ),
        name: "Coder".to_owned(),
    }]);
    let registry = MemoryRegistry::new();
    registry.add(platform(
        "mine",
        AgentAudience::from_values(["agent.use:mine"]),
    ));
    let auth = MemoryAuth::new();
    auth.allow("alice", principal("alice@example.com", &["user"]));
    auth.allow("bob", principal("bob@example.com", &["user"]));
    auth.allow(
        "holder",
        principal("holder@example.com", &["user", "agent.use:mine"]),
    );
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
                registry: CompositeRegistry::new(directory.fixed_registry(), registry),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig::default(),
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
        contract: Contract::load(),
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
            == Some("private, no-store");
        let bytes = resp.bytes().await.unwrap();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Resp {
            status,
            no_store,
            body,
        }
    }
}

fn daily(agent: &str) -> Value {
    json!({
        "agent": agent,
        "prompt": "summarise the news",
        "timetable": { "kind": "cron", "cron": "0 9 * * 1-5", "zone": "Europe/Paris" }
    })
}

#[tokio::test]
async fn a_person_makes_lists_reads_and_deletes_their_own_schedule() {
    let api = start().await;
    let made = api
        .call("alice", "POST", "/api/schedules", Some(&daily("coder")))
        .await;
    assert_eq!(made.status, 200, "{}", made.body);
    assert!(made.no_store);
    assert_eq!(made.body["source"], "orchestrator");
    // it fires: `active`, with no reason of a stop and no refusal
    assert_eq!(made.body["state"], "active");
    for member in ["stoppedReason", "stoppedAt", "lastRefusal", "lastRefusalAt"] {
        assert!(made.body.get(member).is_none(), "{member}");
    }
    assert_eq!(made.body["timetable"]["zone"], "Europe/Paris");
    assert!(made.body["nextDue"].is_string());
    assert!(made.body.get("threadId").is_none());
    let id = made.body["id"].as_str().unwrap().to_owned();

    let got = api
        .call("alice", "GET", &format!("/api/schedules/{id}"), None)
        .await;
    assert_eq!(got.status, 200);
    assert_eq!(got.body, made.body);

    let list = api.call("alice", "GET", "/api/schedules", None).await;
    assert_eq!(list.status, 200);
    assert_eq!(list.body["held"], 1);
    assert_eq!(list.body["limit"], 50);
    let other = api
        .call("alice", "GET", "/api/schedules?agent=nobody", None)
        .await;
    assert_eq!(other.body["held"], 0);

    // another person: 404 for every method, an empty list
    for (method, path) in [
        ("GET", format!("/api/schedules/{id}")),
        ("DELETE", format!("/api/schedules/{id}")),
    ] {
        let r = api.call("bob", method, &path, None).await;
        assert_eq!(r.status, 404, "{method}");
    }
    assert_eq!(
        api.call("bob", "GET", "/api/schedules", None).await.body["held"],
        0
    );

    let gone = api
        .call("alice", "DELETE", &format!("/api/schedules/{id}"), None)
        .await;
    assert_eq!(gone.status, 200);
    assert_eq!(
        api.call("alice", "GET", &format!("/api/schedules/{id}"), None)
            .await
            .status,
        404
    );
}

#[tokio::test]
async fn every_refusal_is_a_422_with_a_code_and_the_field() {
    let api = start().await;
    let mut cases: Vec<(Value, &str, &str)> = Vec::new();
    let with = |f: &dyn Fn(&mut Value)| {
        let mut v = daily("coder");
        f(&mut v);
        v
    };
    cases.push((
        with(&|v| v["agent"] = json!("nobody")),
        "unknown_agent",
        "agent",
    ));
    cases.push((
        with(&|v| v["prompt"] = json!("  ")),
        "empty_prompt",
        "prompt",
    ));
    // the agent's card lists no schedules/v1: asking for the agent's own is refused, not quietly kept
    cases.push((
        with(&|v| v["source"] = json!("agent")),
        "agent_schedules_not_offered",
        "source",
    ));
    cases.push((
        with(&|v| v["timetable"]["cron"] = json!("* * * *")),
        "bad_cron",
        "timetable.cron",
    ));
    cases.push((
        with(&|v| v["timetable"]["cron"] = json!("0 0 30 2 *")),
        "never_fires",
        "timetable.cron",
    ));
    cases.push((
        with(&|v| v["timetable"]["zone"] = json!("Mars/Base")),
        "bad_zone",
        "timetable.zone",
    ));
    cases.push((
        with(&|v| v["timetable"] = json!({"kind": "at", "at": "2020-01-01T00:00:00Z"})),
        "at_in_past",
        "timetable.at",
    ));
    for (body, code, at) in cases {
        let r = api
            .call("alice", "POST", "/api/schedules", Some(&body))
            .await;
        assert_eq!(r.status, 422, "{code}: {}", r.body);
        assert_eq!(r.code(), Some(code));
        assert_eq!(r.body["at"], at, "{code}");
        assert!(
            !r.body.to_string().contains("summarise"),
            "no word of the prompt"
        );
    }
    // a body that is not the contract's is a 400
    let bad = api
        .call(
            "alice",
            "POST",
            "/api/schedules",
            Some(&json!({"agent": "coder"})),
        )
        .await;
    assert_eq!(bad.status, 400);
    let both = with(&|v| v["timetable"] = json!({"kind": "at", "cron": "* * * * *"}));
    assert_eq!(
        api.call("alice", "POST", "/api/schedules", Some(&both))
            .await
            .status,
        400
    );
    assert_eq!(
        api.call("alice", "GET", "/api/schedules/nope", None)
            .await
            .status,
        400
    );
    // nothing was made
    assert_eq!(
        api.call("alice", "GET", "/api/schedules", None).await.body["held"],
        0
    );
}

#[tokio::test]
async fn the_fifty_first_schedule_is_a_409() {
    let api = start().await;
    for _ in 0..50 {
        let r = api
            .call("alice", "POST", "/api/schedules", Some(&daily("coder")))
            .await;
        assert_eq!(r.status, 200);
    }
    let r = api
        .call("alice", "POST", "/api/schedules", Some(&daily("coder")))
        .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.code(), Some("too_many_schedules"));
}

#[tokio::test]
async fn an_unsigned_in_caller_is_refused_before_anything() {
    let api = start().await;
    let r = api.call("nobody", "GET", "/api/schedules", None).await;
    assert_eq!(r.status, 401);
}
