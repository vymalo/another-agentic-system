//! What agents learned (`docs/api/memory-v1/lessons.md`) over real HTTP against scripted agents, through the
//! procedures that serve it: one list of several agents, whose threads are named, who is refused, and that an agent
//! that did not answer is never taken for an empty one.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, AgentEntry, ApiKeySettings, App, AppConfig, Permission, PersonMemorySettings,
    Policy, Projects, RoleGrant,
};
use orch_core::{
    AgentId, AgentSource, AgentTarget, ProjectId, ProjectPersonId, ProjectReaders, ProjectRole,
    ProjectThreads, ThreadId, ThreadState, Timestamp, UserId,
};
use orch_ports::memory::{
    Call, MemoryApiKeys, MemoryAuth, MemoryProjectStore, MemoryStore, MemoryWakeup, ScriptedAgent,
    SeqIds,
};
use orch_ports::{
    AgentAudience, AgentEndpoint, Commit, FixedRegistry, Lesson, LessonPlace, LessonSource,
    LessonTier, NewThreadRecord, NoModel, PortSet, Principal, RegistryEntry, Role, SystemClock,
    ThreadStore as _,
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

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    store: MemoryStore,
    agents: ScriptedAgent,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `one` and `two` are for everybody; `hidden` is for administrators, and nobody here is one.
async fn start(on: bool) -> Api {
    let auth = MemoryAuth::new();
    for who in ["ana", "ben", "eve"] {
        auth.allow(
            who,
            Principal {
                roles: [Role::new("user")].into_iter().collect(),
                ..Principal::of(UserId::new(who))
            },
        );
    }
    let mut user = RoleGrant::user();
    user.permissions.extend([Permission::ApiKeyCreate]);
    let policy = Policy::new(
        BTreeMap::from([(Role::new("user"), user)]),
        Some(Role::new("user")),
    )
    .unwrap();
    let endpoint = |id: &str| {
        AgentEndpoint::a2a(
            AgentId::new(id),
            format!("https://{id}.example.com/.well-known/agent-card.json"),
            None,
        )
    };
    let entry = |id: &str, audience| RegistryEntry {
        endpoint: endpoint(id),
        name: id.to_uppercase(),
        tags: Vec::new(),
        origin: AgentSource::Static,
        audience,
    };
    let registry = FixedRegistry::new([
        entry("one", AgentAudience::Static),
        entry("two", AgentAudience::Static),
        entry("plain", AgentAudience::Static),
        entry("hidden", AgentAudience::AdminsOnly),
    ]);
    let directory = AgentDirectory::new(vec![AgentEntry {
        endpoint: endpoint("one"),
        name: "ONE".to_owned(),
    }]);
    let (store, agents) = (MemoryStore::new(), ScriptedAgent::new());
    for agent in ["one", "two", "hidden"] {
        agents.keep_lessons(agent);
    }
    let app: Arc<App<Stack>> = Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: store.clone(),
                wakeup: MemoryWakeup::new(),
                agents: agents.clone(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: NoModel,
                auth,
                registry,
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig {
                policy,
                memory: on.then(|| PersonMemorySettings::new(store.clone())),
                projects: Some(Projects::new(MemoryProjectStore::new())),
                api_keys: Some(ApiKeySettings::new(MemoryApiKeys::new())),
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
        agents,
        server,
    }
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + second).unwrap()
}

/// A lesson last changed at `second`, learned in the agent's `contexts`.
fn lesson(id: &str, second: i64, contexts: &[&str]) -> Lesson {
    Lesson {
        id: id.to_owned(),
        tier: LessonTier::Local,
        root_cause: format!("cause of {id}"),
        remedy: "do it later".to_owned(),
        rationale: "it failed twice".to_owned(),
        sources: contexts
            .iter()
            .map(|context| LessonSource {
                context: (*context).to_owned(),
                at: at(second),
            })
            .collect(),
        conversations: u32::try_from(contexts.len()).unwrap(),
        created: at(0),
        updated: at(second),
        can_forget: true,
    }
}

impl Api {
    async fn call(&self, who: &str, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let url = format!("{}{path}", self.base);
        let mut request = self.client.request(method.parse().unwrap(), url);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.bearer_auth(who).send().await.unwrap();
        let status = response.status().as_u16();
        let cache = response.headers()["cache-control"].to_str().unwrap();
        assert!(cache.contains("no-store"), "{method} {path}: {cache}");
        let bytes = response.bytes().await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn ok(&self, who: &str, method: &str, path: &str) -> Value {
        let (status, body) = self.call(who, method, path, None).await;
        assert_eq!(status, 200, "{method} {path}: {body}");
        body
    }

    async fn refused(&self, who: &str, method: &str, path: &str) -> (u16, String) {
        let (status, body) = self.call(who, method, path, None).await;
        (status, body["code"].as_str().unwrap_or_default().to_owned())
    }

    /// A thread of `owner` whose agent `one` calls it `context`.
    async fn thread(&self, n: u128, owner: &UserId, context: &str) -> String {
        let id = ThreadId(uuid::Uuid::from_u128(n));
        let thread = NewThreadRecord {
            id,
            owner: owner.clone(),
            title: "t".to_owned(),
            description: None,
            target: AgentTarget {
                agent_id: AgentId::new("one"),
                release: None,
            },
            context_id: Some(context.to_owned()),
            rail_parent: None,
            child_of: None,
            now: at(0),
            temporary: false,
            main: false,
            hook: None,
        };
        let first = Commit {
            new_state: ThreadState::Working,
            job: None,
            events: Vec::new(),
            outbox: Vec::new(),
            binding: None,
            now: at(0),
            lease: None,
            watches: Vec::new(),
            timers: Vec::new(),
            inbox: None,
            finishes_outbox: None,
            title: None,
            description: None,
            sharing: None,
            skip_unsent_delegates: false,
        };
        self.store.create_thread(thread, first).await.unwrap();
        id.to_string()
    }

    /// A project of ana's that ben is a member of.
    async fn project(&self) -> ProjectId {
        let body = json!({"name": "Class", "myName": "Ana"});
        let (_, made) = self.call("ana", "POST", "/api/projects", Some(body)).await;
        made["id"].as_str().unwrap().parse().map(ProjectId).unwrap()
    }
}

fn ids(page: &Value) -> Vec<&str> {
    let lessons = page["lessons"].as_array().unwrap();
    lessons.iter().map(|l| l["id"].as_str().unwrap()).collect()
}

const MINE: &str = "/api/me/lessons?place=person";
const PLACES: &str = "/api/me/lesson-places";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_the_section_and_for_an_api_key_there_are_none() {
    let calls = [
        ("GET", PLACES),
        ("GET", MINE),
        ("DELETE", "/api/me/lessons/a?place=person"),
        ("DELETE", MINE),
    ];
    let off = start(false).await;
    for (method, path) in calls {
        let refused = off.refused("ana", method, path).await;
        assert_eq!(refused, (404, "memory_disabled".to_owned()), "{path}");
    }
    let api = start(true).await;
    let body = json!({"name": "CI", "scopes": ["thread.read", "thread.write"], "expiresInDays": 7});
    let (_, made) = api
        .call("ana", "POST", "/api/me/api-keys", Some(body))
        .await;
    let key = made["key"].as_str().unwrap();
    for (method, path) in calls {
        let refused = api.refused(key, method, path).await;
        assert_eq!(refused, (403, "forbidden".to_owned()), "{path}");
    }
    assert!(api.agents.calls().is_empty(), "no agent was asked");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_agents_of_a_person_give_one_list() {
    let api = start(true).await;
    let (ana, ben) = (UserId::new("ana"), UserId::new("ben"));
    let mine = api.thread(1, &ana, "c-ana").await;
    api.thread(2, &ben, "c-ben").await;
    let learned = |agent, who, lesson| api.agents.learned(agent, who, LessonPlace::Person, lesson);
    // the same lesson at two agents, from three conversations; one is ben's, one is nobody's
    learned("one", &ana, lesson("shared", 5, &["c-ana", "c-ben"]));
    let mut known = lesson("shared", 9, &["c-gone"]);
    known.tier = LessonTier::Shared;
    learned("two", &ana, known);
    for n in 0..4 {
        learned("one", &ana, lesson(&format!("l{n}"), n, &[]));
    }
    learned("one", &ben, lesson("bens", 1, &[]));
    api.agents
        .learned("two", &ana, LessonPlace::Own, lesson("own", 1, &[]));

    let page = api.ok("ana", "GET", MINE).await;
    assert_eq!(ids(&page), ["shared", "l3", "l2", "l1", "l0"]);
    assert_eq!(
        (&page["unanswered"], &page["complete"]),
        (&json!([]), &json!(true))
    );
    assert!(page.get("next").is_none());
    let first = &page["lessons"][0];
    assert_eq!(
        first["sources"],
        json!([{"threadId": mine, "agent": "one", "at": at(5).to_string()}]),
        "another person's thread is not named"
    );
    assert_eq!(first["conversations"], 3);
    assert_eq!(
        (&first["tier"], &first["rootCause"], &first["remedy"]),
        (
            &json!("shared"),
            &json!("cause of shared"),
            &json!("do it later")
        )
    );
    assert_eq!(first["canForget"], true);

    // the pages say each once
    let half = api.ok("ana", "GET", &format!("{MINE}&limit=3")).await;
    assert_eq!(ids(&half), ["shared", "l3", "l2"]);
    let next = half["next"].as_str().unwrap();
    let rest = api
        .ok("ana", "GET", &format!("{MINE}&limit=3&cursor={next}"))
        .await;
    assert_eq!(ids(&rest), ["l1", "l0"]);
    let found = api.ok("ana", "GET", &format!("{MINE}&search=l2")).await;
    assert_eq!(ids(&found), ["l2"]);

    let places = api.ok("ana", "GET", PLACES).await;
    assert_eq!(
        places["places"],
        json!([
            {"place": "person", "count": 5},
            {"place": "agent", "placeId": "one", "name": "ONE", "count": 0},
            {"place": "agent", "placeId": "two", "name": "TWO", "count": 1},
        ]),
        "an agent with no memory has no place"
    );
    let own = api
        .ok("ana", "GET", "/api/me/lessons?place=agent&placeId=two")
        .await;
    assert_eq!(ids(&own), ["own"]);

    // gone at both, and harmless again
    let forget = "/api/me/lessons/shared?place=person";
    for count in [1, 0] {
        let done = api.ok("ana", "DELETE", forget).await;
        assert_eq!(
            done,
            json!({"forgotten": count, "unanswered": [], "complete": true})
        );
    }
    assert_eq!(
        ids(&api.ok("ana", "GET", MINE).await),
        ["l3", "l2", "l1", "l0"]
    );
    assert_eq!(api.ok("ana", "DELETE", MINE).await["forgotten"], 4);
    assert_eq!(ids(&api.ok("ben", "GET", MINE).await), ["bens"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_that_does_not_answer_is_said() {
    let api = start(true).await;
    let ana = UserId::new("ana");
    api.agents
        .learned("one", &ana, LessonPlace::Person, lesson("a", 1, &[]));
    api.agents
        .learned("two", &ana, LessonPlace::Person, lesson("b", 2, &[]));
    api.agents.set_card_down("two", true);
    let page = api.ok("ana", "GET", MINE).await;
    assert_eq!(ids(&page), ["a"]);
    assert_eq!(
        (&page["unanswered"], &page["complete"]),
        (&json!(["two"]), &json!(false))
    );
    let places = api.ok("ana", "GET", PLACES).await;
    assert_eq!(places["unanswered"], json!(["two"]));
    let done = api
        .ok("ana", "DELETE", "/api/me/lessons/b?place=person")
        .await;
    assert_eq!(
        done,
        json!({"forgotten": 0, "unanswered": ["two"], "complete": false})
    );
    // back again, the same call finishes it
    api.agents.set_card_down("two", false);
    let done = api
        .ok("ana", "DELETE", "/api/me/lessons/b?place=person")
        .await;
    assert_eq!(
        done,
        json!({"forgotten": 1, "unanswered": [], "complete": true})
    );
    // one the person may not use is never asked for their own place, down or not
    api.agents.set_card_down("hidden", true);
    assert_eq!(api.ok("ana", "GET", MINE).await["complete"], true);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_project_has_one_memory_for_its_people() {
    let api = start(true).await;
    let ana = UserId::new("ana");
    let project = api.project().await;
    let me = {
        let (_, seen) = api
            .call("ana", "GET", &format!("/api/projects/{project}"), None)
            .await;
        seen["me"]
            .as_str()
            .unwrap()
            .parse()
            .map(ProjectPersonId)
            .unwrap()
    };
    let owner = |readers| ProjectThreads::of(project, me, readers).owner();
    let chat = api
        .thread(1, &owner(ProjectReaders::Everyone), "c-all")
        .await;
    let own = api.thread(2, &owner(ProjectReaders::OnlyMe), "c-me").await;
    let place = LessonPlace::Project(project);
    api.agents
        .learned("one", &ana, place, lesson("a", 1, &["c-all", "c-me"]));
    // an agent the person may not use keeps what it learned there
    api.agents
        .learned("hidden", &ana, place, lesson("b", 2, &[]));
    let mut kept = lesson("kept", 3, &[]);
    kept.can_forget = false;
    api.agents.learned("one", &ana, place, kept);

    let path = format!("/api/me/lessons?place=project&placeId={project}");
    let page = api.ok("ana", "GET", &path).await;
    assert_eq!(ids(&page), ["kept", "b", "a"]);
    assert_eq!(page["lessons"][0]["canForget"], false);
    let threads: Vec<&Value> = page["lessons"][2]["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["threadId"])
        .collect();
    assert_eq!(threads, [&json!(chat), &json!(own)]);
    let places = api.ok("ana", "GET", PLACES).await;
    assert_eq!(
        places["places"][1],
        json!({"place": "project", "placeId": project, "name": "Class", "count": 3})
    );
    // each agent was told the project and the person's role in it, and nothing of a run's memory
    let asked = api
        .agents
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Lessons { grant, .. } => grant.project,
            _ => None,
        });
    let asked: Vec<_> = asked.collect();
    assert!(!asked.is_empty());
    assert!(
        asked
            .iter()
            .all(|p| p.id == project && p.role == ProjectRole::Owner && p.memory.is_none())
    );

    // what an agent refuses is refused, and stays
    let one = |id: &str| format!("/api/me/lessons/{id}?place=project&placeId={project}");
    assert_eq!(
        api.refused("ana", "DELETE", &one("kept")).await,
        (403, "forbidden".to_owned())
    );
    assert_eq!(api.ok("ana", "DELETE", &one("b")).await["forgotten"], 1);
    // an agent the person may not use is not named, but the answer is not complete
    api.agents.set_card_down("hidden", true);
    let page = api.ok("ana", "GET", &path).await;
    assert_eq!(ids(&page), ["kept", "a"]);
    assert_eq!(
        (&page["unanswered"], &page["complete"]),
        (&json!([]), &json!(false))
    );
    // nobody else learns that the project is there
    for (method, path) in [("GET", &path), ("DELETE", &path), ("DELETE", &one("a"))] {
        assert_eq!(api.refused("eve", method, path).await.0, 404, "{path}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_place_that_is_none_is_refused_before_an_agent_is_asked() {
    let api = start(true).await;
    let long = "x".repeat(129);
    for (query, status) in [
        ("place=chat", 400),
        ("place=person&placeId=one", 400),
        ("place=agent", 400),
        ("place=agent&placeId=hidden", 404),
        ("place=agent&placeId=nobody", 404),
        ("place=project&placeId=nobody", 404),
        ("place=person&cursor=x", 400),
        ("place=person&search=", 400),
        (&format!("place=person&search={long}"), 400),
    ] {
        let path = format!("/api/me/lessons?{query}");
        assert_eq!(api.refused("ana", "GET", &path).await.0, status, "{query}");
    }
    let path = format!("/api/me/lessons/{long}?place=person");
    assert_eq!(api.refused("ana", "DELETE", &path).await.0, 404);
    assert!(api.agents.calls().is_empty(), "no agent was asked");
}
