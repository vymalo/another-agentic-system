//! The flow of ADR 0064 against a mock GitHub (an axum server on a loopback port): link, refresh, unlink and the
//! revocations, over the in-memory stores. Every secret here is a made-up sentinel, and the last tests look for
//! them in every place a secret must not be.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json};
use axum::routing::{delete, get, post};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::{SignedDuration, Timestamp};
use orch_core::UserId;
use orch_link_github::{GithubLinks, GithubSettings, LinkError};
use orch_ports::memory::{MemoryAccountLinks, MemoryPendingAuthorizations, MemorySecretStore};
use orch_ports::{
    AccountLinks, LinkProvider, LinkState, RedirectUri, SecretServer, SecretStore, ToolSecret,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

const CLIENT_ID: &str = "Iv1.test-only";
const CLIENT_SECRET: &str = "test-only-client-secret";
const REDIRECT: &str = "https://chat.example.test/settings/connections/github";
/// A token a test plants in the mock: it must be found nowhere but the sealed store.
const SENTINEL: &str = "test-only-sentinel";

#[derive(Default)]
struct Mock {
    /// code -> (challenge, redirect, account id)
    codes: HashMap<String, (String, String, u64)>,
    /// access token -> account id
    access: HashMap<String, u64>,
    /// refresh token -> account id
    refresh: HashMap<String, u64>,
    accounts: HashMap<u64, String>,
    issued: u32,
    /// answer the token endpoint with a token that does not expire
    no_expiry: bool,
    /// `expires_in` of the tokens made
    lifetime: u64,
    /// answer every call with this status
    down: Option<u16>,
    calls: Vec<String>,
}

type Shared = Arc<Mutex<Mock>>;

fn form(body: &Bytes) -> HashMap<String, String> {
    url::form_urlencoded::parse(body)
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

async fn access_token(State(mock): State<Shared>, body: Bytes) -> impl IntoResponse {
    let form = form(&body);
    let mut mock = mock.lock().await;
    mock.calls.push("token".to_owned());
    if let Some(status) = mock.down {
        return (StatusCode::from_u16(status).unwrap(), Json(json!({}))).into_response();
    }
    if form.get("client_id").map(String::as_str) != Some(CLIENT_ID)
        || form.get("client_secret").map(String::as_str) != Some(CLIENT_SECRET)
    {
        return Json(json!({"error": "incorrect_client_credentials"})).into_response();
    }
    let account = if form.get("grant_type").map(String::as_str) == Some("refresh_token") {
        let Some(account) = mock.refresh.remove(form.get("refresh_token").unwrap()) else {
            return Json(json!({"error": "bad_refresh_token"})).into_response();
        };
        account
    } else {
        let Some((challenge, redirect, account)) = mock.codes.remove(form.get("code").unwrap())
        else {
            return Json(json!({"error": "bad_verification_code"})).into_response();
        };
        let verifier = form.get("code_verifier").unwrap();
        let proves = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())) == challenge;
        if !proves || form.get("redirect_uri") != Some(&redirect) {
            return Json(json!({"error": "bad_verification_code"})).into_response();
        }
        account
    };
    mock.issued += 1;
    let access = format!("{SENTINEL}-access-{}", mock.issued);
    let refresh = format!("{SENTINEL}-refresh-{}", mock.issued);
    mock.access.insert(access.clone(), account);
    mock.refresh.insert(refresh.clone(), account);
    if mock.no_expiry {
        return Json(json!({"access_token": access, "token_type": "bearer"})).into_response();
    }
    let lifetime = mock.lifetime;
    Json(json!({
        "access_token": access,
        "refresh_token": refresh,
        "expires_in": lifetime,
        "refresh_token_expires_in": 15_811_200,
        "token_type": "bearer",
    }))
    .into_response()
}

fn bearer(headers: &HeaderMap) -> String {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default()
        .to_owned()
}

