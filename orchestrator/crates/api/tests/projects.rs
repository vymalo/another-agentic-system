//! Shared projects (ADR 0139). Without them every procedure of the contract answers 404 `projects_off` to a signed-in
//! person, no cache keeps it, and nobody else learns even that. With them: people, roles, invitations, the pledge and the
//! hand-over, and who is refused.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, AgentEntry, ApiKeySettings, App, AppConfig, KillSwitchSettings, Permission,
    Policy, Projects, RoleGrant,
};
use orch_core::{AgentId, DraftPlace, ProjectId, ProjectProposal, ThreadId, UsageMonth, UserId};
use orch_ports::memory::{
    MemoryApiKeys, MemoryAuth, MemoryPersonBlocks, MemoryProjectPayer, MemoryProjectStore,
    MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    AgentEndpoint, FixedRegistry, NoModel, PersonSpend, PortSet, Principal, ProjectPayerError,
    Role, SpendQuery, SystemClock, ThreadStore,
};
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use uuid::Uuid;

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
    app: Arc<App<Stack>>,
    base: String,
    client: orch_rpc::testing::Client,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn start(on: bool) -> Api {
    start_with(on.then(|| Projects::new(MemoryProjectStore::new()))).await
}

/// With projects, and a payer the test writes.
async fn start_paid() -> (Api, MemoryProjectPayer) {
    let payer = MemoryProjectPayer::new();
    let projects = Projects::new(MemoryProjectStore::new()).with_payer(payer.clone());
    (start_with(Some(projects)).await, payer)
}

async fn start_with(projects: Option<Projects>) -> Api {
    let auth = MemoryAuth::new();
    for who in ["ana", "ben", "cleo", "eve"] {
        auth.allow(
            who,
            Principal {
                roles: [Role::new("user")].into_iter().collect(),
                email: Some(format!("{who}@example.com")),
                ..Principal::of(UserId::new(&format!("{who}-sub")))
            },
        );
    }
    let mut user = RoleGrant::user();
    user.permissions
        .extend([Permission::ApiKeyCreate, Permission::PersonBlock]);
    let policy = Policy::new(
        BTreeMap::from([(Role::new("user"), user)]),
        Some(Role::new("user")),
    )
    .unwrap();
    let agent = |id: &str| AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new(id),
            format!("https://{id}.example.com/.well-known/agent-card.json"),
            None,
        ),
        name: id.to_owned(),
    };
    let directory = AgentDirectory::new(vec![agent("plain"), agent("finder")]);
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
                projects,
                api_keys: Some(ApiKeySettings::new(MemoryApiKeys::new())),
                kill_switch: Some(KillSwitchSettings::new(MemoryPersonBlocks::new())),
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
        app,
        base,
        client: orch_rpc::testing::Client::new(),
        server,
    }
}

/// The example calls of the contract, one for each procedure (`orch-rpc`'s `tests/project_examples.rs` checks that).
fn examples() -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/api/examples/shared-projects/calls.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

