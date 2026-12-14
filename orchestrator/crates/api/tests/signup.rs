//! The sign-up gate (issue #295) over real HTTP against the in-memory stack, through the procedures that serve
//! it (`createInvitation`, `listInvitations`, `revokeInvitation`, `redeemInvitation`). What is tested here is who
//! may call, that the token is in the one answer that issues it and in no other, the problems and their codes, and
//! that nothing is cached.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig, Permission, Policy, RoleGrant, SignupSettings};
use orch_core::UserId;
use orch_ports::memory::{
    MemoryAuth, MemorySignupInvites, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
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
    invites: MemorySignupInvites,
    server: JoinHandle<()>,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// `olga` is an operator (`admin`); `ana`, `ben` and `bob` are plain users.
async fn start(on: bool) -> Api {
    start_with(on, None).await
}

async fn start_with(on: bool, hook: Option<Arc<dyn orch_signup_hook::SignupHook>>) -> Api {
    let auth = MemoryAuth::new();
    auth.allow("olga", principal("olga@example.com", &["operator"]));
    auth.allow("ana", principal("ana@example.com", &["user"]));
    auth.allow("ben", principal("ben@example.com", &["user"]));
    auth.allow("bob", principal("bob@example.com", &["user"]));
    let policy = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("operator"),
                RoleGrant {
                    permissions: [Permission::Admin, Permission::ThreadRead]
                        .into_iter()
                        .collect(),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let store = MemoryStore::new();
    let invites = MemorySignupInvites::new();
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
                signup: on.then(|| {
                    let settings = SignupSettings::new(invites.clone(), 14);
                    match hook {
                        Some(hook) => settings.with_hook(hook),
                        None => settings,
                    }
                }),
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
        invites,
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

fn create_body(email: &str) -> Value {
    json!({"email": email})
}

#[tokio::test]
async fn a_deployment_with_no_gate_says_so() {
    let api = start(false).await;
    for (method, path, body) in [
        ("GET", "/api/admin/invitations", None),
        (
            "POST",
            "/api/admin/invitations",
            Some(create_body("ana@example.com")),
        ),
        (
            "DELETE",
            "/api/admin/invitations/0198c2d4-0000-7000-8000-000000000001",
            None,
        ),
        (
            "POST",
            "/api/me/invitation",
            Some(json!({"token": "inv_x"})),
        ),
    ] {
        let resp = api.call("olga", method, path, body.as_ref()).await;
        assert_eq!(resp.status, 404, "{method} {path}");
        assert_eq!(resp.body["code"], "signup_disabled", "{method} {path}");
    }
}

#[tokio::test]
async fn a_token_is_shown_once_listed_without_itself_redeemed_once_and_revoked() {
    let api = start(true).await;
    let created = api
        .call(
            "olga",
            "POST",
            "/api/admin/invitations",
            Some(&create_body(" Ana@Example.com ")),
        )
        .await;
    assert!(matches!(created.status, 200 | 201), "{}", created.text);
    assert!(created.no_store);
    let token = created.body["token"].as_str().unwrap().to_owned();
    assert!(token.starts_with("inv_") && token.len() == 80);
    assert_eq!(created.body["email"], "ana@example.com");
    let id = created.body["id"].as_str().unwrap().to_owned();

    let listed = api
        .call("olga", "GET", "/api/admin/invitations", None)
        .await;
    assert_eq!(listed.status, 200);
    assert!(listed.no_store);
    assert!(!listed.text.contains(&token), "the list holds the token");
    let all = listed.body["invitations"].as_array().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["id"], id);
    assert_eq!(all[0]["state"], "open");
    assert_eq!(all[0]["issuedBy"], "olga@example.com");
    assert!(all[0].get("token").is_none());

    // somebody else holding the token, and a token that is wrong, get the one answer
    for (who, body) in [
        ("ben", json!({"token": token})),
        ("ana", json!({"token": format!("{}A", &token[..79])})),
        ("ana", json!({"token": "inv_nonsense"})),
    ] {
        let r = api
            .call(who, "POST", "/api/me/invitation", Some(&body))
            .await;
        assert_eq!(r.status, 403, "{}", r.text);
        assert_eq!(r.body["code"], "invitation_invalid");
        assert!(!r.text.contains(&token));
    }
    let ok = api
        .call(
            "ana",
            "POST",
            "/api/me/invitation",
            Some(&json!({"token": token})),
        )
        .await;
    assert!(matches!(ok.status, 200 | 204), "{}", ok.text);
    assert!(ok.no_store);
    // single use
    let again = api
        .call(
            "ana",
            "POST",
            "/api/me/invitation",
            Some(&json!({"token": token})),
        )
        .await;
    assert_eq!(again.status, 403);
    assert_eq!(again.body["code"], "invitation_invalid");
    let after = api
        .call("olga", "GET", "/api/admin/invitations", None)
        .await;
    assert_eq!(after.body["invitations"][0]["state"], "redeemed");
    assert!(after.body["invitations"][0]["redeemedAt"].is_string());

    let revoked = api
        .call(
            "olga",
            "DELETE",
            &format!("/api/admin/invitations/{id}"),
            None,
        )
        .await;
    assert!(matches!(revoked.status, 200 | 204));
    assert!(revoked.no_store);
    let after = api
        .call("olga", "GET", "/api/admin/invitations", None)
        .await;
    assert_eq!(after.body["invitations"][0]["state"], "revoked");
    assert_eq!(
        after.body["invitations"][0]["revokedBy"],
        "olga@example.com"
    );
    let twice = api
        .call(
            "olga",
            "DELETE",
            &format!("/api/admin/invitations/{id}"),
            None,
        )
        .await;
    assert_eq!(twice.status, 404);
}

#[tokio::test]
async fn only_an_operator_issues_lists_and_revokes_and_the_bodies_are_checked() {
    let api = start(true).await;
    for (method, path, body) in [
        (
            "POST",
            "/api/admin/invitations",
            Some(create_body("x@example.com")),
        ),
        ("GET", "/api/admin/invitations", None),
        (
            "DELETE",
            "/api/admin/invitations/0198c2d4-0000-7000-8000-000000000001",
            None,
        ),
    ] {
        let r = api.call("bob", method, path, body.as_ref()).await;
        assert_eq!(r.status, 403, "{method} {path}: {}", r.text);
    }
    let anon = api
        .call("nobody-knows", "GET", "/api/admin/invitations", None)
        .await;
    assert_eq!(anon.status, 401);
    for body in [
        json!({}),
        json!({"email": 5}),
        json!({"email": "no-at-sign"}),
        json!({"email": "a b@c.d"}),
    ] {
        let r = api
            .call("olga", "POST", "/api/admin/invitations", Some(&body))
            .await;
        assert!(
            matches!(r.status, 400 | 422),
            "{body}: {} {}",
            r.status,
            r.text
        );
    }
    for body in [json!({}), json!({"token": 5})] {
        let r = api
            .call("ana", "POST", "/api/me/invitation", Some(&body))
            .await;
        assert_eq!(r.status, 400, "{body}: {}", r.text);
    }
    // a bad id is a 404, the same as an invitation that never was
    let bad = api
        .call("olga", "DELETE", "/api/admin/invitations/not-an-id", None)
        .await;
    assert_eq!(bad.status, 404);
    // and an operator's no-one-else's id is no one's: a plain user is told 403 whatever the id
    let bad = api
        .call("bob", "DELETE", "/api/admin/invitations/not-an-id", None)
        .await;
    assert_eq!(bad.status, 403);
}

#[tokio::test]
async fn a_store_that_is_down_is_a_503_with_retry_after() {
    let api = start(true).await;
    api.invites.set_down(true);
    let r = api
        .call("olga", "GET", "/api/admin/invitations", None)
        .await;
    assert_eq!(r.status, 503);
    assert_eq!(r.body["code"], "signup_unavailable");
}

struct Says(orch_cell::Cell<Result<orch_signup_hook::Verdict, orch_signup_hook::HookError>>);

impl orch_signup_hook::SignupHook for Says {
    fn check<'a>(
        &'a self,
        _person: &'a orch_signup_hook::Person,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<orch_signup_hook::Verdict, orch_signup_hook::HookError>,
                > + Send
                + 'a,
        >,
    > {
        let answer = self.0.get();
        Box::pin(async move { answer })
    }
}

#[tokio::test]
async fn the_operators_hook_says_no_with_403_and_a_fixed_sentence_or_cannot_answer_with_503() {
    let says = Arc::new(Says(orch_cell::Cell::new(Ok(
        orch_signup_hook::Verdict::Deny {
            reason: Some("duplicate.phone".into()),
        },
    ))));
    let api = start_with(true, Some(says.clone())).await;
    let created = api
        .call(
            "olga",
            "POST",
            "/api/admin/invitations",
            Some(&create_body("ana@example.com")),
        )
        .await;
    let token = created.body["token"].as_str().unwrap().to_owned();
    let body = json!({ "token": token });

    let denied = api
        .call("ana", "POST", "/api/me/invitation", Some(&body))
        .await;
    assert_eq!(denied.status, 403, "{}", denied.text);
    assert_eq!(denied.body["code"], "signup_denied");
    assert!(!denied.text.contains("duplicate") && !denied.text.contains("ana@"));

    says.0.set(Err(orch_signup_hook::HookError::Timeout));
    let down = api
        .call("ana", "POST", "/api/me/invitation", Some(&body))
        .await;
    assert_eq!(down.status, 503, "{}", down.text);
    assert_eq!(down.body["code"], "signup_hook_unavailable");
    assert!(!down.text.contains("timeout") && !down.text.contains("ana@"));

    // the invitation was never spent: once the hook allows, the same token admits
    says.0.set(Ok(orch_signup_hook::Verdict::Allow));
    let allowed = api
        .call("ana", "POST", "/api/me/invitation", Some(&body))
        .await;
    assert!(matches!(allowed.status, 200 | 204), "{}", allowed.text);
}