async fn user(State(mock): State<Shared>, headers: HeaderMap) -> impl IntoResponse {
    let mut mock = mock.lock().await;
    mock.calls.push("user".to_owned());
    let account = mock.access.get(&bearer(&headers)).copied();
    match account {
        Some(id) => Json(json!({"id": id, "login": mock.accounts[&id]})).into_response(),
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}

async fn revoke(
    State(mock): State<Shared>,
    Path((client, what)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let mut mock = mock.lock().await;
    mock.calls.push(format!("revoke-{what}"));
    if let Some(status) = mock.down {
        return StatusCode::from_u16(status).unwrap();
    }
    let basic = format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("{CLIENT_ID}:{CLIENT_SECRET}"))
    );
    let authorized = headers.get("authorization").and_then(|v| v.to_str().ok()) == Some(&basic);
    if client != CLIENT_ID || !authorized {
        return StatusCode::UNAUTHORIZED;
    }
    let body: Value = serde_json::from_slice(&body).unwrap();
    let token = body["access_token"].as_str().unwrap().to_owned();
    let Some(account) = mock.access.get(&token).copied() else {
        return StatusCode::NOT_FOUND;
    };
    if what == "grant" {
        mock.access.retain(|_, a| *a != account);
        mock.refresh.retain(|_, a| *a != account);
    } else {
        mock.access.remove(&token);
    }
    StatusCode::NO_CONTENT
}

async fn start_mock() -> (String, Shared) {
    let mock: Shared = Arc::new(Mutex::new(Mock {
        lifetime: 28_800,
        ..Mock::default()
    }));
    {
        let mut guard = mock.lock().await;
        guard.accounts.insert(583_231, "octocat".to_owned());
        guard.accounts.insert(9_001, "hubot".to_owned());
    }
    let app = Router::new()
        .route("/login/oauth/access_token", post(access_token))
        .route("/user", get(user))
        .route("/applications/{client}/{what}", delete(revoke))
        .with_state(Arc::clone(&mock));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    (format!("http://{address}"), mock)
}

type Flow = GithubLinks<MemoryAccountLinks, MemorySecretStore, MemoryPendingAuthorizations>;

struct World {
    flow: Flow,
    links: MemoryAccountLinks,
    secrets: MemorySecretStore,
    pending: MemoryPendingAuthorizations,
    mock: Shared,
}

async fn world() -> World {
    let (base, mock) = start_mock().await;
    let links = MemoryAccountLinks::new();
    let secrets = MemorySecretStore::new();
    let pending = MemoryPendingAuthorizations::new();
    let flow = GithubLinks::new(
        GithubSettings {
            client_id: CLIENT_ID.to_owned(),
            client_secret: ToolSecret::new(CLIENT_SECRET),
            web_url: base.clone(),
            api_url: base,
            redirect_uris: vec![RedirectUri::parse(REDIRECT).unwrap()],
        },
        links.clone(),
        secrets.clone(),
        pending.clone(),
    )
    .unwrap();
    World {
        flow,
        links,
        secrets,
        pending,
        mock,
    }
}

fn person(name: &str) -> UserId {
    UserId::new(&format!("{name}@example.test"))
}

fn at(offset_secs: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + offset_secs).unwrap()
}

/// What the browser does: GitHub's page keeps the challenge and sends back `code` and `state`.
async fn authorize(mock: &Shared, authorize_url: &str, account: u64, code: &str) -> String {
    let url = url::Url::parse(authorize_url).unwrap();
    assert_eq!(url.path(), "/login/oauth/authorize");
    let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(query["client_id"], CLIENT_ID);
    assert_eq!(query["code_challenge_method"], "S256");
    assert!(!query.contains_key("client_secret"));
    assert!(query["state"].len() >= 22);
    mock.lock().await.codes.insert(
        code.to_owned(),
        (
            query["code_challenge"].clone(),
            query["redirect_uri"].clone(),
            account,
        ),
    );
    query["state"].clone()
}

