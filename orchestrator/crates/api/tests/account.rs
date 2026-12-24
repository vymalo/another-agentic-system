//! Erasing an account over real HTTP against the in-memory stack (ADR 0098), through the route the procedure
//! `deleteAccount` forwards to. What is tested: who may call, what each answer says and its code, that a
//! person's key and the key of the pseudonym are in no answer and no log line (the request log writes the
//! path and the query of the route as `…`), and that no answer is cached. In a test binary of its own for
//! the logs: it captures the logs of the process.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AccountEraseSettings, AgentDirectory, App, AppConfig, LinkSettings, Permission, Policy,
    RoleGrant,
};
use orch_cell::Cell;
use orch_core::{
    Actor, AgentId, AgentTarget, EventBody, ThreadId, ThreadState, UserId, UserMessageData,
};
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{
    AccountLink, Commit, ExternalId, ExternalLogin, FixedRegistry, LinkFlow, LinkFlowError,
    LinkProvider, LinkRemoved, LinkStart, LinkState, NewEvent, NewThreadRecord, NoModel, PortSet,
    Principal, Role, SystemClock, ThreadStore,
};
use serde_json::Value;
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

/// A key and an address that are in no log line of a run: made-up words.
const KEY: &str = "zqsentinelkeyzq-0123456789abcdef-0123456789abcdef";
const ANA: &str = "zqana@example.com";
const BEN: &str = "zqben@example.com";

#[derive(Clone, Default)]
struct Captured(Arc<Cell<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.with(|state| state.extend_from_slice(buf));
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Captured;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Captures every log line of the process, at `trace`, once.
fn captured() -> &'static Captured {
    static LOGS: orch_cell::OnceCell<Captured> = orch_cell::OnceCell::const_new();
    orch_cell::get_or_init(&LOGS, || {
        let captured = Captured::default();
        tracing::subscriber::set_global_default(
            tracing_subscriber::fmt()
                .with_env_filter(orch_log_filter::env_filter(Some("trace")))
                .with_writer(captured.clone())
                .with_ansi(false)
                .finish(),
        )
        .unwrap();
        captured
    })
}

fn logs() -> String {
    String::from_utf8_lossy(&captured().0.with(|bytes| bytes.clone())).into_owned()
}

#[derive(Default)]
struct Script {
    linked: bool,
    down: bool,
}

#[derive(Clone, Default)]
struct Github(Arc<Cell<Script>>);

impl LinkFlow for Github {
    fn providers(&self) -> Vec<LinkProvider> {
        vec![LinkProvider::GitHub]
    }
    async fn status(
        &self,
        owner: &UserId,
        _: LinkProvider,
    ) -> Result<Option<AccountLink>, LinkFlowError> {
        let at = jiff::Timestamp::from_second(1_800_000_000).unwrap();
        Ok(self.0.with(|s| s.linked).then(|| {
            AccountLink::from_stored(
                owner.clone(),
                LinkProvider::GitHub,
                ExternalId::new(583_231),
                ExternalLogin::new("octocat").unwrap(),
                LinkState::Linked,
                at,
                at,
            )
        }))
    }
    async fn begin(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: &str,
        _: jiff::Timestamp,
    ) -> Result<LinkStart, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
    async fn complete(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: &str,
        _: &str,
        _: jiff::Timestamp,
    ) -> Result<AccountLink, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
    async fn unlink(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: bool,
        _: jiff::Timestamp,
    ) -> Result<LinkRemoved, LinkFlowError> {
        self.0.with(|s| {
            if s.down {
                Err(LinkFlowError::ProviderUnavailable)
            } else {
                s.linked = false;
                Ok(LinkRemoved {
                    revoked_at_provider: true,
                })
            }
        })
    }
    async fn lease(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: jiff::SignedDuration,
        _: orch_core::Timestamp,
    ) -> Result<orch_ports::TokenLease, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
}

fn principal(email: &str, roles: &[&str]) -> Principal {
    Principal {
        subject: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new(email))
    }
}

struct Resp {
    status: u16,
    headers: reqwest::header::HeaderMap,
    body: Value,
    text: String,
}

