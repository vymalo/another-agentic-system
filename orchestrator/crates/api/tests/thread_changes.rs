//! What changed in a person's threads, over the client API (`listThreadChanges`) and real HTTP against the in-memory
//! stack: a first call and an unusable cursor are a reset, a quiet catch-up is small, a change and a removal are told
//! to their owner alone, and a person who may not read threads is refused.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, AgentEntry, App, AppConfig, Permission, Policy, RoleGrant};
use orch_core::{AgentId, UserId};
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
    body: Value,
    text: String,
}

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
        let bytes = resp.bytes().await.unwrap();
        Resp {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }
}

impl Api {
    /// A new chat of `who`'s with `agent`: its id.
    async fn chat(&self, who: &str, agent: &str) -> String {
        let path = format!("/api/agents/{agent}/main-thread");
        let made = self.call(who, "POST", &path, None).await;
        assert!(matches!(made.status, 200 | 201), "{}", made.text);
        made.body["id"].as_str().unwrap().to_owned()
    }

    async fn changes(&self, who: &str, query: &str) -> Resp {
        let path = format!("/api/thread-changes{query}");
        let page = self.call(who, "GET", &path, None).await;
        assert_eq!(page.status, 200, "{}", page.text);
        page
    }
}

fn cursor(page: &Resp) -> &str {
    page.body["cursor"].as_str().unwrap()
}

#[tokio::test]
async fn a_client_catches_up_with_what_changed_and_what_went() {
    let api = start().await;
    let kept = api.chat("ana", "coder").await;
    let gone = api.chat("ana", "writer").await;

    let first = api.changes("ana", "").await;
    assert_eq!(first.body["reset"], json!(true));
    assert_eq!(first.body["changed"], json!([]));

    let quiet = api
        .changes("ana", &format!("?cursor={}", cursor(&first)))
        .await;
    assert_eq!(quiet.body["reset"], json!(false));
    assert_eq!(quiet.body["changed"], json!([]));
    assert_eq!(quiet.body["removed"], json!([]));
    assert_eq!(quiet.body["more"], json!(false));
    assert!(quiet.text.len() < 1024, "{}", quiet.text);

    api.chat("bob", "coder").await;
    let title = json!({"title": "Plans"});
    let path = format!("/api/threads/{kept}");
    let renamed = api.call("ana", "PATCH", &path, Some(&title)).await;
    assert_eq!(renamed.status, 200, "{}", renamed.text);
    let path = format!("/api/threads/{gone}");
    let deleted = api.call("ana", "DELETE", &path, None).await;
    assert!(matches!(deleted.status, 200 | 204), "{}", deleted.text);

    let page = api
        .changes("ana", &format!("?cursor={}", cursor(&quiet)))
        .await;
    // each as the list gives it
    let list = api.call("ana", "GET", "/api/threads", None).await;
    assert_eq!(page.body["changed"], list.body, "{}", page.text);
    assert_eq!(page.body["changed"][0]["title"], json!("Plans"));
    assert_eq!(page.body["removed"], json!([gone]));

    // in pages of one
    let one = api
        .changes("ana", &format!("?limit=1&cursor={}", cursor(&quiet)))
        .await;
    assert_eq!(one.body["more"], json!(true));
    let two = api
        .changes("ana", &format!("?limit=1&cursor={}", cursor(&one)))
        .await;
    assert_eq!(two.body["more"], json!(false));
    assert_eq!(two.body["removed"], json!([gone]));
}

#[tokio::test]
async fn a_text_that_is_no_cursor_is_a_reset_and_a_bad_limit_is_refused() {
    let api = start().await;
    for text in ["nonsense", "1.elsewhere.1.1798000000", ""] {
        let page = api.changes("ana", &format!("?cursor={text}")).await;
        assert_eq!(page.body["reset"], json!(true), "{text}: {}", page.text);
    }
    for bad in ["limit=0", "limit=101", "branches=no"] {
        let path = format!("/api/thread-changes?{bad}");
        let refused = api.call("ana", "GET", &path, None).await;
        assert_eq!(refused.status, 400, "{bad}: {}", refused.text);
    }
}

#[tokio::test]
async fn a_person_who_may_not_read_threads_is_told_nothing() {
    let api = start().await;
    let refused = api.call("eve", "GET", "/api/thread-changes", None).await;
    assert!(
        matches!(refused.status, 403 | 404),
        "{} {}",
        refused.status,
        refused.text
    );
}