async fn link(
    w: &World,
    who: &UserId,
    account: u64,
    code: &str,
    now: Timestamp,
) -> Result<(), LinkError> {
    let started = w.flow.begin(who, REDIRECT, now).await.unwrap();
    let state = authorize(&w.mock, &started.authorize_url, account, code).await;
    w.flow.complete(who, code, &state, now).await.map(|_| ())
}

#[tokio::test]
async fn a_person_links_an_account_and_the_tokens_are_sealed() {
    let w = world().await;
    let ana = person("ana");
    let started = w.flow.begin(&ana, REDIRECT, at(0)).await.unwrap();
    assert_eq!(started.expires_at, at(600));
    let state = authorize(&w.mock, &started.authorize_url, 583_231, "code-1").await;
    let linked = w
        .flow
        .complete(&ana, "code-1", &state, at(30))
        .await
        .unwrap();
    assert_eq!(linked.id().get(), 583_231);
    assert_eq!(linked.login().as_str(), "octocat");
    assert_eq!(linked.state(), LinkState::Linked);
    assert_eq!(linked.linked_at(), at(30));
    assert_eq!(
        w.flow.status(&ana).await.unwrap().unwrap().id().get(),
        583_231
    );
    // the tokens are there, sealed; the flow's verifier is not
    let held = w
        .secrets
        .get(&ana, &SecretServer::link(LinkProvider::GitHub))
        .await
        .unwrap()
        .unwrap();
    assert!(String::from_utf8_lossy(held.1.expose()).contains(SENTINEL));
    assert!(
        w.secrets
            .get(&ana, &SecretServer::link_pending_flow(LinkProvider::GitHub))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_state_is_used_once_and_ends() {
    let w = world().await;
    let ana = person("ana");
    let started = w.flow.begin(&ana, REDIRECT, at(0)).await.unwrap();
    let state = authorize(&w.mock, &started.authorize_url, 583_231, "code-1").await;
    w.flow
        .complete(&ana, "code-1", &state, at(1))
        .await
        .unwrap();
    assert!(matches!(
        w.flow.complete(&ana, "code-1", &state, at(2)).await,
        Err(LinkError::UnknownFlow)
    ));
    // an ended one
    let started = w.flow.begin(&ana, REDIRECT, at(100)).await.unwrap();
    let state = authorize(&w.mock, &started.authorize_url, 583_231, "code-2").await;
    assert!(matches!(
        w.flow.complete(&ana, "code-2", &state, at(100 + 600)).await,
        Err(LinkError::UnknownFlow)
    ));
    // one that is not a state, and one nobody made
    assert!(matches!(
        w.flow.complete(&ana, "c", "short", at(0)).await,
        Err(LinkError::UnknownFlow)
    ));
    assert!(matches!(
        w.flow.complete(&ana, "c", &"a".repeat(22), at(0)).await,
        Err(LinkError::UnknownFlow)
    ));
}

#[tokio::test]
async fn a_second_start_voids_the_first_state() {
    let w = world().await;
    let ana = person("ana");
    let first = w.flow.begin(&ana, REDIRECT, at(0)).await.unwrap();
    let old = authorize(&w.mock, &first.authorize_url, 583_231, "old").await;
    let second = w.flow.begin(&ana, REDIRECT, at(1)).await.unwrap();
    assert!(matches!(
        w.flow.complete(&ana, "old", &old, at(2)).await,
        Err(LinkError::UnknownFlow)
    ));
    let new = authorize(&w.mock, &second.authorize_url, 583_231, "new").await;
    w.flow.complete(&ana, "new", &new, at(3)).await.unwrap();
}

#[tokio::test]
async fn another_persons_state_is_refused_the_same_way_and_is_burned() {
    let w = world().await;
    let mallory = person("mallory");
    let victim = person("victim");
    // a stranger starts a flow and the victim is lured to finish it
    let started = w.flow.begin(&mallory, REDIRECT, at(0)).await.unwrap();
    let state = authorize(&w.mock, &started.authorize_url, 583_231, "lure").await;
    assert!(matches!(
        w.flow.complete(&victim, "lure", &state, at(1)).await,
        Err(LinkError::UnknownFlow)
    ));
    assert!(w.flow.status(&victim).await.unwrap().is_none());
    // the stranger's flow is over, and nobody holds a link
    assert!(matches!(
        w.flow.complete(&mallory, "lure", &state, at(2)).await,
        Err(LinkError::UnknownFlow)
    ));
    assert!(w.links.is_empty());
    assert!(!w.mock.lock().await.calls.contains(&"token".to_owned()));
}

#[tokio::test]
async fn the_redirect_address_must_be_one_the_deployment_lists() {
    let w = world().await;
    let ana = person("ana");
    for bad in [
        "https://evil.example.test/callback",
        "https://chat.example.test/settings/connections/other",
        "javascript:alert(1)",
        "",
    ] {
        assert!(
            matches!(
                w.flow.begin(&ana, bad, at(0)).await,
                Err(LinkError::RedirectNotListed)
            ),
            "{bad}"
        );
    }
    assert!(w.pending.is_empty());
    assert!(w.secrets.is_empty());
}

#[tokio::test]
async fn a_token_that_does_not_expire_is_refused_and_revoked() {
    let w = world().await;
    w.mock.lock().await.no_expiry = true;
    let ana = person("ana");
    assert!(matches!(
        link(&w, &ana, 583_231, "c", at(0)).await,
        Err(LinkError::NoRefreshToken)
    ));
    assert!(w.links.is_empty());
    assert!(w.secrets.is_empty());
    let mock = w.mock.lock().await;
    assert!(mock.calls.contains(&"revoke-token".to_owned()));
    assert!(mock.access.is_empty(), "the token was revoked");
}

#[tokio::test]
async fn an_account_one_person_holds_cannot_be_linked_by_another() {
    let w = world().await;
    let (ana, bob) = (person("ana"), person("bob"));
    link(&w, &ana, 583_231, "c1", at(0)).await.unwrap();
    assert!(matches!(
        link(&w, &bob, 583_231, "c2", at(5)).await,
        Err(LinkError::AccountTaken)
    ));
    assert!(w.flow.status(&bob).await.unwrap().is_none());
    assert!(
        w.secrets
            .get(&bob, &SecretServer::link(LinkProvider::GitHub))
            .await
            .unwrap()
            .is_none()
    );
    // the token just made was revoked (one token), and the first person's was not touched
    let mock = w.mock.lock().await;
    assert_eq!(
        mock.calls.iter().filter(|c| *c == "revoke-token").count(),
        1
    );
    assert!(!mock.calls.contains(&"revoke-grant".to_owned()));
    assert!(mock.access.contains_key(&format!("{SENTINEL}-access-1")));
    assert!(!mock.access.contains_key(&format!("{SENTINEL}-access-2")));
}

#[tokio::test]
async fn a_person_who_links_another_account_replaces_theirs() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c1", at(0)).await.unwrap();
    link(&w, &ana, 9_001, "c2", at(5)).await.unwrap();
    assert_eq!(
        w.flow.status(&ana).await.unwrap().unwrap().login().as_str(),
        "hubot"
    );
    // the account they left is free
    link(&w, &person("bob"), 583_231, "c3", at(9))
        .await
        .unwrap();
}

#[tokio::test]
async fn github_refusing_the_code_or_being_down_links_nothing() {
    let w = world().await;
    let ana = person("ana");
    let started = w.flow.begin(&ana, REDIRECT, at(0)).await.unwrap();
    let state = authorize(&w.mock, &started.authorize_url, 583_231, "good").await;
    // the person came back with a code GitHub does not know
    assert!(matches!(
        w.flow.complete(&ana, "wrong", &state, at(1)).await,
        Err(LinkError::AuthorizationRefused)
    ));
    w.mock.lock().await.down = Some(503);
    assert!(matches!(
        link(&w, &ana, 583_231, "c2", at(2)).await,
        Err(LinkError::ProviderUnavailable)
    ));
    assert!(w.links.is_empty());
    assert!(w.secrets.is_empty());
}

#[tokio::test]
async fn a_store_that_fails_is_unavailable_and_nothing_is_half_done() {
    let w = world().await;
    let ana = person("ana");
    let started = w.flow.begin(&ana, REDIRECT, at(0)).await.unwrap();
    let state = authorize(&w.mock, &started.authorize_url, 583_231, "c").await;
    w.links.set_down(true);
    assert!(matches!(
        w.flow.complete(&ana, "c", &state, at(1)).await,
        Err(LinkError::Unavailable { .. })
    ));
    w.links.set_down(false);
    // the token that could not be kept was revoked; no row, no tokens
    assert!(w.links.is_empty());
    assert!(
        w.secrets
            .get(&ana, &SecretServer::link(LinkProvider::GitHub))
            .await
            .unwrap()
            .is_none()
    );
    assert!(w.mock.lock().await.access.is_empty());
    // the secret store down at the start
    w.secrets.set_down(true);
    assert!(matches!(
        w.flow.begin(&ana, REDIRECT, at(2)).await,
        Err(LinkError::Unavailable { .. })
    ));
}

#[tokio::test]
async fn unlinking_revokes_the_grant_and_then_removes_everything() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c", at(0)).await.unwrap();
    let done = w.flow.unlink(&ana, false, at(60)).await.unwrap();
    assert!(done.revoked_at_provider);
    assert!(w.links.is_empty());
    assert!(w.secrets.is_empty());
    let mock = w.mock.lock().await;
    assert!(mock.calls.contains(&"revoke-grant".to_owned()));
    assert!(mock.access.is_empty() && mock.refresh.is_empty());
    drop(mock);
    // unlinking what is not there succeeds and revokes nothing
    let again = w.flow.unlink(&ana, false, at(61)).await.unwrap();
    assert!(!again.revoked_at_provider);
}

