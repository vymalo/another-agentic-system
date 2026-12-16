//! The roles of an API key over real HTTP (draft ADR amendment to ADR 0083, S2 of the design "API key roles and
//! schedule binding"): `roles` is `snapshot` (the default) or `follow` at `createApiKey`; the listing and the
//! created key say `rolesMode`; a `follow` key acts with its maker's current roles; a `follow` key whose maker
//! was not seen lately is the same 401 as a revoked key; a deployment that reads no roles answers 422
//! `follow_roles_unavailable`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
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

fn principal(roles: &[&str]) -> Principal {
    Principal {
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new("ana@example.com"))
    }
}

struct Api {
    base: String,
    client: orch_rpc::testing::Client,
    auth: MemoryAuth,
    roles: MemoryPersonRoles,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

struct Resp {
    status: u16,
    body: Value,
    text: String,
    www_authenticate: Vec<String>,
}

async fn start(reads_roles: bool) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("ana", principal(&["reader", "writer"]));
    let grant = |permissions: &[Permission]| RoleGrant {
        permissions: permissions.iter().copied().collect(),
        ..RoleGrant::none()
    };
    let policy = Policy::new(
        BTreeMap::from([
            (
                Role::new("reader"),
                grant(&[
                    Permission::ApiKeyCreate,
                    Permission::ThreadRead,
                    Permission::AgentRead,
                ]),
            ),
            (Role::new("writer"), grant(&[Permission::ThreadWrite])),
        ]),
        None,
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
                auth: auth.clone(),
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig {
                policy,
                api_keys: Some(ApiKeySettings::new(MemoryApiKeys::new())),
                person_roles: reads_roles.then(|| PersonRolesSettings::new(roles.clone(), 168)),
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
        auth,
        roles,
        server,
    }
}

impl Api {
    async fn call(&self, bearer: &str, method: &str, path: &str, body: Option<&Value>) -> Resp {
        let mut req = self
            .client
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .bearer_auth(bearer);
        if let Some(body) = body {
            req = req.json(body);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        let www_authenticate = resp
            .headers()
            .get_all("www-authenticate")
            .iter()
            .map(|v| v.to_str().unwrap().to_owned())
            .collect();
        let bytes = resp.bytes().await.unwrap();
        Resp {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            text: String::from_utf8_lossy(&bytes).into_owned(),
            www_authenticate,
        }
    }

    async fn make(&self, extra: Value) -> Resp {
        let mut body =
            json!({"name": "CI", "scopes": ["thread.read", "thread.write"], "expiresInDays": 7});
        if let (Some(body), Some(extra)) = (body.as_object_mut(), extra.as_object()) {
            body.extend(extra.clone());
        }
        self.call("ana", "POST", "/api/me/api-keys", Some(&body))
            .await
    }
}

fn roles_of(me: &Resp) -> Vec<String> {
    me.body["roles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn the_default_is_a_snapshot_and_the_answer_and_the_listing_say_so() {
    let api = start(true).await;
    let made = api.make(json!({})).await;
    assert!(matches!(made.status, 200 | 201), "{}", made.text);
    assert_eq!(made.body["rolesMode"], "snapshot");
    let follow = api.make(json!({"roles": "follow"})).await;
    assert!(matches!(follow.status, 200 | 201), "{}", follow.text);
    assert_eq!(follow.body["rolesMode"], "follow");
    let listed = api.call("ana", "GET", "/api/me/api-keys", None).await;
    let modes: Vec<&str> = listed.body["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["rolesMode"].as_str().unwrap())
        .collect();
    assert_eq!(modes, ["follow", "snapshot"]);
    // the limit after which a followed maker's keys stop: the default of the deployment's settings
    assert_eq!(listed.body["followRolesMaxAgeHours"], 168);
}

#[tokio::test]
async fn the_listing_names_no_limit_where_the_deployment_reads_no_roles() {
    let api = start(false).await;
    let listed = api.call("ana", "GET", "/api/me/api-keys", None).await;
    assert_eq!(listed.status, 200, "{}", listed.text);
    assert!(listed.body.get("followRolesMaxAgeHours").is_none());
}

#[tokio::test]
async fn a_word_that_is_no_mode_is_a_bad_request() {
    let api = start(true).await;
    for bad in [json!("Follow"), json!(""), json!(1), json!(true)] {
        let made = api.make(json!({"roles": bad})).await;
        assert_eq!(made.status, 400, "{}", made.text);
    }
}

#[tokio::test]
async fn follow_is_422_where_the_deployment_reads_no_roles() {
    let api = start(false).await;
    let made = api.make(json!({"roles": "follow"})).await;
    assert_eq!(made.status, 422, "{}", made.text);
    assert_eq!(made.body["code"], "follow_roles_unavailable");
    assert!(!made.text.contains("ak_"));
    assert!(matches!(
        api.make(json!({"roles": "snapshot"})).await.status,
        200 | 201
    ));
}

#[tokio::test]
async fn a_snapshot_key_keeps_its_roles_and_a_follow_key_loses_one_at_the_makers_next_call() {
    let api = start(true).await;
    let snapshot = api.make(json!({"roles": "snapshot"})).await.body["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let follow = api.make(json!({"roles": "follow"})).await.body["key"]
        .as_str()
        .unwrap()
        .to_owned();
    for key in [&snapshot, &follow] {
        let me = api.call(key, "GET", "/api/me", None).await;
        assert_eq!(me.status, 200, "{}", me.text);
        assert_eq!(roles_of(&me), ["reader", "writer"]);
    }
    // the maker loses `writer`, and calls again with their own token
    api.auth.allow("ana", principal(&["reader"]));
    assert_eq!(api.call("ana", "GET", "/api/me", None).await.status, 200);
    let me = api.call(&snapshot, "GET", "/api/me", None).await;
    assert_eq!(
        roles_of(&me),
        ["reader", "writer"],
        "a snapshot key keeps its roles"
    );
    let me = api.call(&follow, "GET", "/api/me", None).await;
    assert_eq!(roles_of(&me), ["reader"], "a follow key follows");
    // a key's own request does not refresh the roles it reads
    let seen = api
        .roles
        .current(&UserId::new("ana@example.com"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(seen.roles, ["reader"]);
}

#[tokio::test]
async fn a_follow_key_with_no_record_or_an_old_one_is_the_401_of_a_revoked_key() {
    let api = start(true).await;
    let revoked = api.make(json!({"roles": "follow"})).await;
    let (revoked_key, revoked_id) = (
        revoked.body["key"].as_str().unwrap().to_owned(),
        revoked.body["id"].as_str().unwrap().to_owned(),
    );
    let gone = api
        .call(
            "ana",
            "DELETE",
            &format!("/api/me/api-keys/{revoked_id}"),
            None,
        )
        .await;
    assert!(matches!(gone.status, 200 | 204));
    let refused = api.call(&revoked_key, "GET", "/api/me", None).await;
    assert_eq!(refused.status, 401);

    let follow = api.make(json!({"roles": "follow"})).await.body["key"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(api.call(&follow, "GET", "/api/me", None).await.status, 200);
    let ana = UserId::new("ana@example.com");
    // no record
    api.roles.erase_person(&ana).await.unwrap();
    let none = api.call(&follow, "GET", "/api/me", None).await;
    assert_eq!(none.status, 401);
    assert_eq!(none.body, refused.body, "the same body as a revoked key");
    assert_eq!(none.www_authenticate, refused.www_authenticate);
    // a record eight days old
    let now = Timestamp::now();
    api.roles
        .record(
            &ana,
            &["reader".to_owned(), "writer".to_owned()],
            now - SignedDuration::from_hours(24 * 8),
            now + SignedDuration::from_hours(1),
        )
        .await
        .unwrap();
    let old = api.call(&follow, "GET", "/api/me", None).await;
    assert_eq!(old.status, 401);
    assert_eq!(old.body, refused.body);
    assert_eq!(old.www_authenticate, refused.www_authenticate);
}