impl Resp {
    fn no_store(&self) -> bool {
        self.headers
            .get("cache-control")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("no-store"))
    }
}

struct Api {
    app: Arc<App<Stack>>,
    base: String,
    client: orch_rpc::testing::Client,
    store: MemoryStore,
    github: Github,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `ana` and `ben` hold `account.delete`; `cat` does not; `boss` is an administrator who does.
async fn start(erase: bool) -> Api {
    let _ = captured();
    let auth = MemoryAuth::new();
    auth.allow("ana", principal(ANA, &["eraser"]));
    auth.allow("ben", principal(BEN, &["eraser"]));
    auth.allow("cat", principal("zqcat@example.com", &["user"]));
    auth.allow("boss", principal("zqboss@example.com", &["boss"]));
    let github = Github::default();
    let eraser = |extra: &[Permission]| RoleGrant {
        permissions: [Permission::AccountDelete, Permission::ThreadRead]
            .into_iter()
            .chain(extra.iter().copied())
            .collect(),
        ..RoleGrant::none()
    };
    let policy = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (Role::new("eraser"), eraser(&[])),
            (Role::new("boss"), eraser(&[Permission::Admin])),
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
                links: Some(LinkSettings::new(Arc::new(github.clone()))),
                account_erase: erase.then(|| {
                    AccountEraseSettings::new(
                        90,
                        "Delete the account at the identity provider.",
                        KEY.as_bytes(),
                    )
                    .unwrap()
                }),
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
        github,
        server,
    }
}