#[tokio::test]
async fn an_unlink_that_cannot_reach_github_keeps_the_link_unless_forced() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c", at(0)).await.unwrap();
    w.mock.lock().await.down = Some(502);
    assert!(matches!(
        w.flow.unlink(&ana, false, at(1)).await,
        Err(LinkError::ProviderUnavailable)
    ));
    assert!(w.flow.status(&ana).await.unwrap().is_some());
    let forced = w.flow.unlink(&ana, true, at(2)).await.unwrap();
    assert!(!forced.revoked_at_provider);
    assert!(w.links.is_empty());
    assert!(w.secrets.is_empty());
}

#[tokio::test]
async fn an_access_token_that_has_ended_is_refreshed_before_the_grant_is_revoked() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c", at(0)).await.unwrap();
    // nine hours later the 8 hour access token has ended
    let done = w.flow.unlink(&ana, false, at(9 * 3600)).await.unwrap();
    assert!(done.revoked_at_provider);
    let mock = w.mock.lock().await;
    assert_eq!(mock.calls.iter().filter(|c| *c == "token").count(), 2);
    assert!(
        mock.access.is_empty(),
        "the refreshed token's grant was revoked"
    );
    assert!(mock.calls.contains(&"revoke-grant".to_owned()));
}

#[tokio::test]
async fn a_refresh_that_is_refused_marks_the_link_and_the_unlink_still_removes_it() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c", at(0)).await.unwrap();
    // the person revoked the App at GitHub: its refresh token is dead
    w.mock.lock().await.refresh.clear();
    // the unlink tries a refresh once, which is refused
    let done = w.flow.unlink(&ana, false, at(9 * 3600)).await.unwrap();
    assert!(!done.revoked_at_provider);
    assert!(w.links.is_empty());
    assert!(w.secrets.is_empty());
    assert!(
        !w.mock
            .lock()
            .await
            .calls
            .contains(&"revoke-grant".to_owned())
    );
}

