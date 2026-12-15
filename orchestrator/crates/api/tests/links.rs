//! The links of a person's external accounts (ADR 0064) over real HTTP against the in-memory stack, through
//! the procedures that serve them (`listMyLinks`, `startGithubLink`, `completeGithubLink`, `deleteGithubLink`).
//! The flow behind is a double: what is tested here is who may call, what each answer says, that a code or a
//! state is never echoed, and that no answer is cached.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig, LinkSettings, Permission, Policy, RoleGrant};
use orch_cell::Cell;
use orch_core::UserId;
use orch_ports::memory::{MemoryAuth, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{
    AccountLink, ExternalId, ExternalLogin, FixedRegistry, LinkFlow, LinkFlowError, LinkProvider,
    LinkRemoved, LinkStart, LinkState, NoModel, PortSet, Principal, Role, SystemClock,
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

const CODE: &str = "test-only-one-time-code";
const STATE: &str = "test-only-state-0123456789";

#[derive(Default)]
struct Script {
    asked: Vec<String>,
    refuse: Option<fn() -> LinkFlowError>,
    linked: bool,
}

#[derive(Clone, Default)]
struct Double(Arc<Cell<Script>>);

fn octocat(owner: &UserId) -> AccountLink {
    let at = jiff::Timestamp::from_second(1_800_000_000).unwrap();
    AccountLink::from_stored(
        owner.clone(),
        LinkProvider::GitHub,
        ExternalId::new(583_231),
        ExternalLogin::new("octocat").unwrap(),
        LinkState::Linked,
        at,
        at,
    )
}

impl Double {
    fn answer<T>(&self, asked: String, ok: T) -> Result<T, LinkFlowError> {
        self.0.with(|s| {
            s.asked.push(asked);
            match s.refuse {
                Some(refuse) => Err(refuse()),
                None => Ok(ok),
            }
        })
    }
}

impl LinkFlow for Double {
    fn providers(&self) -> Vec<LinkProvider> {
        vec![LinkProvider::GitHub]
    }

    async fn status(
        &self,
        owner: &UserId,
        _: LinkProvider,
    ) -> Result<Option<AccountLink>, LinkFlowError> {
        let linked = self.0.with(|s| s.linked);
        self.answer("status".to_owned(), linked.then(|| octocat(owner)))
    }

    async fn begin(
        &self,
        _: &UserId,
        _: LinkProvider,
        redirect_uri: &str,
        now: jiff::Timestamp,
    ) -> Result<LinkStart, LinkFlowError> {
        self.answer(
            format!("begin {redirect_uri}"),
            LinkStart {
                authorize_url: "https://github.example.test/login/oauth/authorize?state=x"
                    .to_owned(),
                expires_at: now,
            },
        )
    }

    async fn complete(
        &self,
        owner: &UserId,
        _: LinkProvider,
        code: &str,
        state: &str,
        _: jiff::Timestamp,
    ) -> Result<AccountLink, LinkFlowError> {
        self.answer(format!("complete {code} {state}"), octocat(owner))
    }

    async fn unlink(
        &self,
        _: &UserId,
        _: LinkProvider,
        force: bool,
        _: jiff::Timestamp,
    ) -> Result<LinkRemoved, LinkFlowError> {
        self.answer(
            format!("unlink {force}"),
            LinkRemoved {
                revoked_at_provider: !force,
            },
        )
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
    no_store: bool,
    body: Value,
    text: String,
}

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    double: Double,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `ana` holds `account.link`; `bob` is a user without it.
async fn start(linking: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("ana", principal("ana@example.com", &["user", "linker"]));
    auth.allow("bob", principal("bob@example.com", &["user"]));
    let double = Double::default();
    let policy = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("linker"),
                RoleGrant {
                    permissions: [Permission::AccountLink].into_iter().collect(),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let directory = AgentDirectory::new(vec![]);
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
                links: linking.then(|| LinkSettings::new(Arc::new(double.clone()))),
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
        double,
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
        Resp {
            status,
            no_store,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    fn asked(&self) -> Vec<String> {
        self.double.0.with(|s| s.asked.clone())
    }

    fn refuse(&self, refuse: fn() -> LinkFlowError) {
        self.double.0.with(|s| s.refuse = Some(refuse));
    }
}

fn redirect() -> Value {
    json!({ "redirectUri": "https://chat.example.test/settings/connections/github" })
}

fn complete_body() -> Value {
    json!({ "code": CODE, "state": STATE })
}

#[tokio::test]
async fn a_deployment_that_links_nothing_says_so_and_opens_no_route() {
    let api = start(false).await;
    let listed = api.call("ana", "GET", "/api/me/links", None).await;
    assert_eq!(listed.status, 200);
    assert!(listed.no_store);
    assert_eq!(
        listed.body,
        json!({"github": {"available": false, "state": "unlinked"}})
    );
    for (method, path, body) in [
        ("POST", "/api/me/links/github", Some(redirect())),
        (
            "POST",
            "/api/me/links/github/complete",
            Some(complete_body()),
        ),
        ("DELETE", "/api/me/links/github", None),
    ] {
        let resp = api.call("ana", method, path, body.as_ref()).await;
        assert_eq!(resp.status, 404, "{method} {path}");
    }
}

#[tokio::test]
async fn the_listing_is_the_callers_and_needs_no_permission() {
    let api = start(true).await;
    let none = api.call("bob", "GET", "/api/me/links", None).await;
    assert_eq!(none.status, 200);
    assert_eq!(
        none.body,
        json!({"github": {"available": true, "state": "unlinked"}})
    );
    api.double.0.with(|s| s.linked = true);
    let linked = api.call("bob", "GET", "/api/me/links", None).await;
    assert_eq!(
        linked.body,
        json!({"github": {
            "available": true, "state": "linked", "id": 583_231, "login": "octocat",
            "linkedAt": "2027-01-15T08:00:00Z"
        }})
    );
    assert!(linked.no_store);
}

#[tokio::test]
async fn starting_needs_account_link() {
    let api = start(true).await;
    let refused = api
        .call("bob", "POST", "/api/me/links/github", Some(&redirect()))
        .await;
    assert_eq!(refused.status, 403);
    assert!(api.asked().is_empty());
    let started = api
        .call("ana", "POST", "/api/me/links/github", Some(&redirect()))
        .await;
    assert!(matches!(started.status, 200 | 201), "{}", started.text);
    assert!(started.no_store);
    assert!(
        started.body["authorizeUrl"]
            .as_str()
            .unwrap()
            .starts_with("https://github.example.test/")
    );
    assert!(started.body["expiresAt"].is_string());
}

#[tokio::test]
async fn starting_is_limited_per_person() {
    let api = start(true).await;
    let mut limited = None;
    for _ in 0..12 {
        let resp = api
            .call("ana", "POST", "/api/me/links/github", Some(&redirect()))
            .await;
        if resp.status == 429 {
            limited = Some(resp);
            break;
        }
    }
    let limited = limited.expect("ten a minute, then 429");
    assert_eq!(limited.body["code"], "rate_limited");
    // another person has a bucket of their own
    let other = api
        .call("bob", "POST", "/api/me/links/github", Some(&redirect()))
        .await;
    assert_eq!(other.status, 403);
}

#[tokio::test]
async fn a_redirect_that_is_not_listed_is_422_with_its_code() {
    let api = start(true).await;
    api.refuse(|| LinkFlowError::RedirectNotListed);
    let resp = api
        .call("ana", "POST", "/api/me/links/github", Some(&redirect()))
        .await;
    assert_eq!(resp.status, 422);
    assert!(resp.text.contains("redirect_not_listed"), "{}", resp.text);
}

#[tokio::test]
async fn completing_links_and_needs_no_permission() {
    let api = start(true).await;
    let resp = api
        .call(
            "bob",
            "POST",
            "/api/me/links/github/complete",
            Some(&complete_body()),
        )
        .await;
    assert_eq!(resp.status, 200, "{}", resp.text);
    assert!(resp.no_store);
    assert_eq!(resp.body["state"], "linked");
    assert_eq!(resp.body["login"], "octocat");
    assert_eq!(api.asked(), [format!("complete {CODE} {STATE}")]);
}

#[tokio::test]
async fn the_refusals_of_the_flow_have_their_status_and_code_and_echo_no_value() {
    for (refuse, status, code) in [
        (
            (|| LinkFlowError::UnknownFlow) as fn() -> LinkFlowError,
            404,
            "unknown_flow",
        ),
        (|| LinkFlowError::AccountTaken, 409, "account_taken"),
        (|| LinkFlowError::NoRefreshToken, 422, "no_refresh_token"),
        (
            || LinkFlowError::AuthorizationRefused,
            422,
            "authorization_refused",
        ),
        (
            || LinkFlowError::ProviderUnavailable,
            503,
            "provider_unavailable",
        ),
        (
            || LinkFlowError::Unavailable {
                detail: "the store of account links is unavailable",
            },
            503,
            "links_unavailable",
        ),
    ] {
        let api = start(true).await;
        api.refuse(refuse);
        let resp = api
            .call(
                "ana",
                "POST",
                "/api/me/links/github/complete",
                Some(&complete_body()),
            )
            .await;
        assert_eq!(resp.status, status, "{code}: {}", resp.text);
        assert!(resp.text.contains(code), "{code}: {}", resp.text);
        assert!(
            !resp.text.contains(CODE) && !resp.text.contains(STATE),
            "{}",
            resp.text
        );
        assert!(!resp.text.contains("ana@example.com"), "{}", resp.text);
    }
}

#[tokio::test]
async fn a_body_that_is_not_the_contract_is_refused_without_quoting_a_value() {
    let api = start(true).await;
    for body in [
        json!({ CODE: STATE }),
        json!({ "code": 7, "state": STATE }),
        json!({ "state": STATE }),
        json!({ "code": CODE }),
    ] {
        let resp = api
            .call("ana", "POST", "/api/me/links/github/complete", Some(&body))
            .await;
        assert_eq!(resp.status, 400, "{body}: {}", resp.text);
        assert!(
            !resp.text.contains(CODE) && !resp.text.contains(STATE),
            "{}",
            resp.text
        );
    }
    assert!(api.asked().is_empty());
}

#[tokio::test]
async fn unlinking_needs_no_permission_and_force_is_a_query() {
    let api = start(true).await;
    let plain = api
        .call("bob", "DELETE", "/api/me/links/github", None)
        .await;
    assert_eq!(plain.status, 200, "{}", plain.text);
    assert_eq!(plain.body, json!({"revokedAtGitHub": true}));
    assert!(plain.no_store);
    let forced = api
        .call("bob", "DELETE", "/api/me/links/github?force=true", None)
        .await;
    assert_eq!(forced.body, json!({"revokedAtGitHub": false}));
    assert_eq!(api.asked(), ["unlink false", "unlink true"]);
    api.refuse(|| LinkFlowError::ProviderUnavailable);
    let down = api
        .call("bob", "DELETE", "/api/me/links/github", None)
        .await;
    assert_eq!(down.status, 503);
}

#[tokio::test]
async fn nothing_is_answered_without_a_signed_in_person() {
    let api = start(true).await;
    let resp = api.call("nobody", "GET", "/api/me/links", None).await;
    assert_eq!(resp.status, 401);
}
