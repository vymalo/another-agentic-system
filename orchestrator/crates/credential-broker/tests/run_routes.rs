//! The broker's internal run routes (ADR 0084 decisions 1, 2, 5 and 6): who may bind, unbind and
//! lease, and the ruled refusals. The broker under the routes is the real [`RunLeaseBroker`] over
//! the memory stores, so the cap, the idempotence and the lease bound are the production ones.

#![allow(clippy::expect_used, reason = "a test that cannot set up should panic")]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use jiff::Timestamp;
use orch_core::{AgentId, Caller, ThreadId};
use orch_credential_broker::{RunLeaseBroker, SharedTokens, THREAD_TOKEN_HEADER, router};
use orch_ports::memory::{MemoryModelCredentials, MemoryRunBindingStore};
use orch_ports::{RunId, RunLeases, ToolSecret};
use orch_thread_token::{Claims, ThreadToolsKeys, mint};
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};
use tower::ServiceExt;

const ORCHESTRATOR: &str = "orchestrator-token";
const INJECTOR: &str = "injector-token";
const METER: &str = "meter-token";
const GATEWAY: &str = "gateway-token";
/// The orchestrator's thread-tools key, which signs the thread tokens the injector and the gateway
/// forward (ADR 0084, amended 2026-12-03).
const THREAD_KEY: &str = "thread-tools-key-of-at-least-32-bytes-for-tests";
/// The thread every run of these tests belongs to.
const THREAD: &str = "0190f0a0-0000-7000-8000-00000000c0de";
/// Another thread.
const OTHER_THREAD: &str = "0190f0a0-0000-7000-8000-00000000beef";
const CODER: &str = "coder-token";
const CHAT: &str = "chat-token";
const MODEL: &str = "model-x";
/// The person: an identity provider's `sub`, the only kind of person the routes answer an account for
/// (ADR 0108).
const PERSON: &str = "4f2a9c1e-0b7d-4c55-9e1a-6d3f8a2b7c10";
/// A person that is an e-mail address, as under `userClaim: email`.
const EMAIL: &str = "person@example.com";

fn tokens() -> SharedTokens {
    SharedTokens::new(
        ORCHESTRATOR,
        [
            (CODER.to_owned(), AgentId("coder".to_owned())),
            (CHAT.to_owned(), AgentId("chat".to_owned())),
        ],
    )
    .with_injector(INJECTOR)
    .with_meter(METER)
    .with_gateway(GATEWAY)
}

fn thread_keys() -> ThreadToolsKeys {
    ThreadToolsKeys::new(SecretString::from(THREAD_KEY.to_owned()), None).expect("keys")
}

/// A thread token of `thread` for `agent`, minted as the orchestrator mints one, with `keys`.
fn thread_token_with(keys: &ThreadToolsKeys, thread: &str, agent: &str) -> String {
    let now = Timestamp::from_second(Timestamp::now().as_second()).expect("now");
    let claims = Claims {
        thread: thread.parse::<ThreadId>().expect("a thread id"),
        job: 1,
        agent: AgentId(agent.to_owned()),
        caller: Caller::Main,
        depth: 0,
        message_id: "message-1".to_owned(),
        issued_at: now,
        expires_at: now + Duration::from_secs(600),
    };
    mint(keys, &claims)
        .expect("mint")
        .expose_secret()
        .to_owned()
}

fn thread_token(thread: &str, agent: &str) -> String {
    thread_token_with(&thread_keys(), thread, agent)
}

fn broker() -> Arc<RunLeaseBroker<MemoryRunBindingStore, MemoryModelCredentials>> {
    let credentials = MemoryModelCredentials::new(BTreeMap::from([(
        MODEL.to_owned(),
        ToolSecret::new("model-bearer"),
    )]));
    Arc::new(RunLeaseBroker::new(
        MemoryRunBindingStore::default(),
        credentials,
    ))
}

fn app() -> (
    Router,
    Arc<RunLeaseBroker<MemoryRunBindingStore, MemoryModelCredentials>>,
) {
    let leases = broker();
    (
        router(leases.clone(), Arc::new(tokens()), Some(thread_keys())),
        leases,
    )
}

fn at(offset: Duration) -> String {
    (Timestamp::now() + offset).to_string()
}