#[tokio::test]
async fn a_link_that_needs_the_person_is_unlinked_without_asking_github() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c", at(0)).await.unwrap();
    assert!(
        w.links
            .mark_needs_relink(
                &ana,
                LinkProvider::GitHub,
                orch_ports::ExternalId::new(583_231),
                at(5)
            )
            .await
            .unwrap()
    );
    let before = w.mock.lock().await.calls.len();
    let done = w.flow.unlink(&ana, false, at(6)).await.unwrap();
    assert!(!done.revoked_at_provider);
    assert_eq!(w.mock.lock().await.calls.len(), before);
    assert!(w.links.is_empty() && w.secrets.is_empty());
}

const TEN_MINUTES: SignedDuration = SignedDuration::from_mins(10);

#[tokio::test]
async fn a_lease_hands_out_the_token_for_its_time_and_never_longer() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c", at(0)).await.unwrap();
    let before = w.mock.lock().await.calls.len();
    let lease = w.flow.lease(&ana, TEN_MINUTES, at(60)).await.unwrap();
    assert_eq!(lease.expires_at(), at(60 + 600));
    assert!(lease.token().expose().starts_with(SENTINEL));
    // the token is the one sealed at the link, and a fresh one is not asked for
    assert_eq!(w.mock.lock().await.calls.len(), before);
    // the lease's Debug says nothing of the token
    assert!(!format!("{lease:?}").contains(SENTINEL));
}

