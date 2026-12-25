//! Reports on an answer (`reportAnswer`) over real HTTP against the in-memory stack: who may report which
//! thread, that the question and the answer text are always kept, the limits (a note of 500 characters), a
//! report from a thread on the person's own computer (no thread id), the 90 days, and the counter by home and
//! kind.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig, Permission, Policy, RoleGrant};
use orch_core::{
    Actor, AgentId, AgentTarget, EventBody, ThreadId, ThreadState, UserId, UserMessageData,
};
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{
    Commit, FixedRegistry, NewEvent, NewThreadRecord, NoModel, PortSet, Principal, ReportHome,
    Role, SystemClock, ThreadStore,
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
    app: Arc<App<Stack>>,
    base: String,
    client: orch_rpc::testing::Client,
    store: MemoryStore,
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
        store,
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

    async fn report(&self, token: &str, body: &Value) -> Resp {
        self.call(token, "POST", "/api/answer-reports", Some(body))
            .await
    }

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
                    temporary: false,
                    main: false,
                    hook: None,
                    now: at,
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

    async fn kept(&self, owner: &str) -> Vec<orch_ports::AnswerReport> {
        self.store
            .answer_reports_of(&UserId::new(owner), 100)
            .await
            .unwrap()
    }
}

fn cloud(thread: ThreadId) -> Value {
    json!({
        "home": "cloud",
        "threadId": thread.0.to_string(),
        "seq": 4,
        "runId": "run-1",
        "model": "model-a",
        "billingId": "call-1",
        "kind": "wrong",
        "note": "the date is wrong",
        "questionText": "When is the meeting?",
        "answerText": "Tomorrow, at nine."
    })
}

fn device() -> Value {
    json!({
        "home": "device",
        "model": "local-model",
        "kind": "unhelpful",
        "questionText": "Summarise my notes",
        "answerText": "I cannot."
    })
}

#[tokio::test]
async fn a_report_on_ones_own_thread_is_201_and_keeps_the_question_and_the_answer() {
    let api = start().await;
    let thread = api.thread("ana@example.com").await;
    let resp = api.report("ana", &cloud(thread)).await;
    // the procedure transport answers a success 200, as for `registerDevice`; the handler itself says 201
    assert!(matches!(resp.status, 200 | 201), "{}", resp.text);
    assert!(resp.no_store);
    assert_eq!(resp.body.as_object().unwrap().len(), 1);

    let kept = api.kept("ana@example.com").await;
    assert_eq!(kept.len(), 1);
    let report = &kept[0];
    assert_eq!(report.id.to_string(), resp.body["id"].as_str().unwrap());
    assert_eq!(report.home, ReportHome::Cloud);
    assert_eq!(report.thread_id, Some(thread));
    assert_eq!(report.seq, Some(4));
    assert_eq!(report.model.as_deref(), Some("model-a"));
    assert_eq!(report.billing_id.as_deref(), Some("call-1"));
    assert_eq!(report.note.as_deref(), Some("the date is wrong"));
    assert_eq!(report.question_text, "When is the meeting?");
    assert_eq!(report.answer_text, "Tomorrow, at nine.");
    // kept 90 days, to the second
    assert_eq!(
        report.delete_after.as_second() - report.created_at.as_second(),
        90 * 24 * 3600
    );
}

#[tokio::test]
async fn a_report_on_someone_elses_thread_is_404_and_keeps_nothing() {
    let api = start().await;
    let thread = api.thread("ana@example.com").await;
    let resp = api.report("bob", &cloud(thread)).await;
    assert_eq!(resp.status, 404, "{}", resp.text);
    assert!(api.kept("bob@example.com").await.is_empty());
    assert!(api.kept("ana@example.com").await.is_empty());
    // a thread that never was is the same answer
    let none = api
        .report("bob", &cloud(ThreadId(uuid::Uuid::now_v7())))
        .await;
    assert_eq!(none.status, 404);
}