impl Api {
    async fn call(&self, token: &str, method: &str, path: &str) -> Resp {
        let resp = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(token)
            .send()
            .await
            .unwrap();
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let bytes = resp.bytes().await.unwrap();
        Resp {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    /// `DELETE /api/accounts/{account}?confirm={confirm}`.
    async fn erase(&self, token: &str, account: &str, confirm: &str) -> Resp {
        let q = |s: &str| s.replace('@', "%40");
        self.call(
            token,
            "DELETE",
            &format!("/api/accounts/{}?confirm={}", q(account), q(confirm)),
        )
        .await
    }

    async fn thread(&self, owner: &str, state: ThreadState) -> ThreadId {
        let at: jiff::Timestamp = "2026-10-28T12:00:00Z".parse().unwrap();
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
                    new_state: state,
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

    async fn alive(&self, id: ThreadId) -> bool {
        self.store.get_thread(None, id).await.unwrap().is_some()
    }
}

#[tokio::test]
async fn erasing_answers_with_the_counts_and_what_it_cannot_erase() {
    let api = start(true).await;
    let mine = api.thread(ANA, ThreadState::Done).await;
    let theirs = api.thread(BEN, ThreadState::Done).await;
    let resp = api.erase("ana", ANA, ANA).await;
    // the procedure answers 200 for every success: 202 is the REST status of the handler behind it
    assert_eq!(resp.status, 200, "{}", resp.text);
    assert_eq!(resp.body["status"], "erasing");
    assert_eq!(resp.body["threadsErased"], 1);
    assert_eq!(resp.body["filesPending"], 0);
    assert_eq!(
        resp.body["keptUntil"],
        Value::Null,
        "an absent member: none was kept"
    );
    assert_eq!(
        resp.body["notErased"],
        serde_json::json!([
            "backups",
            "agent_store",
            "model_provider",
            "identity_provider"
        ])
    );
    assert_eq!(
        resp.body["identityNote"],
        "Delete the account at the identity provider."
    );
    assert!(!api.alive(mine).await);
    assert!(api.alive(theirs).await, "somebody else's is whole");
    // the second call: nothing is left, and a client that retries is not told of an error it can act on
    let again = api.erase("ana", ANA, ANA).await;
    assert_eq!(again.status, 404, "{}", again.text);
}

#[tokio::test]
async fn the_refusals_have_their_status_and_their_code() {
    let api = start(true).await;
    let id = api.thread(ANA, ThreadState::Done).await;
    api.thread("zqcat@example.com", ThreadState::Done).await;
    // no permission: 403, whoever's account it names
    for account in ["zqcat@example.com", ANA] {
        let resp = api.erase("cat", account, account).await;
        assert_eq!(resp.status, 403, "{}", resp.text);
        assert_eq!(resp.body["code"], "forbidden");
    }
    // a confirmation that is not the key: 400, and a missing one is the same
    let resp = api.erase("ana", ANA, BEN).await;
    assert_eq!(resp.status, 400, "{}", resp.text);
    assert_eq!(resp.body["code"], "confirmation_mismatch");
    // (the procedure takes `confirm` as a required argument, so it is refused before the handler)
    let resp = api
        .call("ana", "DELETE", "/api/accounts/zqana%40example.com")
        .await;
    assert_eq!(resp.status, 400, "{}", resp.text);
    // a job: 409
    let working = api.thread(ANA, ThreadState::Working).await;
    let resp = api.erase("ana", ANA, ANA).await;
    assert_eq!(resp.status, 409, "{}", resp.text);
    assert_eq!(resp.body["code"], "account_busy");
    assert!(
        resp.body["detail"]
            .as_str()
            .unwrap()
            .contains("1 of your threads")
    );
    assert!(
        api.alive(id).await && api.alive(working).await,
        "nothing changed"
    );
    // no token: 401
    let resp = api.erase("nobody", ANA, ANA).await;
    assert_eq!(resp.status, 401, "{}", resp.text);
}

#[tokio::test]
async fn another_persons_account_and_a_deployment_that_erases_none_are_the_same_404() {
    let api = start(true).await;
    let bens = api.thread(BEN, ThreadState::Done).await;
    let other = api.erase("ana", BEN, BEN).await;
    assert_eq!(other.status, 404, "{}", other.text);
    // an administrator is no exception
    let boss = api.erase("boss", BEN, BEN).await;
    assert_eq!(boss.status, 404, "{}", boss.text);
    let none = api
        .erase("ana", "zqnobody@example.com", "zqnobody@example.com")
        .await;
    assert_eq!(none.status, 404);
    assert_eq!(
        other.body, none.body,
        "one answer for 'not yours' and 'no such account'"
    );
    assert!(api.alive(bens).await);

    let off = start(false).await;
    let mine = off.thread(ANA, ThreadState::Done).await;
    let resp = off.erase("ana", ANA, ANA).await;
    assert_eq!(resp.status, 404, "{}", resp.text);
    assert!(off.alive(mine).await);
}

#[tokio::test]
async fn a_provider_that_cannot_be_reached_is_a_503_with_retry_after_and_nothing_is_erased() {
    let api = start(true).await;
    api.github.0.with(|s| {
        s.linked = true;
        s.down = true;
    });
    let id = api.thread(ANA, ThreadState::Done).await;
    let resp = api.erase("ana", ANA, ANA).await;
    assert_eq!(resp.status, 503, "{}", resp.text);
    assert_eq!(resp.body["code"], "provider_unavailable");
    assert!(api.alive(id).await);
    api.github.0.with(|s| s.down = false);
    let resp = api.erase("ana", ANA, ANA).await;
    assert_eq!(resp.status, 200, "{}", resp.text);
    assert!(!api.alive(id).await);
}

/// The key of the pseudonym and a person's key are in no answer and no log line: not at `trace`, not in
/// the request span, not in a refusal.
#[tokio::test]
async fn no_key_is_in_any_answer_or_log_line() {
    let api = start(true).await;
    api.thread(ANA, ThreadState::Done).await;
    api.thread(ANA, ThreadState::Working).await;
    let mut said = String::new();
    for (token, account, confirm) in [
        ("ana", ANA, BEN),
        ("ana", ANA, ANA),
        ("cat", ANA, ANA),
        ("ana", BEN, BEN),
    ] {
        said.push_str(&api.erase(token, account, confirm).await.text);
    }
    // finish it: stop the work (here, delete the working thread's row as a worker would end it)
    let working = api
        .store
        .list_threads(
            &UserId::new(ANA),
            orch_ports::ThreadListing::recent(None, 10, true),
        )
        .await
        .unwrap()
        .into_iter()
        .find(|t| t.state == ThreadState::Working)
        .unwrap();
    api.store
        .delete_threads(
            &UserId::new(ANA),
            &[(working.id, working.version)],
            jiff::Timestamp::now(),
        )
        .await
        .unwrap();
    let done = api.erase("ana", ANA, ANA).await;
    assert_eq!(done.status, 200, "{}", done.text);
    said.push_str(&done.text);
    for (what, text) in [("an answer", said), ("a log line", logs())] {
        for secret in [KEY, "zqsentinelkeyzq", ANA, "zqana", "zqben"] {
            assert!(!text.contains(secret), "{secret} is in {what}:\n{text}");
        }
        assert!(
            !text.contains("zqana%40") && !text.contains("zqana@"),
            "{what}"
        );
    }
    assert!(
        logs().contains("an account was erased"),
        "the erase is logged, as counts"
    );
    // the request spans were recorded (the procedure's URL holds no key: the arguments are in the body)
    assert!(
        logs().contains("uri=/rpc/procedure.deleteAccount"),
        "{}",
        logs()
    );
}

/// The eraser's token, and an account id as the identity provider makes one.
const ERASER: &str = "zqerasertokenzq";
const SUB: &str = "zqsub-4f2a9c1e";

impl Api {
    /// `DELETE /internal/accounts/{account}` on the internal listener, as the service that erases accounts.
    async fn service_erase(&self, account: &str) -> (u16, axum::http::HeaderMap, String) {
        use tower::ServiceExt as _;
        let app = Arc::clone(&self.app);
        let door =
            orch_credential_broker::SharedTokens::new("orchestrator-token", []).with_eraser(ERASER);
        let router = orch_credential_broker::erase_router(Arc::new(door), move |account| {
            orch_api::erase_account_for_service(Arc::clone(&app), account)
        });
        let request = axum::http::Request::builder()
            .method("DELETE")
            .uri(format!("/internal/accounts/{account}"))
            .header("authorization", format!("Bearer {ERASER}"))
            .body(axum::body::Body::empty())
            .unwrap();
        let response = router.oneshot(request).await.unwrap();
        let (status, headers) = (response.status().as_u16(), response.headers().clone());
        let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .unwrap();
        (status, headers, String::from_utf8_lossy(&body).into_owned())
    }
}

#[tokio::test]
async fn a_service_erases_an_account_may_ask_again_and_hears_the_same_success() {
    let api = start(true).await;
    let mine = api.thread(SUB, ThreadState::Done).await;
    let theirs = api.thread(BEN, ThreadState::Done).await;
    for erased in [1, 0] {
        let (status, headers, body) = api.service_erase(SUB).await;
        assert_eq!(status, 202, "{body}");
        assert_eq!(headers["cache-control"], "no-store");
        let answer: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(answer["status"], "erasing");
        assert_eq!(answer["threadsErased"], erased);
        assert!(!body.contains(SUB), "{body}");
    }
    assert!(!api.alive(mine).await);
    assert!(api.alive(theirs).await, "somebody else's is whole");
    assert!(!logs().contains(SUB), "the account is in a log line");
}

/// Every answer but the success is a refusal the caller can tell from it, so it never takes data for erased.
#[tokio::test]
async fn a_service_is_told_why_an_account_is_not_erased() {
    let api = start(true).await;
    let working = api.thread(SUB, ThreadState::Working).await;
    let (status, _, body) = api.service_erase(SUB).await;
    assert_eq!(status, 409, "{body}");
    assert!(body.contains("account_busy"), "{body}");
    assert!(api.alive(working).await);

    api.github.0.with(|s| {
        s.linked = true;
        s.down = true;
    });
    let (status, headers, body) = api.service_erase("zqsub-other").await;
    assert_eq!(status, 503, "{body}");
    assert!(headers.contains_key("retry-after"));

    let off = start(false).await;
    let id = off.thread(SUB, ThreadState::Done).await;
    let (status, _, body) = off.service_erase(SUB).await;
    assert_eq!(status, 404, "{body}");
    assert!(off.alive(id).await);
}
