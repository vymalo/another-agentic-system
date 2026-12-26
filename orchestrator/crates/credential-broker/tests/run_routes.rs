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
use axum::response::IntoResponse as _;
use jiff::Timestamp;
use orch_core::{AccountId, AgentId};
use orch_credential_broker::{
    BlockAsk, ProjectAccessAsk, ReportPageAsk, RunLeaseBroker, SharedTokens, block_router,
    erase_router, project_router, report_router, router,
};
use orch_ports::memory::{MemoryModelCredentials, MemoryRunBindingStore};
use orch_ports::{RunId, RunLeases, ToolSecret};
use serde_json::{Value, json};
use tower::ServiceExt;

const ORCHESTRATOR: &str = "orchestrator-token";
const INJECTOR: &str = "injector-token";
const METER: &str = "meter-token";
const ERASER: &str = "eraser-token";
const BLOCKER: &str = "blocker-token";
const PROJECT_READER: &str = "project-reader-0123456789abcdef0123456789";
const REPORT_READER: &str = "report-reader-token";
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
    .with_eraser(ERASER)
    .with_blocker(BLOCKER)
    .with_report_reader(REPORT_READER)
    .with_project_reader(PROJECT_READER)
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
    (router(leases.clone(), Arc::new(tokens())), leases)
}

fn at(offset: Duration) -> String {
    (Timestamp::now() + offset).to_string()
}