#[tokio::test]
async fn a_note_over_500_characters_is_422_and_exactly_500_is_kept() {
    let api = start().await;
    let thread = api.thread("ana@example.com").await;
    let mut long = cloud(thread);
    long["note"] = json!("x".repeat(501));
    let resp = api.report("ana", &long).await;
    assert_eq!(resp.status, 422, "{}", resp.text);
    assert!(
        !resp.text.contains(&"x".repeat(20)),
        "no refusal quotes the note"
    );
    assert!(api.kept("ana@example.com").await.is_empty());

    let mut edge = cloud(thread);
    edge["note"] = json!("é".repeat(500));
    assert!(matches!(api.report("ana", &edge).await.status, 200 | 201));
    assert_eq!(api.kept("ana@example.com").await.len(), 1);
}

#[tokio::test]
async fn a_report_from_this_computer_carries_no_thread_id_and_is_kept_in_the_cloud() {
    let api = start().await;
    let resp = api.report("ana", &device()).await;
    assert!(matches!(resp.status, 200 | 201), "{}", resp.text);
    let kept = api.kept("ana@example.com").await;
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].home, ReportHome::Device);
    assert_eq!(kept[0].thread_id, None);
    assert_eq!(kept[0].question_text, "Summarise my notes");
    assert_eq!(kept[0].answer_text, "I cannot.");

    // a device report that names a thread, and a cloud report that names none, are refused
    let mut named = device();
    named["threadId"] = json!(uuid::Uuid::now_v7().to_string());
    assert_eq!(api.report("ana", &named).await.status, 422);
    let mut missing = device();
    missing["home"] = json!("cloud");
    assert_eq!(api.report("ana", &missing).await.status, 422);
    assert_eq!(api.kept("ana@example.com").await.len(), 1);
}

#[tokio::test]
async fn the_text_is_always_there_and_bounded_and_the_words_are_closed() {
    let api = start().await;
    for (member, value) in [
        ("questionText", json!("")),
        ("answerText", json!("   ")),
        ("questionText", json!("q".repeat(64 * 1024 + 1))),
        ("seq", json!(-1)),
        ("model", json!("m".repeat(201))),
    ] {
        let mut body = device();
        body[member] = value;
        let resp = api.report("ana", &body).await;
        assert_eq!(resp.status, 422, "{member}: {}", resp.text);
    }
    // a word outside the closed lists never reaches the handler: the transport refuses it
    for (member, value) in [("kind", json!("rude")), ("home", json!("moon"))] {
        let mut body = device();
        body[member] = value;
        assert_eq!(api.report("ana", &body).await.status, 400, "{member}");
    }
    // a report without a member of the text is not a report
    for member in ["questionText", "answerText"] {
        let mut body = device();
        body.as_object_mut().unwrap().remove(member);
        assert_eq!(api.report("ana", &body).await.status, 400, "{member}");
    }
    assert!(api.kept("ana@example.com").await.is_empty());
}

#[tokio::test]
async fn a_person_without_thread_read_is_forbidden() {
    let api = start().await;
    let resp = api.report("eve", &device()).await;
    assert_eq!(resp.status, 403, "{}", resp.text);
    assert!(api.kept("eve@example.com").await.is_empty());
}

#[tokio::test]
async fn the_counter_counts_by_home_and_kind_and_nothing_else() {
    let api = start().await;
    let thread = api.thread("ana@example.com").await;
    assert!(matches!(
        api.report("ana", &cloud(thread)).await.status,
        200 | 201
    ));
    assert!(matches!(
        api.report("ana", &device()).await.status,
        200 | 201
    ));
    assert!(matches!(
        api.report("bob", &device()).await.status,
        200 | 201
    ));
    let metrics = api.call("ana", "GET", "/metrics", None).await;
    assert_eq!(metrics.status, 200, "{}", metrics.text);
    assert!(
        metrics
            .text
            .contains("answer_reports_total{home=\"cloud\",kind=\"wrong\"} 1\n"),
        "{}",
        metrics.text
    );
    assert!(
        metrics
            .text
            .contains("answer_reports_total{home=\"device\",kind=\"unhelpful\"} 2\n")
    );
    assert!(
        metrics
            .text
            .contains("answer_reports_total{home=\"device\",kind=\"other\"} 0\n")
    );
    for word in ["Tomorrow", "Summarise", "ana@", "model-a"] {
        assert!(!metrics.text.contains(word), "{word}");
    }
}