async fn call(api: &Api, example: &Value, token: Option<&str>) -> reqwest::Response {
    let method = example["method"].as_str().unwrap().parse().unwrap();
    let url = format!("{}{}", api.base, example["path"].as_str().unwrap());
    let mut request = api.client.request(method, url);
    if let Some(body) = example.get("body") {
        request = request.json(body);
    }
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    request.send().await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_procedure_is_projects_off() {
    let api = start(false).await;
    for example in examples() {
        let name = &example["procedure"];
        let response = call(&api, &example, Some("ana")).await;
        assert_eq!(response.status().as_u16(), 404, "{name}");
        let cache = response.headers()["cache-control"].to_str().unwrap();
        assert!(cache.contains("no-store"), "{name}: {cache}");
        let body: Value = serde_json::from_slice(&response.bytes().await.unwrap()).unwrap();
        assert_eq!(body["code"], "projects_off", "{name}: {body}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nobody_else_is_told_that_projects_are_off() {
    let api = start(false).await;
    for example in examples() {
        let response = call(&api, &example, None).await;
        assert_eq!(response.status().as_u16(), 401, "{}", example["procedure"]);
    }
}

/// An answer: its status and its body. A procedure answers 200, whatever its route does (`docs/api/chat-rpc.md`).
struct Answer(u16, Value);

impl Answer {
    #[track_caller]
    fn is(self, status: u16) -> Value {
        assert_eq!(self.0, status, "{}", self.1);
        self.1
    }

    #[track_caller]
    fn refused(self, status: u16, code: &str) {
        assert_eq!(
            (self.0, &self.1["code"]),
            (status, &json!(code)),
            "{}",
            self.1
        );
    }
}

impl Api {
    async fn ask(&self, who: &str, method: &str, path: &str, body: Option<Value>) -> Answer {
        let mut example = json!({"method": method, "path": path});
        if let Some(body) = body {
            example["body"] = body;
        }
        let response = call(self, &example, Some(who)).await;
        let status = response.status().as_u16();
        let cache = response.headers()["cache-control"].to_str().unwrap();
        assert!(cache.contains("no-store"), "{method} {path}: {cache}");
        let bytes = response.bytes().await.unwrap();
        Answer(
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// A project of ana's: its path, and her `personId`.
    async fn project(&self) -> (String, String) {
        let body = json!({"name": "Class 4b", "about": "Our work", "myName": "Ana"});
        let made = self
            .ask("ana", "POST", "/api/projects", Some(body))
            .await
            .is(200);
        let path = format!("/api/projects/{}", made["id"].as_str().unwrap());
        (path, made["me"].as_str().unwrap().to_owned())
    }

    /// `who` signs the pledge of the project at `path` as `person`.
    async fn pledge(&self, who: &str, path: &str, person: &str, numbers: [u64; 3]) -> Answer {
        let body = json!({"statement": statement(path, person, numbers)});
        self.ask(who, "PUT", &format!("{path}/pledge"), Some(body))
            .await
    }

    async fn invitation(&self, who: &str, path: &str, role: &str) -> Answer {
        let body = json!({"label": "for a friend", "role": role});
        self.ask(who, "POST", &format!("{path}/invitations"), Some(body))
            .await
    }

    /// `who` joins the project of ana's at `path`: their `personId`.
    async fn joins(&self, who: &str, path: &str, role: &str) -> String {
        let code = self.invitation("ana", path, role).await.is(200)["code"].clone();
        let body = json!({"code": code, "myName": who});
        let joined = self
            .ask(who, "POST", "/api/project-invitations", Some(body))
            .await;
        joined.is(200)["me"].as_str().unwrap().to_owned()
    }
}

fn head(major: u8, argument: u64) -> Vec<u8> {
    let mut v = vec![(major << 5) | 27];
    v.extend(argument.to_be_bytes());
    match argument {
        0..=23 => vec![(major << 5) | u8::try_from(argument).unwrap()],
        24..=0xff => vec![(major << 5) | 24, u8::try_from(argument).unwrap()],
        0x100..=0xffff => [vec![(major << 5) | 25], v[7..].to_vec()].concat(),
        0x1_0000..=0xffff_ffff => [vec![(major << 5) | 26], v[5..].to_vec()].concat(),
        _ => v,
    }
}

fn bstr(content: &[u8]) -> Vec<u8> {
    [head(2, content.len() as u64), content.to_vec()].concat()
}

fn text(content: &str) -> Vec<u8> {
    [head(3, content.len() as u64), content.as_bytes().to_vec()].concat()
}

/// The pledge of `person` for the project at `path`, signed now by nobody (no signature is checked here): a revision, a
/// limit a month and a limit per person.
fn statement(path: &str, person: &str, numbers: [u64; 3]) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let project = path.rsplit('/').next().unwrap();
    let mut payload = [
        head(4, 7),
        text("project-pledge/v1"),
        text(project),
        text(person),
    ]
    .concat();
    numbers.iter().for_each(|n| payload.extend(head(0, *n)));
    payload.extend(text("EUR"));
    let times = [
        head(5, 2),
        head(0, 6),
        head(0, now),
        head(0, 7),
        bstr(&[9; 8]),
    ]
    .concat();
    let protected = [head(5, 2), head(0, 4), bstr(&[7; 8]), head(0, 15), times].concat();
    let parts = [
        head(4, 4),
        bstr(&protected),
        head(5, 0),
        bstr(&payload),
        bstr(&[2; 64]),
    ];
    URL_SAFE_NO_PAD.encode(parts.concat())
}

const PLEDGE: [u64; 3] = [1, 20_000_000, 2_000_000];

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_project_is_made_and_shared() {
    let api = start(true).await;
    let (path, ana) = api.project().await;
    let made = api.ask("ana", "GET", &path, None).await.is(200);
    assert_eq!(made["role"], "owner");
    assert_eq!(made["paused"], "no_pledge");
    assert_eq!(
        (&made["ownerName"], &made["people"]),
        (&json!("Ana"), &json!(1))
    );
    api.invitation("ana", &path, "member")
        .await
        .refused(409, "project_pledge_missing");
    api.ask("ana", "GET", &format!("{path}/pledge"), None)
        .await
        .refused(404, "project_pledge_missing");

    let kept = api.pledge("ana", &path, &ana, PLEDGE).await.is(200);
    assert_eq!(kept["monthlyLimit"], "20.000000");
    assert_eq!(kept["personLimit"], "2.000000");
    assert_eq!(
        (&kept["revision"], &kept["currency"]),
        (&json!(1), &json!("EUR"))
    );
    let read = api
        .ask("ana", "GET", &format!("{path}/pledge"), None)
        .await
        .is(200);
    assert_eq!(read, kept);

    let issued = api.invitation("ana", &path, "manager").await.is(200);
    let code = issued["code"].as_str().unwrap();
    assert!(code.starts_with("pinv_") && code.len() == 48, "{code}");
    let preview = api
        .ask(
            "ben",
            "POST",
            "/api/project-invitations/preview",
            Some(json!({"code": code})),
        )
        .await
        .is(200);
    assert_eq!(
        (&preview["name"], &preview["role"]),
        (&json!("Class 4b"), &json!("manager"))
    );
    let accept = json!({"code": code, "myName": "Ben"});
    let joined = api
        .ask(
            "ben",
            "POST",
            "/api/project-invitations",
            Some(accept.clone()),
        )
        .await;
    let joined = joined.is(200);
    assert_eq!(
        (&joined["role"], &joined["people"]),
        (&json!("manager"), &json!(2))
    );
    assert!(joined.get("paused").is_none());
    // the same person again is no error; the code is good for nobody else
    let again = api
        .ask("ben", "POST", "/api/project-invitations", Some(accept))
        .await
        .is(200);
    assert_eq!(again["me"], joined["me"]);
    api.ask(
        "eve",
        "POST",
        "/api/project-invitations",
        Some(json!({"code": code, "myName": "Eve"})),
    )
    .await
    .refused(404, "project_invitation_not_found");

    let listed = api
        .ask("ana", "GET", &format!("{path}/invitations"), None)
        .await
        .is(200);
    assert_eq!(listed[0]["state"], "accepted");
    assert!(!listed.to_string().contains("Ben") && !listed.to_string().contains(code));
    let people = api
        .ask("ben", "GET", &format!("{path}/people"), None)
        .await
        .is(200);
    let names: Vec<&Value> = people
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["name"])
        .collect();
    assert_eq!(names, ["Ana", "Ben"]);
    assert!(!people.to_string().contains("example.com") && !people.to_string().contains("-sub"));
    let access = api
        .ask("ben", "GET", &format!("{path}/access"), None)
        .await
        .is(200);
    assert_eq!(
        (&access["ownerPersonId"], &access["personId"]),
        (&json!(ana), &joined["me"])
    );
    api.ask("ben", "GET", &format!("{path}/access?threadId=t-1"), None)
        .await
        .refused(404, "project_not_found");
    assert_eq!(
        api.ask("ben", "GET", "/api/projects", None).await.is(200)[0]["role"],
        "manager"
    );
}

/// Every procedure of one project that is built, as a person who is not in it: one answer, whatever they send.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stranger_learns_nothing_of_a_project() {
    let api = start(true).await;
    let (path, ana) = api.project().await;
    api.pledge("ana", &path, &ana, PLEDGE).await.is(200);
    assert_eq!(
        api.ask("eve", "GET", "/api/projects", None).await.is(200),
        json!([])
    );
    let person = format!("/people/{ana}");
    for (method, at, body) in [
        ("GET", "", None),
        ("PATCH", "", Some(json!({"name": "Mine"}))),
        ("DELETE", "?confirm=Class%204b", None),
        ("GET", "/access", None),
        ("GET", "/people", None),
        (
            "PUT",
            &format!("{person}/role"),
            Some(json!({"role": "member"})),
        ),
        ("DELETE", &person, None),
        ("DELETE", "/people/nobody", None),
        ("GET", "/invitations", None),
        ("POST", "/invitations", Some(json!({}))),
        ("DELETE", "/invitations/nothing", None),
        ("GET", "/pledge", None),
        ("PUT", "/pledge", Some(json!({"statement": "nonsense"}))),
        ("POST", "/offer", Some(json!({"personId": "nobody"}))),
        ("DELETE", "/offer", None),
        ("POST", "/offer/answer", Some(json!({"accept": false}))),
        ("POST", "/line", None),
        ("GET", "/proposals", None),
        ("POST", "/proposals/nothing/close", Some(json!({}))),
    ] {
        let real = api
            .ask("eve", method, &format!("{path}{at}"), body.clone())
            .await;
        let none = format!("/api/projects/00000000-0000-7000-8000-000000000999{at}");
        let none = api.ask("eve", method, &none, body).await;
        assert_eq!(real.1, none.1, "{method} {at}");
        real.refused(404, "project_not_found");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_role_bounds_what_a_person_may_do() {
    let api = start(true).await;
    let (path, ana) = api.project().await;
    api.pledge("ana", &path, &ana, PLEDGE).await.is(200);
    let ben = api.joins("ben", &path, "manager").await;
    let cleo = api.joins("cleo", &path, "member").await;
    let at = |rest: &str| format!("{path}{rest}");

    // a member
    let rename = Some(json!({"name": "Class 5b"}));
    api.ask("cleo", "PATCH", &path, rename.clone())
        .await
        .refused(403, "forbidden");
    api.ask("cleo", "GET", &at("/invitations"), None)
        .await
        .refused(403, "forbidden");
    api.invitation("cleo", &path, "member")
        .await
        .refused(403, "forbidden");
    api.ask("cleo", "DELETE", &at(&format!("/people/{ben}")), None)
        .await
        .refused(403, "forbidden");
    // a manager: people and the name, and nothing that is the owner's
    assert_eq!(
        api.ask("ben", "PATCH", &path, rename).await.is(200)["name"],
        "Class 5b"
    );
    // whether the project's agents learn: on until a manager says otherwise
    let stop = Some(json!({"learning": false}));
    api.ask("cleo", "PATCH", &path, stop.clone())
        .await
        .refused(403, "forbidden");
    let seen = api.ask("cleo", "GET", &path, None).await.is(200);
    assert_eq!(
        (&seen["learning"], &seen["chatMemory"]),
        (&json!(true), &json!(false))
    );
    api.ask("ben", "PATCH", &path, stop).await.is(200);
    let seen = api.ask("cleo", "GET", &path, None).await.is(200);
    assert_eq!(
        (&seen["learning"], &seen["chatMemory"]),
        (&json!(false), &json!(false))
    );
    api.invitation("ben", &path, "manager")
        .await
        .refused(403, "forbidden");
    api.ask("ben", "GET", &at("/pledge"), None)
        .await
        .refused(403, "forbidden");
    // told of the role, not of what is wrong with the statement
    let nonsense = Some(json!({"statement": "nonsense"}));
    api.ask("ben", "PUT", &at("/pledge"), nonsense.clone())
        .await
        .refused(403, "forbidden");
    api.ask("ana", "PUT", &at("/pledge"), nonsense)
        .await
        .refused(422, "bad_statement");
    api.ask("ben", "POST", &at("/offer"), Some(json!({"personId": ben})))
        .await
        .refused(403, "forbidden");
    let role = Some(json!({"role": "manager"}));
    api.ask(
        "ben",
        "PUT",
        &at(&format!("/people/{cleo}/role")),
        role.clone(),
    )
    .await
    .refused(403, "forbidden");
    api.ask("ben", "DELETE", &at("?confirm=Class%205b"), None)
        .await
        .refused(403, "forbidden");
    // the owner
    let made = api
        .ask("ana", "PUT", &at(&format!("/people/{cleo}/role")), role)
        .await
        .is(200);
    assert_eq!(made["role"], "manager");
    api.ask("ana", "PATCH", &path, Some(json!({"name": " "})))
        .await
        .refused(422, "project_invalid");
    api.ask("ana", "DELETE", &at("?confirm=wrong"), None)
        .await
        .refused(422, "project_invalid");
    // out at the next call, and out of the list
    api.ask("ana", "DELETE", &at(&format!("/people/{ben}")), None)
        .await
        .is(200);
    api.ask("ben", "GET", &path, None)
        .await
        .refused(404, "project_not_found");
    api.ask("cleo", "DELETE", &at(&format!("/people/{cleo}")), None)
        .await
        .is(200);
    api.ask("ana", "DELETE", &at("?confirm=Class%205b"), None)
        .await
        .is(200);
    api.ask("ana", "GET", &path, None)
        .await
        .refused(404, "project_not_found");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pledge_is_the_owners_own_and_never_goes_back() {
    let api = start(true).await;
    let (path, ana) = api.project().await;
    let (other, _) = api.project().await;
    api.pledge("ana", &path, &ana, [2, 20_000_000, 0])
        .await
        .is(200);
    api.pledge("ana", &path, &ana, [2, 90_000_000, 0])
        .await
        .refused(409, "stale_revision");
    let someone = "00000000-0000-7000-8000-000000000999";
    api.pledge("ana", &path, someone, [3, 1, 0])
        .await
        .refused(422, "bad_statement");
    let of_other = Some(json!({"statement": statement(&other, &ana, [3, 1, 0])}));
    api.ask("ana", "PUT", &format!("{path}/pledge"), of_other)
        .await
        .refused(422, "bad_statement");
    let ended = api.pledge("ana", &path, &ana, [3, 0, 0]).await.is(200);
    assert!(ended.get("personLimit").is_none());
    assert_eq!(
        api.ask("ana", "GET", &path, None).await.is(200)["paused"],
        "no_pledge"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_project_is_handed_over_only_when_the_other_accepts() {
    let api = start(true).await;
    let (path, ana) = api.project().await;
    api.pledge("ana", &path, &ana, PLEDGE).await.is(200);
    let ben = api.joins("ben", &path, "member").await;
    api.joins("cleo", &path, "member").await;
    let (offer, answer) = (format!("{path}/offer"), format!("{path}/offer/answer"));
    let to_ben = Some(json!({"personId": ben}));
    assert_eq!(
        api.ask("ana", "POST", &offer, to_ben.clone()).await.is(200)["offeredTo"],
        ben
    );
    // told to the two of them
    assert_eq!(
        api.ask("ben", "GET", &path, None).await.is(200)["offeredTo"],
        ben
    );
    assert!(
        api.ask("cleo", "GET", &path, None)
            .await
            .is(200)
            .get("offeredTo")
            .is_none()
    );
    let yes = |numbers| json!({"accept": true, "statement": statement(&path, &ben, numbers)});
    api.ask("cleo", "POST", &answer, Some(yes(PLEDGE)))
        .await
        .refused(404, "project_offer_not_found");
    api.ask("ben", "POST", &answer, Some(json!({"accept": true})))
        .await
        .refused(422, "bad_statement");
    let as_ana = json!({"accept": true, "statement": statement(&path, &ana, PLEDGE)});
    api.ask("ben", "POST", &answer, Some(as_ana))
        .await
        .refused(422, "bad_statement");
    api.ask("ben", "POST", &answer, Some(json!({"accept": false})))
        .await
        .is(200);
    assert!(
        api.ask("ana", "GET", &path, None)
            .await
            .is(200)
            .get("offeredTo")
            .is_none()
    );

    api.ask("ana", "POST", &offer, to_ben.clone()).await.is(200);
    api.ask("ana", "DELETE", &offer, None).await.is(200);
    api.ask("ben", "POST", &answer, Some(yes(PLEDGE)))
        .await
        .refused(404, "project_offer_not_found");
    api.ask("ana", "POST", &offer, to_ben).await.is(200);
    // her revision is taken
    api.ask("ben", "POST", &answer, Some(yes(PLEDGE)))
        .await
        .refused(409, "stale_revision");
    let now_his = api
        .ask(
            "ben",
            "POST",
            &answer,
            Some(yes([2, 20_000_000, 2_000_000])),
        )
        .await
        .is(200);
    assert_eq!(
        (&now_his["role"], &now_his["ownerName"]),
        (&json!("owner"), &json!("ben"))
    );
    assert_eq!(
        api.ask("ana", "GET", &path, None).await.is(200)["role"],
        "manager"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_api_key_calls_none_of_them_and_a_blocked_person_only_reads_and_leaves() {
    let api = start(true).await;
    let (path, ana) = api.project().await;
    api.pledge("ana", &path, &ana, PLEDGE).await.is(200);
    let ben = api.joins("ben", &path, "manager").await;
    let body = json!({"name": "CI", "scopes": ["thread.read", "thread.write"], "expiresInDays": 7});
    let made = json!({"method": "POST", "path": "/api/me/api-keys", "body": body});
    let made = call(&api, &made, Some("ana")).await.bytes().await.unwrap();
    let made: Value = serde_json::from_slice(&made).unwrap();
    let key = made["key"].as_str().unwrap();
    api.ask(key, "GET", "/api/projects", None)
        .await
        .refused(403, "forbidden");
    for (method, at) in [("GET", ""), ("POST", "/line"), ("GET", "/proposals")] {
        api.ask(key, method, &format!("{path}{at}"), None)
            .await
            .refused(403, "forbidden");
    }

    let block = json!({"method": "POST", "path": "/api/admin/blocks", "body": {"person": "ben-sub", "reason": "test"}});
    let blocked = call(&api, &block, Some("ana")).await;
    assert!(blocked.status().is_success(), "{}", blocked.status());
    let new = Some(json!({"name": "Mine", "myName": "Ben"}));
    api.ask("ben", "POST", "/api/projects", new)
        .await
        .refused(403, "person_blocked");
    api.invitation("ben", &path, "member")
        .await
        .refused(403, "person_blocked");
    api.ask("ben", "POST", &format!("{path}/line"), None)
        .await
        .refused(403, "person_blocked");
    api.ask("ben", "GET", &path, None).await.is(200);
    api.ask("ben", "DELETE", &format!("{path}/people/{ben}"), None)
        .await
        .is(200);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_person_owns_at_most_twenty_projects() {
    let api = start(true).await;
    for _ in 0..20 {
        api.project().await;
    }
    let body = json!({"name": "One more", "myName": "Ana"});
    api.ask("ana", "POST", "/api/projects", Some(body))
        .await
        .refused(409, "project_limit");
}

/// What the later parts build says so, even where projects are on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_is_not_built_is_off() {
    let api = start(true).await;
    let (path, _) = api.project().await;
    let copy = json!({"threadId": "t", "readers": "everyone"});
    for (method, at, body) in [
        ("GET", "/usage", None),
        ("POST", "/threads/copy", Some(copy)),
    ] {
        api.ask("ana", method, &format!("{path}{at}"), body)
            .await
            .refused(404, "projects_off");
    }
}

/// What the payer of the project at `path` holds for ana, in January 2027.
fn bill<'a>(path: &str, owner: &'a UserId) -> SpendQuery<'a> {
    SpendQuery {
        project: ProjectId(path.rsplit('/').next().unwrap().parse().unwrap()),
        owner,
        currency: "EUR",
        month: UsageMonth::new(2027, 1).unwrap(),
    }
}

fn spend(who: &str, millionths: u64) -> PersonSpend {
    PersonSpend {
        person: UserId::new(&format!("{who}-sub")),
        millionths,
    }
}

/// The owner reads everybody's amount, the total and the limit; a manager and a member read their own amount alone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_owner_reads_what_everybody_used_and_others_their_own() {
    let (api, payer) = start_paid().await;
    let (path, ana) = api.project().await;
    let usage = format!("{path}/usage?month=2027-01");
    // before the first pledge nobody pays, so there is no currency and nothing to read
    let before = api.ask("ana", "GET", &usage, None).await.is(200);
    assert_eq!(before, json!({"month": "2027-01", "people": []}));

    api.pledge("ana", &path, &ana, [1, 20_000_000, 0])
        .await
        .is(200);
    let ben = api.joins("ben", &path, "manager").await;
    let cleo = api.joins("cleo", &path, "member").await;
    let owner = UserId::new("ana-sub");
    payer.set_spends(
        bill(&path, &owner),
        vec![spend("ben", 2_250_000), spend("erased", 1_000_000)],
    );
    let whole = api.ask("ana", "GET", &usage, None).await.is(200);
    assert_eq!(
        whole,
        json!({
            "month": "2027-01", "currency": "EUR", "amount": "3.250000", "monthlyLimit": "20.000000",
            "people": [
                {"personId": ana, "amount": "0.000000"},
                {"personId": ben, "amount": "2.250000"},
                {"personId": cleo, "amount": "0.000000"},
            ],
        })
    );
    for (who, person, amount) in [("ben", &ben, "2.250000"), ("cleo", &cleo, "0.000000")] {
        let own = api.ask(who, "GET", &usage, None).await.is(200);
        assert_eq!(
            own,
            json!({"month": "2027-01", "currency": "EUR", "people": [{"personId": person, "amount": amount}]})
        );
    }
    // who left keeps their line when they used something, and reads nothing any more
    for (who, person) in [("ben", &ben), ("cleo", &cleo)] {
        api.ask(who, "DELETE", &format!("{path}/people/{person}"), None)
            .await;
        api.ask(who, "GET", &usage, None)
            .await
            .refused(404, "project_not_found");
    }
    let after = api.ask("ana", "GET", &usage, None).await.is(200);
    assert_eq!(
        after["people"],
        json!([
            {"personId": ana, "amount": "0.000000"},
            {"personId": ben, "amount": "2.250000"},
        ])
    );
    api.ask("eve", "GET", &usage, None)
        .await
        .refused(404, "project_not_found");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_month_is_a_month_and_an_outage_is_no_empty_bill() {
    let (api, payer) = start_paid().await;
    let (path, ana) = api.project().await;
    let usage = format!("{path}/usage");
    for bad in ["2027-13", "2027-1", "now", "", "1969-12"] {
        api.ask("ana", "GET", &format!("{usage}?month={bad}"), None)
            .await
            .refused(422, "project_invalid");
    }
    api.pledge("ana", &path, &ana, [1, 20_000_000, 0])
        .await
        .is(200);
    let current = api.ask("ana", "GET", &usage, None).await.is(200);
    assert_eq!(current["month"].as_str().unwrap().len(), 7);
    payer.fail_with(Some(ProjectPayerError::Unavailable));
    api.ask("ana", "GET", &usage, None)
        .await
        .refused(503, "project_payer_unavailable");
}

/// A pledge is kept only once the payer took it, and the payer hears of none that the project itself refuses.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_payer_takes_a_pledge_before_the_project_keeps_it() {
    let (api, payer) = start_paid().await;
    let (path, ana) = api.project().await;
    let pledge = format!("{path}/pledge");
    for (error, status, code) in [
        (ProjectPayerError::Refused, 422, "bad_statement"),
        (ProjectPayerError::Stale, 409, "stale_revision"),
    ] {
        payer.fail_with(Some(error));
        api.pledge("ana", &path, &ana, [1, 20_000_000, 0])
            .await
            .refused(status, code);
        api.ask("ana", "GET", &pledge, None)
            .await
            .refused(404, "project_pledge_missing");
    }
    payer.fail_with(None);
    let first = 1;
    api.pledge("ana", &path, &ana, [first, 20_000_000, 0])
        .await
        .is(200);
    let ben = api.joins("ben", &path, "manager").await;
    assert_eq!(payer.kept().len(), 1);
    assert_eq!(payer.kept()[0].1, UserId::new("ana-sub"));

    // not the owner, an old revision, somebody else's statement, a stranger, an offer nobody made
    api.pledge("ben", &path, &ben, [first + 1, 1, 0])
        .await
        .refused(403, "forbidden");
    api.pledge("ana", &path, &ana, [first, 1, 0])
        .await
        .refused(409, "stale_revision");
    api.pledge("ana", &path, &ben, [first + 1, 1, 0])
        .await
        .refused(422, "bad_statement");
    api.pledge("eve", &path, &ana, [first + 1, 1, 0])
        .await
        .refused(404, "project_not_found");
    let answer = format!("{path}/offer/answer");
    let accept =
        json!({"accept": true, "statement": statement(&path, &ben, [first + 1, 5_000_000, 0])});
    api.ask("ben", "POST", &answer, Some(accept.clone()))
        .await
        .refused(404, "project_offer_not_found");
    assert_eq!(payer.kept().len(), 1, "the payer heard of a refused pledge");

    // the hand-over: the payer takes the next owner's pledge first, and one it refuses leaves the owner as they were
    let offer = json!({"personId": ben});
    api.ask("ana", "POST", &format!("{path}/offer"), Some(offer))
        .await
        .is(200);
    payer.fail_with(Some(ProjectPayerError::Refused));
    api.ask("ben", "POST", &answer, Some(accept.clone()))
        .await
        .refused(422, "bad_statement");
    let still = api.ask("ana", "GET", &path, None).await.is(200);
    assert_eq!(still["role"], "owner");
    payer.fail_with(None);
    let handed = api.ask("ben", "POST", &answer, Some(accept)).await.is(200);
    assert_eq!(handed["role"], "owner");
    assert_eq!(payer.kept()[1].1, UserId::new("ben-sub"));
}

/// The payer may have taken a statement and lost its answer, and it checks the statement again at every call: an outage
/// refuses no pledge. And whatever the payer says, an owner can stop paying.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_outage_blocks_no_pledge_and_nothing_blocks_the_end_of_one() {
    let (api, payer) = start_paid().await;
    let (path, ana) = api.project().await;
    payer.fail_with(Some(ProjectPayerError::Unavailable));
    let kept = api.pledge("ana", &path, &ana, [1, 20_000_000, 0]).await;
    assert_eq!(kept.is(200)["revision"], 1);
    let project = api.ask("ana", "GET", &path, None).await.is(200);
    assert_eq!(project.get("paused"), None);
    for (revision, error) in [
        (2, ProjectPayerError::Unavailable),
        (3, ProjectPayerError::Refused),
    ] {
        payer.fail_with(Some(error));
        let ended = api.pledge("ana", &path, &ana, [revision, 0, 0]).await;
        assert_eq!(ended.is(200)["revision"], revision);
        let project = api.ask("ana", "GET", &path, None).await.is(200);
        assert_eq!(project["paused"], "no_pledge");
    }
    // a revision no payer reads
    payer.fail_with(None);
    let (other, me) = api.project().await;
    api.pledge("ana", &other, &me, [0, 1, 0])
        .await
        .refused(422, "bad_statement");
}

fn uuid_of(text: &str) -> Uuid {
    Uuid::parse_str(text).unwrap()
}

impl Api {
    /// `who`'s line in the project at `path`.
    async fn line(&self, who: &str, path: &str) -> ThreadId {
        let line = self.ask(who, "POST", &format!("{path}/line"), None).await;
        ThreadId(uuid_of(line.is(200)["threadId"].as_str().unwrap()))
    }

    /// A chat of the project at `path` that `who` starts.
    async fn chat(&self, who: &str, path: &str, readers: &str, title: &str) -> ThreadId {
        let body = json!({"title": title, "readers": readers});
        let made = self
            .ask(who, "POST", &format!("{path}/threads"), Some(body))
            .await;
        ThreadId(uuid_of(made.is(200)["id"].as_str().unwrap()))
    }

    /// What the agent of `line` suggests in the job `job`: the chat `to`, or a new one.
    async fn suggests(&self, line: ThreadId, job: u32, to: Option<ThreadId>) -> ProjectProposal {
        let place = DraftPlace {
            thread_id: to.map(|id| id.to_string()),
            title: Some("A new chat".to_owned()),
            why: Some("It fits".to_owned()),
            ..DraftPlace::default()
        };
        let agent = AgentId::new("plain");
        self.app
            .propose_project_chat(line, job, &agent, "Which day do we go?", &[place])
            .await
            .unwrap()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_person_has_one_line_and_nobody_else_opens_it() {
    let api = start(true).await;
    let (path, ana) = api.project().await;
    api.pledge("ana", &path, &ana, PLEDGE).await.is(200);
    api.joins("ben", &path, "member").await;
    let line = api.line("ana", &path).await;
    assert_eq!(api.line("ana", &path).await, line, "the same one again");
    assert_ne!(api.line("ben", &path).await, line);

    let (other, _) = api.project().await;
    assert_ne!(api.line("ana", &other).await, line, "one in each project");

    // no list of chats shows a line, and nobody opens it as a chat of theirs
    for who in ["ana", "ben", "eve"] {
        let mine = api.ask(who, "GET", "/api/threads", None).await.is(200);
        assert!(!mine.to_string().contains(&line.to_string()), "{mine}");
    }
    for who in ["ben", "eve"] {
        let at = format!("/api/threads/{line}");
        let status = api.ask(who, "GET", &at, None).await.0;
        assert_eq!(status, 404, "{who}");
    }
    let at = format!("/api/threads/{line}");
    api.ask("ana", "GET", &at, None).await.is(200);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_deployment_may_choose_the_agent_of_every_line() {
    for (chosen, agent) in [(None, "plain"), (Some("finder"), "finder")] {
        let projects = Projects::new(MemoryProjectStore::new());
        let api = start_with(Some(projects.with_line_agent(chosen.map(AgentId::new)))).await;
        let (path, _) = api.project().await;
        let line = api.line("ana", &path).await;
        let store = orch_ports::Ports::store(api.app.ports());
        let thread = store.get_thread(None, line).await.unwrap().unwrap();
        assert_eq!(thread.target.agent_id, AgentId::new(agent));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_suggestion_is_listed_to_its_person_and_ends_once() {
    let api = start(true).await;
    let (path, ana) = api.project().await;
    api.pledge("ana", &path, &ana, PLEDGE).await.is(200);
    let ben = api.joins("ben", &path, "member").await;
    let listed = format!("{path}/proposals");
    let close = |id: &str| format!("{listed}/{id}/close");
    assert_eq!(
        api.ask("ana", "GET", &listed, None).await.is(200),
        json!([])
    );
    api.ask("ana", "POST", &close("nothing"), Some(json!({})))
        .await
        .refused(404, "proposal_not_found");

    let trip = api.chat("ana", &path, "everyone", "Trip").await;
    let bens = api.chat("ben", &path, "only_me", "A gift").await;
    let line = api.line("ana", &path).await;
    let first = api.suggests(line, 1, Some(trip)).await.id.to_string();
    let second = api.suggests(line, 2, None).await.id.to_string();
    let all = api.ask("ana", "GET", &listed, None).await.is(200);
    assert_eq!(
        (&all[0]["id"], &all[1]["id"]),
        (&json!(second), &json!(first))
    );
    assert_eq!(
        all[1]["places"][0],
        json!({"threadId": trip.to_string(), "title": "Trip", "readers": "everyone", "why": "It fits"})
    );

    // it is ana's: ben learns nothing of it, and neither does anybody who is not in the project
    api.line("ben", &path).await;
    assert_eq!(
        api.ask("ben", "GET", &listed, None).await.is(200),
        json!([])
    );
    api.ask("ben", "POST", &close(&first), Some(json!({})))
        .await
        .refused(404, "proposal_not_found");
    api.ask("eve", "POST", &close(&first), Some(json!({})))
        .await
        .refused(404, "project_not_found");

    // a chat she cannot read is a chat that is not there, and the suggestion stays open
    for sent_to in [bens.to_string(), line.to_string(), "nothing".to_owned()] {
        api.ask(
            "ana",
            "POST",
            &close(&first),
            Some(json!({"sentTo": sent_to})),
        )
        .await
        .refused(404, "project_not_found");
    }
    let sent = Some(json!({"sentTo": trip.to_string()}));
    let ended = api.ask("ana", "POST", &close(&first), sent.clone()).await;
    let ended = ended.is(200);
    assert_eq!(
        (&ended["state"], &ended["sentTo"]),
        (&json!("sent"), &json!(trip.to_string()))
    );
    api.ask("ana", "POST", &close(&first), sent)
        .await
        .refused(409, "proposal_closed");
    let dropped = api
        .ask("ana", "POST", &close(&second), Some(json!({})))
        .await;
    assert_eq!(dropped.is(200)["state"], "closed");
    let states: Vec<Value> = api
        .ask("ana", "GET", &listed, None)
        .await
        .is(200)
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["state"].clone())
        .collect();
    assert_eq!(states, ["closed", "sent"]);

    // who left finds nothing, and who comes back finds their own line again
    let bens_line = api.line("ben", &path).await;
    api.suggests(bens_line, 1, Some(trip)).await;
    api.ask("ben", "DELETE", &format!("{path}/people/{ben}"), None)
        .await
        .is(200);
    api.ask("ben", "GET", &listed, None)
        .await
        .refused(404, "project_not_found");
    let back = api.joins("ben", &path, "member").await;
    assert_eq!(back, ben);
    assert_eq!(api.line("ben", &path).await, bens_line);
}
