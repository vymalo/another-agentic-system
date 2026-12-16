//! The roles a person was last seen with (draft ADR amendment to ADR 0083, S1 of the design "API key roles and
//! schedule binding"), over real HTTP through the real router: a request on a person's own token records its
//! roles; a request on an API key never does; a credential that carries no roles never does; a store that is
//! down does not fail the request; a deployment that keeps none answers as before.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{
    AgentDirectory, ApiKeySettings, App, AppConfig, Permission, PersonRolesSettings, Policy,
    RoleGrant,
};
use orch_core::UserId;
use orch_ports::memory::{
    MemoryApiKeys, MemoryAuth, MemoryPersonRoles, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{FixedRegistry, NoModel, PersonRoles as _, PortSet, Principal, Role, SystemClock};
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

fn principal(email: &str, roles: &[&str]) -> Principal {
    Principal {
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new(email))
    }
}

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    roles: MemoryPersonRoles,
    app: Arc<App<Stack>>,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn start(keeps_roles: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("ana", principal("ana@example.com", &["maker"]));
    // a credential that carries no roles, as the proxy header does
    auth.allow("plain", principal("plain@example.com", &[]));
    let policy = Policy::new(
        BTreeMap::from([(
            Role::new("maker"),
            RoleGrant {
                permissions: [
                    Permission::ApiKeyCreate,
                    Permission::ThreadRead,
                    Permission::AgentRead,
                ]
                .into_iter()
                .collect(),
                ..RoleGrant::none()
            },
        )]),
        Some(Role::new("maker")),
    )
    .unwrap();
    let roles = MemoryPersonRoles::new();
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
                api_keys: Some(ApiKeySettings::new(MemoryApiKeys::new())),
                person_roles: keeps_roles.then(|| PersonRolesSettings::new(roles.clone(), 168)),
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
        roles,
        app,
        server,
    }
}

impl Api {
    async fn call(
        &self,
        bearer: &str,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> (u16, Value) {
        let mut req = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(bearer);
        if let Some(body) = body {
            req = req.json(body);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        let bytes = resp.bytes().await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }
}

fn ana() -> UserId {
    UserId::new("ana@example.com")
}

#[tokio::test]
async fn a_request_on_a_persons_own_token_records_its_roles() {
    let api = start(true).await;
    assert!(api.roles.current(&ana()).await.unwrap().is_none());
    let (status, _) = api.call("ana", "GET", "/api/me/api-keys", None).await;
    assert_eq!(status, 200);
    let seen = api.roles.current(&ana()).await.unwrap().expect("recorded");
    assert_eq!(seen.roles, ["maker"]);
}

#[tokio::test]
async fn a_request_on_a_key_never_records_and_one_with_no_roles_never_does() {
    let api = start(true).await;
    // the key is made in the application, so that no request of its maker's own token has recorded anything
    let created = api
        .app
        .create_api_key(
            &principal("ana@example.com", &["maker"]),
            orch_app::ApiKeyRequest {
                name: "CI".to_owned(),
                scopes: vec!["thread.read".to_owned()],
                expires_in_days: Some(7),
                roles_mode: Default::default(),
            },
        )
        .await
        .unwrap();
    assert!(api.roles.current(&ana()).await.unwrap().is_none());
    let (status, _) = api
        .call(created.secret(), "GET", "/api/me/api-keys", None)
        .await;
    assert_ne!(status, 401, "the key is accepted");
    assert!(
        api.roles.current(&ana()).await.unwrap().is_none(),
        "a key does not refresh its own authority"
    );
    let (status, _) = api.call("plain", "GET", "/api/me/api-keys", None).await;
    assert_eq!(status, 200);
    assert!(
        api.roles
            .current(&UserId::new("plain@example.com"))
            .await
            .unwrap()
            .is_none(),
        "a credential with no roles records nothing"
    );
}

#[tokio::test]
async fn a_store_that_is_down_does_not_fail_the_request() {
    let api = start(true).await;
    api.roles.set_down(true);
    let (status, _) = api.call("ana", "GET", "/api/me/api-keys", None).await;
    assert_eq!(status, 200);
}

#[tokio::test]
async fn a_deployment_that_keeps_none_answers_as_before() {
    let api = start(false).await;
    let (status, _) = api.call("ana", "GET", "/api/me/api-keys", None).await;
    assert_eq!(status, 200);
    assert!(api.roles.current(&ana()).await.unwrap().is_none());
}