#[tokio::test]
async fn a_token_that_would_end_within_the_lease_is_refreshed_first() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c", at(0)).await.unwrap();
    // 8 hours = 28800 s: 5 minutes before its end, with a lease of 10 minutes (and more than the
    // refresh margin of 2), the token would end within the lease
    let now = at(28_800 - 300);
    let lease = w.flow.lease(&ana, TEN_MINUTES, now).await.unwrap();
    assert_eq!(lease.expires_at(), now.checked_add(TEN_MINUTES).unwrap());
    assert!(
        lease.token().expose().ends_with("-access-2"),
        "a refreshed token"
    );
    assert_eq!(
        w.mock
            .lock()
            .await
            .calls
            .iter()
            .filter(|c| *c == "token")
            .count(),
        2
    );
}

#[tokio::test]
async fn nobody_who_never_linked_has_a_lease() {
    let w = world().await;
    let error = w
        .flow
        .lease(&person("nobody"), TEN_MINUTES, at(0))
        .await
        .unwrap_err();
    assert!(matches!(error, LinkError::NotLinked), "{error:?}");
}

#[tokio::test]
async fn a_link_that_needs_the_person_has_no_lease_and_github_is_not_asked() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c", at(0)).await.unwrap();
    w.links
        .mark_needs_relink(
            &ana,
            LinkProvider::GitHub,
            orch_ports::ExternalId::new(583_231),
            at(5),
        )
        .await
        .unwrap();
    let before = w.mock.lock().await.calls.len();
    let error = w.flow.lease(&ana, TEN_MINUTES, at(6)).await.unwrap_err();
    assert!(matches!(error, LinkError::NeedsRelink), "{error:?}");
    assert_eq!(w.mock.lock().await.calls.len(), before);
}

#[tokio::test]
async fn a_refresh_github_refuses_ends_the_lease_and_marks_the_link() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c", at(0)).await.unwrap();
    // the person revoked the App at GitHub
    w.mock.lock().await.refresh.clear();
    let error = w
        .flow
        .lease(&ana, TEN_MINUTES, at(9 * 3600))
        .await
        .unwrap_err();
    assert!(matches!(error, LinkError::NeedsRelink), "{error:?}");
    let link = w
        .links
        .get(&ana, LinkProvider::GitHub)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(link.state(), LinkState::NeedsRelink);
}