fn bind_body(run: &str, agent: &str, expires_at: &str) -> String {
    json!({
        "run": run,
        "agent": agent,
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

async fn lease(app: &Router, run: &str, token: Option<&str>) -> (StatusCode, HeaderMap, String) {
    call(
        app,
        request("GET", &format!("/internal/runs/{run}/lease"), token, None),
    )
    .await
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
        ("the eraser", ERASER),
        ("the blocker", BLOCKER),
        ("the report reader", REPORT_READER),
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

#[tokio::test]
async fn the_eraser_binds_nothing_unbinds_nothing_and_leases_nothing() {
    let (app, _) = app();
    bind(&app, "run-e1", "coder", &at(Duration::from_secs(60))).await;
    assert_eq!(
        lease(&app, "run-e1", Some(ERASER)).await.0,
        StatusCode::NOT_FOUND
    );
    let body = bind_body("run-e2", "coder", &at(Duration::from_secs(60)));
    for request in [
        request("POST", "/internal/runs", Some(ERASER), Some(body)),
        request("DELETE", "/internal/runs/run-e1", Some(ERASER), None),
    ] {
        assert_eq!(call(&app, request).await.0, StatusCode::FORBIDDEN);
    }
}

/// The erase route behind the door, with an erase that only records which account it was asked for.
fn erase_app() -> (Router, Arc<orch_cell::Cell<Vec<String>>>) {
    let asked = Arc::new(orch_cell::Cell::new(Vec::new()));
    let seen = Arc::clone(&asked);
    let app = erase_router(Arc::new(tokens()), move |account: AccountId| {
        seen.with(|asked| asked.push(account.to_string()));
        std::future::ready(StatusCode::ACCEPTED.into_response())
    });
    (app, asked)
}

async fn erase(app: &Router, account: &str, token: Option<&str>) -> (StatusCode, String) {
    let path = format!("/internal/accounts/{account}");
    let (status, _, body) = call(app, request("DELETE", &path, token, None)).await;
    (status, body)
}

#[tokio::test]
async fn only_the_eraser_may_ask_for_an_erase() {
    let (app, asked) = erase_app();
    for (who, token) in [
        ("the orchestrator", ORCHESTRATOR),
        ("the injector", INJECTOR),
        ("the meter", METER),
        ("the blocker", BLOCKER),
        ("the report reader", REPORT_READER),
        ("an agent", CODER),
    ] {
        let (status, body) = erase(&app, PERSON, Some(token)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{who}");
        assert!(!body.contains(PERSON), "{who}: {body}");
    }
    for token in [None, Some("not-a-token")] {
        let (status, _) = erase(&app, PERSON, token).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{token:?}");
    }
    assert_eq!(asked.with(|a| a.clone()), Vec::<String>::new());

    let (status, _) = erase(&app, PERSON, Some(ERASER)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(asked.with(|a| a.clone()), [PERSON]);
}

/// A deployment that names no eraser has none: the token is nobody's.
#[tokio::test]
async fn without_an_eraser_token_nobody_is_the_eraser() {
    let door = SharedTokens::new(ORCHESTRATOR, []);
    let app = erase_router(Arc::new(door), |_| {
        std::future::ready(StatusCode::ACCEPTED.into_response())
    });
    let (status, _) = erase(&app, PERSON, Some(ERASER)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

/// An id that is no account id is refused before an erase starts, so an e-mail address sent by mistake is never
/// answered as an account with nothing left.
#[tokio::test]
async fn an_id_that_is_no_account_id_is_refused() {
    let (app, asked) = erase_app();
    for bad in ["person%40example.com", "%20", "a%20b"] {
        let (status, body) = erase(&app, bad, Some(ERASER)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
        assert_eq!(
            serde_json::from_str::<Value>(&body).expect("JSON"),
            json!({"code": "account_not_opaque"})
        );
    }
    assert!(asked.with(|a| a.is_empty()));
}

#[tokio::test]
async fn the_blocker_binds_nothing_unbinds_nothing_and_leases_nothing() {
    let (app, _) = app();
    bind(&app, "run-b1", "coder", &at(Duration::from_secs(60))).await;
    assert_eq!(
        lease(&app, "run-b1", Some(BLOCKER)).await.0,
        StatusCode::NOT_FOUND
    );
    let body = bind_body("run-b2", "coder", &at(Duration::from_secs(60)));
    for request in [
        request("POST", "/internal/runs", Some(BLOCKER), Some(body)),
        request("DELETE", "/internal/runs/run-b1", Some(BLOCKER), None),
    ] {
        assert_eq!(call(&app, request).await.0, StatusCode::FORBIDDEN);
    }
}

const BLOCK: &str = "/internal/blocks";
const LIFT: &str = "/internal/blocks/lift";

type Asked = Arc<orch_cell::Cell<Vec<(bool, String, String, String)>>>;

/// The block routes behind the door, with a switch that only records what it was asked for.
fn block_app() -> (Router, Asked) {
    let asked: Asked = Arc::new(orch_cell::Cell::new(Vec::new()));
    let seen = Arc::clone(&asked);
    let app = block_router(Arc::new(tokens()), move |ask: BlockAsk| {
        seen.with(|asked| {
            asked.push((
                ask.block,
                ask.person.to_string(),
                ask.by.as_str().to_owned(),
                ask.reason,
            ));
        });
        std::future::ready(StatusCode::OK.into_response())
    });
    (app, asked)
}

async fn switch(
    app: &Router,
    path: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, String) {
    let (status, _, body) = call(app, request("POST", path, token, Some(body.to_string()))).await;
    (status, body)
}

#[tokio::test]
async fn only_the_blocker_may_ask_for_a_block_or_a_lift() {
    let (app, asked) = block_app();
    let body = json!({"person": PERSON, "by": "staff-1", "reason": "mining"});
    for path in [BLOCK, LIFT] {
        for (who, token) in [
            ("the orchestrator", ORCHESTRATOR),
            ("the injector", INJECTOR),
            ("the meter", METER),
            ("the eraser", ERASER),
            ("the report reader", REPORT_READER),
            ("an agent", CODER),
        ] {
            let (status, answer) = switch(&app, path, Some(token), body.clone()).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{who}");
            assert!(!answer.contains(PERSON), "{who}: {answer}");
        }
        for token in [None, Some("not-a-token")] {
            let (status, _) = switch(&app, path, token, body.clone()).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{token:?}");
        }
    }
    assert!(asked.with(|a| a.is_empty()));

    for path in [BLOCK, LIFT] {
        let (status, _) = switch(&app, path, Some(BLOCKER), body.clone()).await;
        assert_eq!(status, StatusCode::OK);
    }
    let expected = |block| {
        (
            block,
            PERSON.to_owned(),
            "staff-1".to_owned(),
            "mining".to_owned(),
        )
    };
    assert_eq!(asked.with(|a| a.clone()), [expected(true), expected(false)]);
}

#[tokio::test]
async fn a_body_that_names_nobody_is_refused_and_not_quoted() {
    let (app, asked) = block_app();
    for (body, code) in [
        (json!({"person": PERSON, "by": "staff-1"}), "invalid_block"),
        (
            json!({"person": PERSON, "by": " ", "reason": "zq"}),
            "invalid_block",
        ),
        (
            json!({"person": PERSON, "by": "s", "reason": " "}),
            "invalid_block",
        ),
        (
            json!({"person": 7, "by": "s", "reason": "zq"}),
            "invalid_block",
        ),
        (
            json!({"person": PERSON, "by": "s", "reason": "zq", "role": "admin"}),
            "invalid_block",
        ),
        (
            json!({"person": PERSON, "by": "s", "reason": "z".repeat(9000)}),
            "invalid_block",
        ),
        (
            json!({"person": "person@example.com", "by": "s", "reason": "zq"}),
            "account_not_opaque",
        ),
    ] {
        let (status, answer) = switch(&app, BLOCK, Some(BLOCKER), body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            serde_json::from_str::<Value>(&answer).expect("JSON"),
            json!({"code": code})
        );
    }
    assert!(asked.with(|a| a.is_empty()));
}

/// A deployment that names no blocker has none: the token is nobody's.
#[tokio::test]
async fn without_a_blocker_token_nobody_is_the_blocker() {
    let door = SharedTokens::new(ORCHESTRATOR, []);
    let app = block_router(Arc::new(door), |_| {
        std::future::ready(StatusCode::OK.into_response())
    });
    let body = json!({"person": PERSON, "by": "s", "reason": "r"});
    let (status, _) = switch(&app, BLOCK, Some(BLOCKER), body).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

const REPORTS: &str = "/internal/answer-reports";
const REPORT: &str = "/internal/answer-reports/00000000-0000-0000-0000-000000000007";

type Pages = Arc<orch_cell::Cell<Vec<ReportPageAsk>>>;

/// The reports behind the door, with a list that only records which page it was asked for, and an `open` that answers the id.
fn report_app() -> (Router, Pages) {
    let asked: Pages = Arc::new(orch_cell::Cell::new(Vec::new()));
    let seen = Arc::clone(&asked);
    let app = report_router(
        Arc::new(tokens()),
        move |page| {
            seen.with(|asked| asked.push(page));
            std::future::ready(StatusCode::OK.into_response())
        },
        |id| std::future::ready(id.to_string().into_response()),
    );
    (app, asked)
}

#[tokio::test]
async fn only_the_report_reader_may_list_the_reports() {
    let (app, asked) = report_app();
    for (token, expected) in [
        (Some(ORCHESTRATOR), StatusCode::NOT_FOUND),
        (Some(INJECTOR), StatusCode::NOT_FOUND),
        (Some(METER), StatusCode::NOT_FOUND),
        (Some(ERASER), StatusCode::NOT_FOUND),
        (Some(BLOCKER), StatusCode::NOT_FOUND),
        (Some(PROJECT_READER), StatusCode::NOT_FOUND),
        (Some(CODER), StatusCode::NOT_FOUND),
        (Some("not-a-token"), StatusCode::UNAUTHORIZED),
        (None, StatusCode::UNAUTHORIZED),
    ] {
        for path in [REPORTS, REPORT] {
            let (status, _, body) = call(&app, request("GET", path, token, None)).await;
            assert_eq!(status, expected, "{token:?}");
            assert!(
                !body.contains("report"),
                "another caller learns nothing: {body}"
            );
        }
    }
    assert!(asked.with(|a| a.is_empty()));
    let (status, ..) = call(&app, request("GET", REPORTS, Some(REPORT_READER), None)).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn the_report_reader_binds_nothing_unbinds_nothing_and_leases_nothing() {
    let (app, _) = app();
    bind(&app, "run-r1", "coder", &at(Duration::from_secs(60))).await;
    assert_eq!(
        lease(&app, "run-r1", Some(REPORT_READER)).await.0,
        StatusCode::NOT_FOUND
    );
    let body = bind_body("run-r2", "coder", &at(Duration::from_secs(60)));
    for request in [
        request("POST", "/internal/runs", Some(REPORT_READER), Some(body)),
        request("DELETE", "/internal/runs/run-r1", Some(REPORT_READER), None),
    ] {
        assert_eq!(call(&app, request).await.0, StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn a_page_is_read_from_the_query_and_a_wrong_one_is_refused() {
    let (app, asked) = report_app();
    let id = "00000000-0000-0000-0000-000000000007";
    let good = [
        (String::new(), 50, false),
        ("?limit=100".to_owned(), 100, false),
        (
            format!("?limit=1&after=2026-12-25T08:00:00.123456Z_{id}"),
            1,
            true,
        ),
    ];
    for (query, ..) in &good {
        let path = format!("{REPORTS}{query}");
        let (status, ..) = call(&app, request("GET", &path, Some(REPORT_READER), None)).await;
        assert_eq!(status, StatusCode::OK, "{query}");
    }
    let read = asked.with(|a| a.clone());
    for ((query, limit, after), page) in good.iter().zip(&read) {
        assert_eq!(
            (page.limit, page.after.is_some()),
            (*limit, *after),
            "{query}"
        );
    }
    for query in [
        "limit=0",
        "limit=101",
        "limit=-1",
        "limit=many",
        "after=yesterday",
        "after=2026-12-25T08:00:00Z_7",
        "owner=zq",
    ] {
        let path = format!("{REPORTS}?{query}");
        let (status, _, body) = call(&app, request("GET", &path, Some(REPORT_READER), None)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
        assert_eq!(body, r#"{"code":"invalid_page"}"#, "{query}");
    }
    assert_eq!(asked.with(|a| a.len()), good.len());
}

#[tokio::test]
async fn a_report_is_opened_by_its_id_and_a_wrong_one_is_no_report() {
    let (app, _) = report_app();
    let (status, _, body) = call(&app, request("GET", REPORT, Some(REPORT_READER), None)).await;
    assert_eq!(
        (status, body.as_str()),
        (StatusCode::OK, &REPORT[REPORTS.len() + 1..])
    );
    let path = format!("{REPORTS}/seven");
    let (status, _, body) = call(&app, request("GET", &path, Some(REPORT_READER), None)).await;
    assert_eq!(
        (status, body.as_str()),
        (StatusCode::NOT_FOUND, r#"{"code":"report_not_found"}"#)
    );
}

/// A deployment that names no report reader has none: the token is nobody's.
#[tokio::test]
async fn without_a_report_reader_token_nobody_is_the_report_reader() {
    let door = SharedTokens::new(ORCHESTRATOR, []);
    let app = report_router(
        Arc::new(door),
        |_| std::future::ready(StatusCode::OK.into_response()),
        |_| std::future::ready(StatusCode::OK.into_response()),
    );
    let (status, ..) = call(&app, request("GET", REPORTS, Some(REPORT_READER), None)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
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
    let app = router(leases, Arc::new(tokens()));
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
async fn the_routes_are_not_in_the_public_api_schemas() {
    // the public API is the CrateStack schemas (ADR 0125)
    let schema = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema");
    let mut seen = 0;
    for entry in walk(&schema) {
        let text = std::fs::read_to_string(&entry).expect("a schema file");
        seen += 1;
        assert!(
            !text.contains("internal/runs"),
            "{}: the run routes belong to the internal listener only (ADR 0084 decision 5)",
            entry.display()
        );
    }
    assert!(seen >= 10, "the schemas were read: {seen} files");
}

/// Every `.cstack` file under `dir`.
fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("a schema directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(walk(&path));
        } else if path.extension().is_some_and(|ext| ext == "cstack") {
            found.push(path);
        }
    }
    found
}

#[test]
fn the_routes_page_lists_the_four_routes() {
    let readme = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/run-routes.md"),
    )
    .expect("the routes page");
    for route in [
        "POST /internal/runs",
        "DELETE /internal/runs/{run}",
        "GET /internal/runs/{run}/lease",
        "GET /internal/runs/{run}/account",
    ] {
        assert!(
            readme.contains(route),
            "the routes page does not list {route}"
        );
    }
}

/// Binds `run` to `person` through the route, as the orchestrator does.
async fn bind_person(app: &Router, run: &str, person: &str) -> StatusCode {
    let body = json!({
        "run": run,
        "agent": "coder",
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
    let app = router(leases, Arc::new(tokens()));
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

const ACCESS: &str = "/internal/projects/access";

#[tokio::test]
async fn only_the_project_reader_may_ask_who_may_use_a_chat() {
    let app = project_router(Arc::new(tokens()), |ask: ProjectAccessAsk| {
        let said = [ask.project_id, ask.thread_id, ask.subject].join(" ");
        std::future::ready(said.into_response())
    });
    let ask = serde_json::json!({"projectId": "p", "threadId": "t", "subject": "s"});
    for (token, expected) in [
        (Some(ORCHESTRATOR), StatusCode::NOT_FOUND),
        (Some(INJECTOR), StatusCode::NOT_FOUND),
        (Some(METER), StatusCode::NOT_FOUND),
        (Some(ERASER), StatusCode::NOT_FOUND),
        (Some(BLOCKER), StatusCode::NOT_FOUND),
        (Some(REPORT_READER), StatusCode::NOT_FOUND),
        (Some(CODER), StatusCode::NOT_FOUND),
        (Some("not-a-token"), StatusCode::UNAUTHORIZED),
        (None, StatusCode::UNAUTHORIZED),
    ] {
        let (status, ..) = call(&app, request("POST", ACCESS, token, Some(ask.to_string()))).await;
        assert_eq!(status, expected, "{token:?}");
    }
    let asked = request("POST", ACCESS, Some(PROJECT_READER), Some(ask.to_string()));
    let (status, _, body) = call(&app, asked).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "p t s"));
    for bad in [
        serde_json::json!({"projectId": "p", "threadId": "t"}),
        serde_json::json!({"projectId": "p", "threadId": "t", "subject": ""}),
        serde_json::json!({"projectId": "p", "threadId": "t", "subject": "s", "more": 1}),
        serde_json::json!({"projectId": "p", "threadId": "t", "subject": "s".repeat(257)}),
    ] {
        let asked = request("POST", ACCESS, Some(PROJECT_READER), Some(bad.to_string()));
        let (status, _, body) = call(&app, asked).await;
        assert_eq!(
            (status, body.as_str()),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                r#"{"code":"invalid_ask"}"#
            )
        );
    }
}