/// What the service through which support staff list the reports is answered, behind the door that lets it in.
async fn as_service(api: &Api, rest: &str) -> (u16, bool, String) {
    use tower::ServiceExt as _;
    let door =
        orch_credential_broker::SharedTokens::new("orchestrator", []).with_report_reader("rdr");
    let (app, opens) = (Arc::clone(&api.app), Arc::clone(&api.app));
    let router = orch_credential_broker::report_router(
        Arc::new(door),
        move |page: orch_credential_broker::ReportPageAsk| {
            orch_api::list_answer_reports_for_service(Arc::clone(&app), page.after, page.limit)
        },
        move |id| orch_api::open_answer_report_for_service(Arc::clone(&opens), id),
    );
    let request = axum::http::Request::get(format!("/internal/answer-reports{rest}"))
        .header("authorization", "Bearer rdr")
        .body(axum::body::Body::empty())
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
    (status, no_store, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn a_service_lists_everybodys_reports_in_pages_and_reads_nothing_a_person_wrote() {
    let api = start().await;
    let (status, no_store, empty) = as_service(&api, "").await;
    assert_eq!(
        (status, no_store, empty.as_str()),
        (200, true, r#"{"reports":[]}"#)
    );

    let thread = api.thread("ana@example.com").await;
    for (who, mut body) in [("ana", cloud(thread)), ("bob", device())] {
        body["note"] = json!("zqnote");
        body["questionText"] = json!("zqquestion");
        body["answerText"] = json!("zqanswer");
        assert!(matches!(api.report(who, &body).await.status, 200 | 201));
    }
    let mut query = "?limit=1".to_owned();
    let mut homes = Vec::new();
    for last in [false, true] {
        let (status, _, text) = as_service(&api, &query).await;
        assert_eq!(status, 200, "{text}");
        for secret in ["zq", "ana", "bob", "example.com", &thread.0.to_string()] {
            assert!(!text.contains(secret), "{secret}: {text}");
        }
        let page: Value = serde_json::from_str(&text).unwrap();
        let reports = page["reports"].as_array().unwrap();
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0]["hasNote"], true);
        homes.push(reports[0]["home"].as_str().unwrap().to_owned());
        assert_eq!(page.get("next").is_none(), last, "{text}");
        if let Some(next) = page["next"].as_str() {
            query = format!("?limit=1&after={next}");
        }
    }
    homes.sort();
    assert_eq!(homes, ["cloud", "device"]);
}

#[tokio::test]
async fn a_service_opens_one_report_with_what_the_person_sent_and_not_who_sent_it() {
    let api = start().await;
    let thread = api.thread("ana@example.com").await;
    let mut body = cloud(thread);
    body["note"] = json!("zqnote");
    body["questionText"] = json!("zqquestion");
    body["answerText"] = json!("zqanswer");
    assert!(matches!(api.report("ana", &body).await.status, 200 | 201));
    let (_, _, list) = as_service(&api, "").await;
    let list: Value = serde_json::from_str(&list).unwrap();
    let id = list["reports"][0]["id"].as_str().unwrap();

    let (status, no_store, text) = as_service(&api, &format!("/{id}")).await;
    assert_eq!((status, no_store), (200, true), "{text}");
    let report: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(report["id"], id);
    assert_eq!(report["questionText"], "zqquestion");
    assert_eq!(report["answerText"], "zqanswer");
    assert_eq!(report["note"], "zqnote");
    assert_eq!(report["createdAt"], list["reports"][0]["createdAt"]);
    for secret in ["ana", "example.com", &thread.0.to_string()] {
        assert!(!text.contains(secret), "{secret}: {text}");
    }

    let nobodys = "/00000000-0000-0000-0000-000000000099";
    let (status, no_store, text) = as_service(&api, nobodys).await;
    assert_eq!(
        (status, no_store, text.as_str()),
        (404, true, r#"{"code":"report_not_found"}"#)
    );
}