#[tokio::test]
async fn github_being_down_for_a_refresh_is_unavailable_and_keeps_the_link() {
    let w = world().await;
    let ana = person("ana");
    link(&w, &ana, 583_231, "c", at(0)).await.unwrap();
    w.mock.lock().await.down = Some(503);
    let error = w
        .flow
        .lease(&ana, TEN_MINUTES, at(9 * 3600))
        .await
        .unwrap_err();
    assert!(matches!(error, LinkError::ProviderUnavailable), "{error:?}");
    let link = w
        .links
        .get(&ana, LinkProvider::GitHub)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(link.state(), LinkState::Linked);
}

#[tokio::test]
async fn a_person_leases_only_their_own_token() {
    let w = world().await;
    let (ana, bob) = (person("ana"), person("bob"));
    link(&w, &ana, 583_231, "c1", at(0)).await.unwrap();
    link(&w, &bob, 9_001, "c2", at(0)).await.unwrap();
    let a = w.flow.lease(&ana, TEN_MINUTES, at(1)).await.unwrap();
    let b = w.flow.lease(&bob, TEN_MINUTES, at(1)).await.unwrap();
    assert_ne!(a.token().expose(), b.token().expose());
    let mock = w.mock.lock().await;
    assert_eq!(mock.access[a.token().expose()], 583_231);
    assert_eq!(mock.access[b.token().expose()], 9_001);
}

#[tokio::test]
async fn no_secret_is_in_an_error_a_debug_or_a_log() {
    use std::io::Write;
    use tracing_subscriber::fmt::MakeWriter;

    #[derive(Clone, Default)]
    struct Capture(Arc<orch_cell::Cell<Vec<u8>>>);
    impl Write for Capture {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.with(|kept| kept.extend_from_slice(buf));
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl<'a> MakeWriter<'a> for Capture {
        type Writer = Capture;
        fn make_writer(&'a self) -> Capture {
            self.clone()
        }
    }
    let capture = Capture::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(capture.clone())
        .with_max_level(tracing::Level::TRACE)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let w = world().await;
    let ana = person("ana");
    let mut shown = String::new();
    let started = w.flow.begin(&ana, REDIRECT, at(0)).await.unwrap();
    shown.push_str(&format!("{started:?}"));
    let state = authorize(&w.mock, &started.authorize_url, 583_231, "c").await;
    let linked = w.flow.complete(&ana, "c", &state, at(1)).await.unwrap();
    shown.push_str(&format!("{linked:?} {:?}", w.flow));
    // every refusal on the way
    w.mock.lock().await.down = Some(500);
    shown.push_str(&format!("{:?}", w.flow.unlink(&ana, false, at(2)).await));
    shown.push_str(&format!("{:?}", link(&w, &ana, 9_001, "c9", at(3)).await));
    w.mock.lock().await.down = None;
    // a lease, and every refusal of one: the token is in the answer and in nothing that is shown or logged
    let lease = w.flow.lease(&ana, TEN_MINUTES, at(4)).await.unwrap();
    shown.push_str(&format!("{lease:?}"));
    shown.push_str(&format!(
        "{:?}",
        w.flow.lease(&person("nobody"), TEN_MINUTES, at(4)).await
    ));
    for error in [
        LinkError::NotLinked,
        LinkError::NeedsRelink,
        LinkError::UnknownFlow,
        LinkError::AccountTaken,
        LinkError::NoRefreshToken,
        LinkError::AuthorizationRefused,
        LinkError::ProviderUnavailable,
        LinkError::RedirectNotListed,
    ] {
        shown.push_str(&format!("{error} {error:?}"));
    }
    w.flow.unlink(&ana, false, at(9 * 3600)).await.unwrap();
    let logs = String::from_utf8(capture.0.with(|kept| kept.clone())).unwrap();
    for text in [shown, logs] {
        assert!(!text.contains(SENTINEL), "{text}");
        assert!(!text.contains(CLIENT_SECRET), "{text}");
        assert!(!text.contains(&state), "{text}");
        assert!(!text.contains("ana@example.test"), "{text}");
        assert!(!text.contains("octocat"), "{text}");
    }
    let _ = SignedDuration::ZERO;
}
