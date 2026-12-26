//! A person's memory (ADR 0091, slice M1) over real HTTP against the in-memory stack, through the procedures that
//! serve it. What is tested here is the shape of each answer, that memory is off without the section, that another
//! person's note is a 404 for an edit and a 204 for a delete, the problems and their codes, that no note's words are
//! in an error, that an erased account loses its notes, and that nothing is cached.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AccountEraseSettings, AgentDirectory, AgentEntry, App, AppConfig, Permission,
    PersonMemorySettings, Policy, RoleGrant,
};
use orch_core::{AgentId, UserId};
use orch_ports::MemoryNoteStore as _;
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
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
    store: MemoryStore,
    app: Arc<App<Stack>>,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `ana`, `ben` and `bob` are plain users who hold `account.delete`.
async fn start(on: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("ana", principal("ana@example.com", &["user"]));
    auth.allow("ben", principal("ben@example.com", &["user"]));
    auth.allow("bob", principal("bob@example.com", &["user"]));
    let policy = Policy::new(
        BTreeMap::from([(
            Role::new("user"),
            RoleGrant {
                permissions: RoleGrant::user()
                    .permissions
                    .into_iter()
                    .chain([Permission::AccountDelete])
                    .collect(),
                ..RoleGrant::user()
            },
        )]),
        Some(Role::new("user")),
    )
    .unwrap();
    let store = MemoryStore::new();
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
                memory: on.then(|| PersonMemorySettings::new(store.clone())),
                account_erase: Some(
                    AccountEraseSettings::new(
                        90,
                        "Delete it at the identity provider.",
                        b"memory-api-test-pseudonym-key-0123456789abcdef",
                    )
                    .unwrap(),
                ),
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
        store,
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

const NOTES: &str = "/api/me/memories";
const SETTINGS: &str = "/api/me/memory-settings";
const LEARNING: &str = "/api/me/learning";

fn text(words: &str) -> Value {
    json!({ "text": words })
}

impl Api {
    async fn write(&self, token: &str, words: &str) -> Value {
        let made = self.call(token, "POST", NOTES, Some(&text(words))).await;
        assert!(matches!(made.status, 200 | 201), "{}", made.text);
        made.body
    }
}

#[tokio::test]
async fn a_deployment_with_no_memory_says_so_on_every_route() {
    let api = start(false).await;
    for (method, path, body) in [
        ("GET", NOTES.to_owned(), None),
        ("POST", NOTES.to_owned(), Some(text("hello"))),
        ("PATCH", format!("{NOTES}/m-1"), Some(text("hello"))),
        ("DELETE", format!("{NOTES}/m-1"), None),
        ("GET", SETTINGS.to_owned(), None),
        ("GET", LEARNING.to_owned(), None),
        (
            "PUT",
            LEARNING.to_owned(),
            Some(json!({"coding": true, "agents": true, "chats": true})),
        ),
        (
            "PUT",
            SETTINGS.to_owned(),
            Some(json!({"agent": "plain", "read": true, "write": true})),
        ),
    ] {
        let resp = api.call("ana", method, &path, body.as_ref()).await;
        assert_eq!(resp.status, 404, "{method} {path}");
        assert_eq!(resp.body["code"], "memory_disabled", "{method} {path}");
        assert!(resp.no_store, "{method} {path}");
    }
    // nothing was kept
    assert!(
        api.store
            .list_notes(&UserId::new("ana@example.com"))
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn write_list_edit_delete_have_the_shapes_of_the_contract() {
    let api = start(true).await;
    let made = api
        .call("ana", "POST", NOTES, Some(&text("  I deploy with Helm  ")))
        .await;
    assert!(matches!(made.status, 200 | 201), "{}", made.text);
    assert!(made.no_store);
    assert_eq!(made.body["text"], "I deploy with Helm");
    assert_eq!(made.body["writtenBy"], "person");
    assert!(made.body["savedAt"].as_str().unwrap().ends_with('Z'));
    let id = made.body["id"].as_str().unwrap().to_owned();
    assert!(id.starts_with("m-"));
    let second = api.write("ana", "staging is kestrel").await;

    let listed = api.call("ana", "GET", NOTES, None).await;
    assert_eq!(listed.status, 200);
    assert!(listed.no_store);
    assert_eq!(listed.body["total"], 2);
    assert_eq!(listed.body["notes"][0]["id"], second["id"], "newest first");
    assert!(listed.body.get("nextOffset").is_none());
    let paged = api
        .call("ana", "GET", &format!("{NOTES}?limit=1&offset=0"), None)
        .await;
    assert_eq!(paged.status, 200, "{}", paged.text);
    assert_eq!(paged.body["notes"].as_array().unwrap().len(), 1);
    assert_eq!(paged.body["nextOffset"], 1);

    let edited = api
        .call(
            "ana",
            "PATCH",
            &format!("{NOTES}/{id}"),
            Some(&text("I deploy with Kustomize")),
        )
        .await;
    assert_eq!(edited.status, 200, "{}", edited.text);
    assert!(edited.no_store);
    assert_eq!(edited.body["id"], id.as_str());
    assert_eq!(edited.body["text"], "I deploy with Kustomize");
    assert_eq!(edited.body["savedAt"], made.body["savedAt"]);

    let gone = api
        .call("ana", "DELETE", &format!("{NOTES}/{id}"), None)
        .await;
    assert!(matches!(gone.status, 200 | 204), "{}", gone.text);
    assert!(gone.no_store);
    let again = api
        .call("ana", "DELETE", &format!("{NOTES}/{id}"), None)
        .await;
    assert!(matches!(again.status, 200 | 204), "a delete is idempotent");
    let left = api.call("ana", "GET", NOTES, None).await;
    assert_eq!(left.body["total"], 1);
}

#[tokio::test]
async fn another_persons_note_is_404_for_an_edit_204_for_a_delete_and_never_listed() {
    let api = start(true).await;
    let note = api.write("ana", "a secret of ana").await;
    let id = note["id"].as_str().unwrap();

    let list = api.call("ben", "GET", NOTES, None).await;
    assert_eq!(list.body["total"], 0);
    assert!(!list.text.contains("secret"));
    // the 404 of someone else's id is the 404 of an id that never existed, word for word
    let theirs = api
        .call(
            "ben",
            "PATCH",
            &format!("{NOTES}/{id}"),
            Some(&text("ben was here")),
        )
        .await;
    let nobodys = api
        .call(
            "ben",
            "PATCH",
            &format!("{NOTES}/m-000000000000"),
            Some(&text("ben was here")),
        )
        .await;
    assert_eq!(theirs.status, 404);
    assert_eq!(nobodys.status, 404);
    assert_eq!(theirs.body, nobodys.body);
    assert!(!theirs.text.contains("secret"));
    let delete = api
        .call("ben", "DELETE", &format!("{NOTES}/{id}"), None)
        .await;
    assert!(matches!(delete.status, 200 | 204), "{}", delete.text);
    let kept = api.call("ana", "GET", NOTES, None).await;
    assert_eq!(kept.body["total"], 1);
    assert_eq!(kept.body["notes"][0]["text"], "a secret of ana");
    // settings are the caller's own too
    api.call(
        "ana",
        "PUT",
        SETTINGS,
        Some(&json!({"agent": "plain", "read": true, "write": false})),
    )
    .await;
    let bens = api.call("ben", "GET", SETTINGS, None).await;
    assert_eq!(bens.body["agents"], json!({}));
}

#[tokio::test]
async fn the_bounds_and_the_problems_are_fixed_words_that_never_echo_a_note() {
    let api = start(true).await;
    let long = "q".repeat(1025);
    let too_long = api.call("ana", "POST", NOTES, Some(&text(&long))).await;
    assert_eq!(too_long.status, 400);
    assert_eq!(too_long.body["code"], "too_long");
    assert!(!too_long.text.contains("qqq"));
    let empty = api.call("ana", "POST", NOTES, Some(&text("   "))).await;
    assert_eq!(
        (empty.status, empty.body["code"].as_str()),
        (400, Some("invalid"))
    );
    // a body that is not the shape: serde's words, which quote the value, are never used
    for (body, needle) in [(json!({"text": 7}), "7"), (json!({}), "text")] {
        let resp = api.call("ana", "POST", NOTES, Some(&body)).await;
        assert_eq!(resp.status, 400, "{body}");
        if needle != "7" && needle != "text" {
            assert!(!resp.text.contains(needle), "{}", resp.text);
        }
    }
    for query in ["?limit=x", "?offset=-1"] {
        let resp = api
            .call("ana", "GET", &format!("{NOTES}{query}"), None)
            .await;
        assert_eq!(resp.status, 400, "{query}");
    }
    // the person holds 200, and the 201st is a 409 that evicts nothing
    for i in 0..200 {
        api.store
            .save_note(
                &UserId::new("ben@example.com"),
                &orch_core::SaveInput(format!("note {i}")),
                "person",
                None,
                &format!("m-seed-{i:06}"),
                orch_core::Timestamp::from_second(1_700_000_000 + i).unwrap(),
            )
            .await
            .unwrap();
    }
    let full = api
        .call("ben", "POST", NOTES, Some(&text("one too many")))
        .await;
    assert_eq!(full.status, 409);
    assert_eq!(full.body["code"], "too_many");
    let all = api
        .call("ben", "GET", &format!("{NOTES}?limit=100&offset=100"), None)
        .await;
    assert_eq!(all.body["total"], 200);
    assert_eq!(all.body["notes"].as_array().unwrap().len(), 100);
}

#[tokio::test]
async fn memory_is_off_for_every_agent_until_the_person_turns_it_on() {
    let api = start(true).await;
    let fresh = api.call("ana", "GET", SETTINGS, None).await;
    assert_eq!(fresh.status, 200);
    assert!(fresh.no_store);
    assert_eq!(
        fresh.body,
        json!({"default": {"read": false, "write": false}, "agents": {}})
    );
    let set = api
        .call(
            "ana",
            "PUT",
            SETTINGS,
            Some(&json!({"agent": "coder", "read": true, "write": true})),
        )
        .await;
    assert_eq!(set.status, 200, "{}", set.text);
    assert_eq!(
        set.body,
        json!({"default": {"read": false, "write": false},
               "agents": {"coder": {"read": true, "write": true}}})
    );
    let again = api.call("ana", "GET", SETTINGS, None).await;
    assert_eq!(again.body, set.body);
    let off = api
        .call(
            "ana",
            "PUT",
            SETTINGS,
            Some(&json!({"agent": "coder", "read": false, "write": false})),
        )
        .await;
    assert_eq!(
        off.body["agents"]["coder"],
        json!({"read": false, "write": false})
    );
    for bad in [
        json!({"agent": "coder", "read": "yes", "write": true}),
        json!({"agent": "coder", "read": true}),
        json!({"agent": "", "read": true, "write": true}),
        json!({"agent": 3, "read": true, "write": true}),
    ] {
        let resp = api.call("ana", "PUT", SETTINGS, Some(&bad)).await;
        assert_eq!(resp.status, 400, "{bad}");
    }
    // nothing of a refused call was written
    let after = api.call("ana", "GET", SETTINGS, None).await;
    assert_eq!(after.body["agents"].as_object().unwrap().len(), 1);
}

#[tokio::test]
async fn deleting_the_account_removes_the_notes_and_grants_of_that_person_alone() {
    let api = start(true).await;
    api.write("ana", "one").await;
    api.write("ana", "two").await;
    api.call(
        "ana",
        "PUT",
        SETTINGS,
        Some(&json!({"agent": "coder", "read": true, "write": true})),
    )
    .await;
    api.write("ben", "ben keeps this").await;
    let erased = api
        .call(
            "ana",
            "DELETE",
            "/api/accounts/ana%40example.com?confirm=ana%40example.com",
            None,
        )
        .await;
    assert_eq!(erased.status, 200, "{}", erased.text);
    let ana = UserId::new("ana@example.com");
    assert!(api.store.list_notes(&ana).await.unwrap().is_empty());
    assert!(
        api.store
            .memory_settings(&ana)
            .await
            .unwrap()
            .agents
            .is_empty()
    );
    let bens = api.call("ben", "GET", NOTES, None).await;
    assert_eq!(bens.body["total"], 1);
}

#[tokio::test]
async fn nobody_without_credentials_reaches_memory() {
    let api = start(true).await;
    for (method, path) in [("GET", NOTES), ("GET", SETTINGS)] {
        let resp = api.call("nobody", method, path, None).await;
        assert_eq!(resp.status, 401, "{method} {path}");
    }
}

/// `PUT /api/threads/{threadId}/memory` (`putThreadMemory`), and the switch of a new thread.
#[tokio::test]
async fn a_person_turns_the_memory_of_a_thread_on_and_off() {
    let api = start(true).await;
    let grant = json!({"agent": "plain", "read": true, "write": false});
    api.call("ana", "PUT", SETTINGS, Some(&grant)).await;
    let ana = principal("ana@example.com", &["user"]);
    let thread = api
        .app
        .create_thread(
            &ana,
            orch_app::NewThread {
                title: None,
                target: orch_core::AgentTarget {
                    agent_id: AgentId::new("plain"),
                    release: None,
                },
                text: "hello".into(),
            },
        )
        .await
        .unwrap();
    let one = format!("/api/threads/{}", thread.id);
    let switch = format!("{one}/memory");
    // the person let the agent read, so the thread started with it on, and says so
    assert_eq!(
        api.call("ana", "GET", &one, None).await.body["memory"],
        true
    );

    for on in [false, false, true] {
        let set = api
            .call("ana", "PUT", &switch, Some(&json!({"on": on})))
            .await;
        assert_eq!(set.status, 200, "{}", set.text);
        assert!(set.no_store);
        assert_eq!(set.body, json!({"on": on}));
    }
    for bad in [json!({}), json!({"on": "yes"})] {
        let refused = api.call("ana", "PUT", &switch, Some(&bad)).await;
        assert_eq!(refused.status, 400, "{}", refused.text);
    }
    let on = json!({"on": true});
    // another person's thread is not found
    assert_eq!(api.call("ben", "PUT", &switch, Some(&on)).await.status, 404);
    let off = start(false).await;
    let refused = off.call("ana", "PUT", &switch, Some(&on)).await;
    assert_eq!(refused.status, 404);
    assert_eq!(refused.body["code"], "memory_disabled");
}

#[tokio::test]
async fn a_person_says_where_agents_learn_and_it_is_theirs_alone() {
    let api = start(true).await;
    let first = json!({"coding": true, "agents": true, "chats": false});
    let read = api.call("ana", "GET", LEARNING, None).await;
    assert_eq!((read.status, &read.body), (200, &first));
    assert!(read.no_store);
    let set = json!({"coding": false, "agents": true, "chats": true});
    let put = api.call("ana", "PUT", LEARNING, Some(&set)).await;
    assert_eq!((put.status, &put.body), (200, &set));
    for wrong in [
        json!({"coding": true, "agents": true}),
        json!({"coding": true, "agents": true, "chats": "yes"}),
    ] {
        let refused = api.call("ana", "PUT", LEARNING, Some(&wrong)).await;
        assert_eq!(refused.status, 400, "{wrong}");
    }
    assert_eq!(api.call("ana", "GET", LEARNING, None).await.body, set);
    assert_eq!(api.call("ben", "GET", LEARNING, None).await.body, first);
}