fn bind_body(run: &str, agent: &str, expires_at: &str) -> String {
    json!({
        "run": run,
        "agent": agent,
        "thread": THREAD,
        "person": PERSON,
        "model": MODEL,
        "expiresAt": expires_at,
    })
    .to_string()
}

async fn call(app: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, String) {
    let response = app.clone().oneshot(request).await.expect("a response");
    let status = response.status();
    let headers = response.headers().clone();
    let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
        .await
        .expect("a body");
    (status, headers, String::from_utf8_lossy(&body).into_owned())
}

fn request(method: &str, path: &str, token: Option<&str>, body: Option<String>) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .expect("a request"),
        None => builder.body(Body::empty()).expect("a request"),
    }
}

async fn bind(app: &Router, run: &str, agent: &str, expires_at: &str) -> StatusCode {
    bind_model(app, run, agent, MODEL, expires_at).await
}

/// Binds `run` naming `model` as its endpoint, as a caller that already knows it does.
async fn bind_model(
    app: &Router,
    run: &str,
    agent: &str,
    model: &str,
    expires_at: &str,
) -> StatusCode {
    let body = json!({
        "run": run,
        "agent": agent,
        "thread": THREAD,
        "person": PERSON,
        "model": model,
        "expiresAt": expires_at,
    })
    .to_string();
    call(
        app,
        request("POST", "/internal/runs", Some(ORCHESTRATOR), Some(body)),
    )
    .await
    .0
}

/// A lease lookup with `token`; the injector and the gateway forward a thread token of [`THREAD`]
/// minted for `coder`, as they do for a run of that agent.
async fn lease(app: &Router, run: &str, token: Option<&str>) -> (StatusCode, HeaderMap, String) {
    let forwarded =
        matches!(token, Some(INJECTOR | GATEWAY)).then(|| thread_token(THREAD, "coder"));
    lease_with(app, run, token, forwarded.as_deref()).await
}

/// A lease lookup with `token` and, when given, `thread_token` in [`THREAD_TOKEN_HEADER`].
async fn lease_with(
    app: &Router,
    run: &str,
    token: Option<&str>,
    thread_token: Option<&str>,
) -> (StatusCode, HeaderMap, String) {
    let mut request = request("GET", &format!("/internal/runs/{run}/lease"), token, None);
    if let Some(thread_token) = thread_token {
        request.headers_mut().insert(
            THREAD_TOKEN_HEADER,
            thread_token.parse().expect("a header value"),
        );
    }
    call(app, request).await
}

fn code(body: &str) -> Value {
    serde_json::from_str::<Value>(body).expect("JSON")["code"].clone()
}

async fn account(app: &Router, run: &str, token: Option<&str>) -> (StatusCode, HeaderMap, String) {
    call(
        app,
        request("GET", &format!("/internal/runs/{run}/account"), token, None),
    )
    .await
}

#[tokio::test]
async fn the_meter_gets_the_account_of_a_bound_run_and_no_store() {
    let (app, _) = app();
    bind(&app, "run-m1", "coder", &at(Duration::from_secs(60))).await;
    let (status, headers, body) = account(&app, "run-m1", Some(METER)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        headers
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-store")
    );
    let body: Value = serde_json::from_str(&body).expect("JSON");
    assert_eq!(body, json!({"accountId": PERSON}));
}

#[tokio::test]
async fn the_meter_is_run_not_bound_for_an_unknown_run() {
    let (app, _) = app();
    let (status, _, body) = account(&app, "run-never", Some(METER)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("JSON"),
        json!({"code": "run_not_bound"})
    );
}

