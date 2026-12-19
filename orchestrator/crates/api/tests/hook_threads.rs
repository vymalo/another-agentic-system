//! The hook threads over the client API (`listHookThreads`; ADR 0136) over real HTTP against the in-memory stack: the
//! runs GitHub App webhooks started for a person are listed, newest first and in pages, for that person alone; they
//! are no row of `GET /api/threads` and are read with `GET /api/threads/{id}`; a person who may not read threads is
//! refused, and a bad `limit` or `before` is a 400.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, AgentEntry, App, AppConfig, Inbound, NewThread, Permission, Policy, RoleGrant,
};
use orch_core::{AgentId, AgentTarget, HookEvent, HookOrigin, ThreadId, UserId};
use orch_ports::AgentEndpoint;
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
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
    app: Arc<App<Stack>>,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `ana` and `bob` read threads; `eve` holds no permission to read one.
async fn start() -> Api {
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
    let agent = |id: &str| AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new(id),
            format!("https://{id}.example.com/.well-known/agent-card.json"),
            None,
        ),
        name: id.to_owned(),
    };
    let directory = AgentDirectory::new(vec![agent("coder"), agent("writer")]);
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

impl Api {
    /// A thread an App delivery started for `who`: made as the inbox worker makes it, with its origin.
    async fn hook(&self, who: &str, n: u128, event: HookEvent, number: Option<i64>) -> ThreadId {
        let id = ThreadId(uuid::Uuid::from_u128(n));
        self.app
            .create_thread_as(
                &UserId::new(who),
                id,
                NewThread {
                    title: Some(format!("acme/site#{n}")),
                    target: AgentTarget {
                        agent_id: AgentId::new("coder"),
                        release: None,
                    },
                    text: "GitHub: an issue in acme/site".to_owned(),
                },
                Inbound {
                    hook: Some(HookOrigin {
                        repository: "acme/site".to_owned(),
                        number,
                        event,
                    }),
                    ..Inbound::default()
                },
            )
            .await
            .unwrap();
        id
    }
}

fn ids(resp: &Resp) -> Vec<String> {
    resp.body
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn the_list_holds_the_persons_hook_threads_and_the_normal_list_holds_none() {
    let api = start().await;
    let issue = api
        .hook("ana@example.com", 1, HookEvent::Issue, Some(7))
        .await;
    let comment = api
        .hook("ana@example.com", 2, HookEvent::Comment, Some(7))
        .await;
    api.hook("bob@example.com", 3, HookEvent::PullRequest, None)
        .await;
    // an ordinary chat of ana's
    let chat = api
        .call("ana", "POST", "/api/agents/coder/main-thread", None)
        .await;
    assert!(matches!(chat.status, 200 | 201), "{}", chat.text);

    let hooks = api.call("ana", "GET", "/api/hook-threads", None).await;
    assert_eq!(hooks.status, 200, "{}", hooks.text);
    let mut got = ids(&hooks);
    got.sort();
    let mut want = vec![issue.to_string(), comment.to_string()];
    want.sort();
    assert_eq!(got, want, "{}", hooks.text);
    let first = &hooks.body[0];
    assert_eq!(first["hook"]["repository"], json!("acme/site"));
    assert_eq!(first["owner"], json!("ana@example.com"));
    assert!(first.get("main").is_none());
    let kinds: std::collections::BTreeSet<String> = hooks
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["hook"]["event"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        kinds,
        ["comment", "issue"]
            .map(str::to_owned)
            .into_iter()
            .collect()
    );

    // the normal list has the chat and no hook thread
    let list = api.call("ana", "GET", "/api/threads", None).await;
    assert_eq!(list.body.as_array().unwrap().len(), 1, "{}", list.text);
    assert!(list.body[0].get("hook").is_none());
    // a hook thread is read as any thread, by its owner alone
    let read = api
        .call("ana", "GET", &format!("/api/threads/{issue}"), None)
        .await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(read.body["hook"]["number"], json!(7));
    let foreign = api
        .call("bob", "GET", &format!("/api/threads/{issue}"), None)
        .await;
    assert_eq!(foreign.status, 404, "{}", foreign.text);
    // bob's own list is his alone
    let bobs = api.call("bob", "GET", "/api/hook-threads", None).await;
    assert_eq!(ids(&bobs).len(), 1, "{}", bobs.text);
    assert_eq!(bobs.body[0]["hook"]["event"], json!("pull_request"));
    assert!(bobs.body[0]["hook"].get("number").is_none());
}

#[tokio::test]
async fn the_list_is_paged_by_the_last_thread_of_the_page_before() {
    let api = start().await;
    for n in 1..=5 {
        api.hook(
            "ana@example.com",
            n,
            HookEvent::Issue,
            Some(i64::try_from(n).unwrap()),
        )
        .await;
    }
    let mut seen = Vec::new();
    let mut before: Option<String> = None;
    for _ in 0..3 {
        let path = match &before {
            None => "/api/hook-threads?limit=2".to_owned(),
            Some(b) => format!("/api/hook-threads?limit=2&before={b}"),
        };
        let page = api.call("ana", "GET", &path, None).await;
        assert_eq!(page.status, 200, "{}", page.text);
        let page_ids = ids(&page);
        assert!(page_ids.len() <= 2);
        before = page_ids.last().cloned();
        seen.extend(page_ids);
    }
    assert_eq!(seen.len(), 5, "{seen:?}");
    assert_eq!(
        seen.iter().collect::<std::collections::BTreeSet<_>>().len(),
        5,
        "no thread twice: {seen:?}"
    );
    // an unknown cursor is an empty page, a bad one is a 400
    let none = api
        .call(
            "ana",
            "GET",
            "/api/hook-threads?before=00000000-0000-0000-0000-0000000000ff",
            None,
        )
        .await;
    assert_eq!(none.status, 200, "{}", none.text);
    assert!(ids(&none).is_empty());
    for bad in ["limit=0", "limit=101", "before=nope"] {
        let r = api
            .call("ana", "GET", &format!("/api/hook-threads?{bad}"), None)
            .await;
        assert_eq!(r.status, 400, "{bad}: {}", r.text);
    }
}

#[tokio::test]
async fn a_person_who_may_not_read_threads_is_refused() {
    let api = start().await;
    let refused = api.call("eve", "GET", "/api/hook-threads", None).await;
    assert!(
        matches!(refused.status, 403 | 404),
        "{} {}",
        refused.status,
        refused.text
    );
    let anonymous = api
        .call("nobody-has-this-token", "GET", "/api/hook-threads", None)
        .await;
    assert_eq!(anonymous.status, 401, "{}", anonymous.text);
}