#[tokio::test]
async fn the_orchestrator_the_injector_and_every_agent_are_refused_the_account() {
    let (app, _) = app();
    bind(&app, "run-m2", "coder", &at(Duration::from_secs(60))).await;
    for (who, token) in [
        ("the orchestrator", ORCHESTRATOR),
        ("the injector", INJECTOR),
        ("the run's own agent", CODER),
        ("another agent", CHAT),
    ] {
        let (status, _, body) = account(&app, "run-m2", Some(token)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{who}");
        assert!(!body.contains(PERSON), "{who}: {body}");
        assert_eq!(
            serde_json::from_str::<Value>(&body).expect("JSON"),
            json!({"code": "run_not_bound"}),
            "{who}"
        );
    }
}

#[tokio::test]
async fn no_identity_and_a_wrong_token_are_unauthenticated_for_the_account() {
    let (app, _) = app();
    bind(&app, "run-m3", "coder", &at(Duration::from_secs(60))).await;
    for token in [None, Some("not-a-token")] {
        let (status, _, body) = account(&app, "run-m3", token).await;
        // A wrong token is no caller at all, as for the lease route.
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(!body.contains(PERSON), "{body}");
    }
}

#[tokio::test]
async fn the_meter_reads_the_account_and_nothing_else() {
    let (app, _) = app();
    bind(&app, "run-m4", "coder", &at(Duration::from_secs(60))).await;
    // No lease, no bind, no unbind: the meter has one route.
    assert_eq!(
        lease(&app, "run-m4", Some(METER)).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        bind(&app, "run-m5", "coder", &at(Duration::from_secs(60))).await,
        StatusCode::NO_CONTENT
    );
    let body = bind_body("run-m6", "coder", &at(Duration::from_secs(60)));
    let (status, _, _) = call(
        &app,
        request("POST", "/internal/runs", Some(METER), Some(body)),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = call(
        &app,
        request("DELETE", "/internal/runs/run-m4", Some(METER), None),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // The binding is intact after the refused unbind.
    assert_eq!(account(&app, "run-m4", Some(METER)).await.0, StatusCode::OK);
}

#[test]
fn the_route_code_never_logs() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/routes.rs"),
    )
    .expect("the routes' source");
    for mac in [
        "tracing::",
        "info!",
        "warn!",
        "debug!",
        "error!",
        "println!",
        "eprintln!",
    ] {
        assert!(
            !source
                .lines()
                .any(|l| !l.trim_start().starts_with("//") && l.contains(mac)),
            "routes.rs logs with {mac}: the account id must reach nothing but the response"
        );
    }
}

#[tokio::test]
async fn the_injector_gets_the_lease_and_no_store() {
    let (app, _) = app();
    assert_eq!(
        bind(&app, "run-1", "coder", &at(Duration::from_secs(60))).await,
        StatusCode::NO_CONTENT
    );
    let (status, headers, body) = lease(&app, "run-1", Some(INJECTOR)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        headers
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-store")
    );
    let body: Value = serde_json::from_str(&body).expect("JSON");
    assert_eq!(body["token"], "model-bearer");
    assert_eq!(body["accountId"], PERSON, "the lease names the account");
    assert!(body["expiresAt"].is_string());
}

#[tokio::test]
async fn the_account_id_is_in_the_lease_and_in_no_refusal() {
    let (app, _) = app();
    bind(&app, "run-acct", "coder", &at(Duration::from_secs(60))).await;
    // Every refusal of the route is the slug and nothing else: no account id in it.
    for (token, run) in [(CODER, "run-acct"), (INJECTOR, "run-unknown")] {
        let (_, _, body) = lease(&app, run, Some(token)).await;
        assert!(!body.contains(PERSON), "refusal holds the account: {body}");
    }
    // And the lease's Debug, which is what a log line or an error would use, holds neither.
    let broker = broker();
    broker
        .bind(orch_ports::RunBinding {
            run: orch_ports::RunId::new("run-dbg"),
            agent: orch_core::AgentId("coder".to_owned()),
            thread: THREAD.parse().expect("a thread id"),
            person: orch_core::UserId::new("acc-00000000deadbeef"),
            model: Some(MODEL.to_owned()),
            expires_at: Timestamp::now() + Duration::from_secs(60),
        })
        .await
        .expect("bind");
    let lease = broker
        .lease(
            &orch_ports::RunId::new("run-dbg"),
            &orch_ports::RunCaller::Injector,
            Some(&orch_ports::ThreadPass {
                thread: THREAD.parse().expect("a thread id"),
                agent: orch_core::AgentId("coder".to_owned()),
            }),
        )
        .await
        .expect("lease");
    assert_eq!(lease.account().as_str(), "acc-00000000deadbeef");
    let shown = format!("{lease:?}");
    assert!(
        !shown.contains("acc-00000000deadbeef"),
        "Debug holds the account: {shown}"
    );
    assert!(
        !shown.contains("model-bearer"),
        "Debug holds the key: {shown}"
    );
}

#[tokio::test]
async fn a_wrong_caller_with_the_right_run_id_is_run_not_bound() {
    let (app, _) = app();
    assert_eq!(
        bind(&app, "run-2", "coder", &at(Duration::from_secs(60))).await,
        StatusCode::NO_CONTENT
    );
    // An agent holds a real token, and the id, and it is still refused: the run id is not a
    // credential.
    let (status, _, body) = lease(&app, "run-2", Some(CHAT)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("JSON")["code"],
        "run_not_bound"
    );
    // The orchestrator leases: with the injector it is one of the two callers the lookup answers.
    let (status, _, _) = lease(&app, "run-2", Some(ORCHESTRATOR)).await;
    assert_eq!(status, StatusCode::OK);
    // No credential at all is the door's refusal, not the run's.
    let (status, headers, _) = lease(&app, "run-2", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        headers
            .get(header::WWW_AUTHENTICATE)
            .and_then(|v| v.to_str().ok()),
        Some("Bearer")
    );
}

#[tokio::test]
async fn an_agent_is_refused_its_own_runs_lease_and_anothers() {
    let (app, _) = app();
    assert_eq!(
        bind(&app, "run-3a", "coder", &at(Duration::from_secs(60))).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bind(&app, "run-3b", "chat", &at(Duration::from_secs(60))).await,
        StatusCode::NO_CONTENT
    );
    // Its own run included: the binding names the agent, it does not authorise it.
    assert_eq!(
        lease(&app, "run-3a", Some(CODER)).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        lease(&app, "run-3b", Some(CODER)).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        lease(&app, "run-3b", Some(CHAT)).await.0,
        StatusCode::NOT_FOUND
    );
    // The two callers the lookup answers do.
    assert_eq!(
        lease(&app, "run-3a", Some(INJECTOR)).await.0,
        StatusCode::OK
    );
    assert_eq!(
        lease(&app, "run-3b", Some(ORCHESTRATOR)).await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_deleted_binding_is_run_not_bound_and_an_expired_one_is_lease_expired() {
    let (app, leases) = app();
    assert_eq!(
        bind(&app, "run-4", "coder", &at(Duration::from_secs(60))).await,
        StatusCode::NO_CONTENT
    );
    let (status, _, _) = call(
        &app,
        request("DELETE", "/internal/runs/run-4", Some(ORCHESTRATOR), None),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, body) = lease(&app, "run-4", Some(INJECTOR)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("JSON")["code"],
        "run_not_bound"
    );

    assert_eq!(
        bind(&app, "run-5", "coder", &at(Duration::from_secs(60))).await,
        StatusCode::NO_CONTENT
    );
    let (status, _, _) = call(
        &app,
        request("DELETE", "/internal/runs/run-5", Some(ORCHESTRATOR), None),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // A binding whose deadline has passed: bound directly, because the route takes a deadline and
    // the broker caps it but does not refuse a past one (ADR 0084 decision 1 leaves expiry to it).
    leases
        .bind(orch_ports::RunBinding {
            run: RunId::new("run-6"),
            agent: AgentId("coder".to_owned()),
            thread: THREAD.parse().expect("a thread id"),
            person: orch_core::UserId::new(PERSON),
            model: Some(MODEL.to_owned()),
            expires_at: Timestamp::now() - Duration::from_secs(5),
        })
        .await
        .expect("bind a past deadline");
    let (status, _, body) = lease(&app, "run-6", Some(INJECTOR)).await;
    assert_eq!(status, StatusCode::GONE);
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("JSON")["code"],
        "lease_expired"
    );
}

#[tokio::test]
async fn a_lease_never_passes_the_bindings_deadline() {
    let (app, _) = app();
    let deadline = at(Duration::from_secs(5));
    assert_eq!(
        bind(&app, "run-7", "coder", &deadline).await,
        StatusCode::NO_CONTENT
    );
    let (status, _, body) = lease(&app, "run-7", Some(INJECTOR)).await;
    assert_eq!(status, StatusCode::OK);
    let body: Value = serde_json::from_str(&body).expect("JSON");
    let expiry: Timestamp = body["expiresAt"]
        .as_str()
        .expect("a time")
        .parse()
        .expect("RFC 3339");
    let bound: Timestamp = deadline.parse().expect("RFC 3339");
    assert!(
        expiry <= bound,
        "the lease {expiry} passes the binding {bound}"
    );
}

#[tokio::test]
async fn the_same_binding_is_idempotent_and_a_different_one_is_a_conflict() {
    let (app, _) = app();
    let expires_at = at(Duration::from_secs(60));
    assert_eq!(
        bind(&app, "run-8", "coder", &expires_at).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bind(&app, "run-8", "coder", &expires_at).await,
        StatusCode::NO_CONTENT
    );
    let (status, _, body) = call(
        &app,
        request(
            "POST",
            "/internal/runs",
            Some(ORCHESTRATOR),
            Some(bind_body("run-8", "chat", &expires_at)),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("JSON")["code"],
        "run_already_bound"
    );
}

#[tokio::test]
async fn a_run_bound_to_one_endpoint_is_not_re_pointed_to_another() {
    let (app, _) = app();
    let expires_at = at(Duration::from_secs(60));
    assert_eq!(
        bind_model(&app, "run-12", "coder", "model-x", &expires_at).await,
        StatusCode::NO_CONTENT
    );
    // The same run, agent, person and deadline; only the endpoint label differs (ADR 0084, the
    // status note of 2026-11-24: one bind, one endpoint).
    let (status, _, body) = call(
        &app,
        request(
            "POST",
            "/internal/runs",
            Some(ORCHESTRATOR),
            Some(
                json!({
                    "run": "run-12",
                    "agent": "coder",
                    "thread": THREAD,
                    "person": PERSON,
                    "model": "model-y",
                    "expiresAt": expires_at,
                })
                .to_string(),
            ),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("JSON")["code"],
        "run_already_bound"
    );
    // The binding is still the first endpoint's.
    let (status, _, body) = lease(&app, "run-12", Some(INJECTOR)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("JSON")["token"],
        "model-bearer"
    );
}

#[tokio::test]
async fn each_binding_leases_the_credential_of_the_endpoint_the_caller_named() {
    // A deployment with a credential per endpoint, as `models.endpoints.<name>.apiKey` gives it.
    let credentials = MemoryModelCredentials::new(BTreeMap::from([
        ("model-x".to_owned(), ToolSecret::new("bearer-x")),
        ("model-y".to_owned(), ToolSecret::new("bearer-y")),
    ]));
    let leases = Arc::new(RunLeaseBroker::new(
        MemoryRunBindingStore::default(),
        credentials,
    ));
    let app = router(leases, Arc::new(tokens()), Some(thread_keys()));
    let expires_at = at(Duration::from_secs(60));
    assert_eq!(
        bind_model(&app, "run-13", "coder", "model-x", &expires_at).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bind_model(&app, "run-14", "coder", "model-y", &expires_at).await,
        StatusCode::NO_CONTENT
    );
    // The optional `model` of the route is the caller's choice and is kept as sent (ADR 0084
    // decision 1): nothing here re-resolves it.
    for (run, token) in [("run-13", "bearer-x"), ("run-14", "bearer-y")] {
        let (status, _, body) = lease(&app, run, Some(INJECTOR)).await;
        assert_eq!(status, StatusCode::OK, "{run}");
        assert_eq!(
            serde_json::from_str::<Value>(&body).expect("JSON")["token"],
            token,
            "{run}"
        );
    }
}

#[tokio::test]
async fn an_agent_may_not_bind_or_unbind_and_a_bad_body_is_refused() {
    let (app, _) = app();
    let (status, _, body) = call(
        &app,
        request(
            "POST",
            "/internal/runs",
            Some(CODER),
            Some(bind_body("run-9", "coder", &at(Duration::from_secs(60)))),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("JSON")["code"],
        "not_allowed"
    );

    assert_eq!(
        bind(&app, "run-9", "coder", &at(Duration::from_secs(60))).await,
        StatusCode::NO_CONTENT
    );
    let (status, _, _) = call(
        &app,
        request("DELETE", "/internal/runs/run-9", Some(CODER), None),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // The binding is still there: an agent's refusal changed nothing.
    assert_eq!(lease(&app, "run-9", Some(INJECTOR)).await.0, StatusCode::OK);

    for bad in [
        json!({"run": "run-10"}).to_string(),
        json!({"run": "run-10", "agent": "coder", "person": "p", "expiresAt": "tomorrow"})
            .to_string(),
        String::new(),
    ] {
        let (status, _, _) = call(
            &app,
            request(
                "POST",
                "/internal/runs",
                Some(ORCHESTRATOR),
                Some(bad.clone()),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
    }
}

#[tokio::test]
async fn the_routes_are_not_in_the_public_api_document() {
    let document = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/api/chat-api.yaml"),
    )
    .expect("the public API document");
    assert!(
        !document.contains("internal/runs"),
        "the run routes belong to the internal listener only (ADR 0084 decision 5)"
    );
}

#[test]
fn the_readme_lists_the_four_routes() {
    let readme =
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"))
            .expect("the crate README");
    for route in [
        "POST /internal/runs",
        "DELETE /internal/runs/{run}",
        "GET /internal/runs/{run}/lease",
        "GET /internal/runs/{run}/account",
    ] {
        assert!(readme.contains(route), "the README does not list {route}");
    }
}

/// Binds `run` to `person` through the route, as the orchestrator does.
async fn bind_person(app: &Router, run: &str, person: &str) -> StatusCode {
    let body = json!({
        "run": run,
        "agent": "coder",
        "thread": THREAD,
        "person": person,
        "model": MODEL,
        "expiresAt": at(Duration::from_secs(60)),
    })
    .to_string();
    call(
        app,
        request("POST", "/internal/runs", Some(ORCHESTRATOR), Some(body)),
    )
    .await
    .0
}

#[tokio::test]
async fn an_email_person_is_never_answered_as_an_account() {
    let (app, _) = app();
    assert_eq!(
        bind_person(&app, "run-e1", EMAIL).await,
        StatusCode::NO_CONTENT
    );
    for (who, (status, _, body)) in [
        ("the meter", account(&app, "run-e1", Some(METER)).await),
        ("the injector", lease(&app, "run-e1", Some(INJECTOR)).await),
        (
            "the orchestrator",
            lease(&app, "run-e1", Some(ORCHESTRATOR)).await,
        ),
    ] {
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{who}: {body}");
        assert_eq!(
            serde_json::from_str::<Value>(&body).expect("JSON"),
            json!({"code": "account_not_opaque"}),
            "{who}"
        );
        assert!(
            !body.contains('@') && !body.contains("example"),
            "{who}: {body}"
        );
    }
}

#[tokio::test]
async fn a_run_that_ended_is_answered_to_the_meter_and_never_leased() {
    let (app, _) = app();
    assert_eq!(
        bind_person(&app, "run-t1", PERSON).await,
        StatusCode::NO_CONTENT
    );
    let (status, _, _) = call(
        &app,
        request("DELETE", "/internal/runs/run-t1", Some(ORCHESTRATOR), None),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, body) = account(&app, "run-t1", Some(METER)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("JSON"),
        json!({"accountId": PERSON}),
        "the tombstone answers the same id"
    );
    assert_eq!(
        lease(&app, "run-t1", Some(INJECTOR)).await.0,
        StatusCode::NOT_FOUND,
        "no credential outlives the job"
    );
}

#[tokio::test]
async fn a_run_ended_past_the_bound_is_run_not_bound() {
    let credentials = MemoryModelCredentials::new(BTreeMap::new());
    let leases = Arc::new(
        RunLeaseBroker::new(MemoryRunBindingStore::default(), credentials)
            .with_tombstone_retention(Duration::ZERO),
    );
    let app = router(leases, Arc::new(tokens()), Some(thread_keys()));
    assert_eq!(
        bind_person(&app, "run-t2", PERSON).await,
        StatusCode::NO_CONTENT
    );
    let (status, _, _) = call(
        &app,
        request("DELETE", "/internal/runs/run-t2", Some(ORCHESTRATOR), None),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, body) = account(&app, "run-t2", Some(METER)).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test]
async fn the_injector_is_lent_nothing_without_the_runs_thread_token() {
    let (app, _) = app();
    bind(&app, "run-t1", "coder", &at(Duration::from_secs(60))).await;
    let (status, _, body) = lease_with(&app, "run-t1", Some(INJECTOR), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(code(&body), "thread_token_required");

    let other_key = ThreadToolsKeys::new(
        SecretString::from("another-key-of-at-least-32-bytes-long-here".to_owned()),
        None,
    )
    .expect("keys");
    for (case, forwarded) in [
        ("not a token", "not-a-token".to_owned()),
        (
            "another key's token",
            thread_token_with(&other_key, THREAD, "coder"),
        ),
    ] {
        let (status, _, body) = lease_with(&app, "run-t1", Some(INJECTOR), Some(&forwarded)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{case}: {body}");
        assert_eq!(code(&body), "thread_token_invalid", "{case}");
    }

    for (case, forwarded) in [
        ("another thread", thread_token(OTHER_THREAD, "coder")),
        ("another agent", thread_token(THREAD, "chat")),
    ] {
        let (status, _, body) = lease_with(&app, "run-t1", Some(INJECTOR), Some(&forwarded)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{case}: {body}");
        assert_eq!(code(&body), "thread_mismatch", "{case}");
        assert!(
            !body.contains(PERSON) && !body.contains("model-bearer"),
            "{body}"
        );
    }

    let (status, _, body) = lease(&app, "run-t1", Some(INJECTOR)).await;
    assert_eq!(status, StatusCode::OK, "the run's own token: {body}");
    // The orchestrator reads its own lease without one.
    let (status, _, _) = lease_with(&app, "run-t1", Some(ORCHESTRATOR), None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_deployment_without_thread_keys_lends_the_injector_nothing() {
    let app = router(broker(), Arc::new(tokens()), None);
    bind(&app, "run-t2", "coder", &at(Duration::from_secs(60))).await;
    let (status, _, body) = lease(&app, "run-t2", Some(INJECTOR)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(code(&body), "thread_token_invalid");
}

#[tokio::test]
async fn the_gateway_gets_the_payer_and_never_the_credential() {
    let (app, _) = app();
    bind(&app, "run-t3", "coder", &at(Duration::from_secs(60))).await;
    let (status, headers, body) = lease(&app, "run-t3", Some(GATEWAY)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        headers
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-store")
    );
    let answer: Value = serde_json::from_str(&body).expect("JSON");
    assert_eq!(answer["accountId"], PERSON);
    assert!(answer["expiresAt"].is_string());
    assert!(answer.get("token").is_none(), "no credential: {body}");
    assert!(!body.contains("model-bearer"), "{body}");

    let (status, _, body) = lease_with(&app, "run-t3", Some(GATEWAY), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(code(&body), "thread_token_required");
    let forwarded = thread_token(OTHER_THREAD, "coder");
    let (status, _, body) = lease_with(&app, "run-t3", Some(GATEWAY), Some(&forwarded)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(code(&body), "thread_mismatch");
    let (status, _, body) = lease(&app, "never-bound", Some(GATEWAY)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(code(&body), "run_not_bound");

    // The gateway binds nothing, unbinds nothing and reads no account of the meter's.
    let (status, _, _) = call(
        &app,
        request(
            "POST",
            "/internal/runs",
            Some(GATEWAY),
            Some(bind_body("run-t4", "coder", &at(Duration::from_secs(60)))),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = account(&app, "run-t3", Some(GATEWAY)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_binding_names_its_thread() {
    let (app, _) = app();
    for bad in [
        json!({"run": "run-t5", "agent": "coder", "person": PERSON, "model": MODEL,
               "expiresAt": at(Duration::from_secs(60))}),
        json!({"run": "run-t5", "agent": "coder", "thread": "not-a-uuid", "person": PERSON,
               "model": MODEL, "expiresAt": at(Duration::from_secs(60))}),
    ] {
        let (status, _, _) = call(
            &app,
            request(
                "POST",
                "/internal/runs",
                Some(ORCHESTRATOR),
                Some(bad.to_string()),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
    }
    bind(&app, "run-t5", "coder", &at(Duration::from_secs(60))).await;
    let moved = json!({"run": "run-t5", "agent": "coder", "thread": OTHER_THREAD,
                       "person": PERSON, "model": MODEL,
                       "expiresAt": at(Duration::from_secs(60))});
    let (status, _, body) = call(
        &app,
        request(
            "POST",
            "/internal/runs",
            Some(ORCHESTRATOR),
            Some(moved.to_string()),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(code(&body), "run_already_bound");
}
