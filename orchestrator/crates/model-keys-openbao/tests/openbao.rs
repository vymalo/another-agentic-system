//! The write-only vault against an in-process stand-in of OpenBao KV v2 and the Kubernetes login, written from
//! OpenBao's documented API: what it sends, that it never asks to read, and that nothing it says holds a key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::routing::{any, post};
use orch_core::ProviderId;
use orch_model_keys_openbao::{BaoAuth, BuildError, OpenBaoModelKeys, OpenBaoModelKeysConfig};
use orch_ports::{ModelKeyVault, ModelKeyVaultError, SecretMaterial};
use secrecy::SecretString;
use serde_json::{Value, json};
use tokio::sync::Mutex;

const CLIENT_TOKEN: &str = "s.SENTINEL-CLIENT-TOKEN-abcdef";
const SA_JWT: &str = "SENTINEL-SA-JWT-0123456789";
const KEY: &str = "sk-SENTINEL-KEY-0123456789";

#[derive(Default)]
struct Fake {
    /// every request that is not a login: method, path, body
    seen: Mutex<Vec<(String, String, Value)>>,
    logins: AtomicUsize,
    version: AtomicUsize,
    /// the first request with the first token is refused (an expired token)
    stale_first: bool,
    /// every data request is refused
    deny: bool,
    /// every data request fails with this status
    fail: Option<u16>,
}

type Shared = Arc<Fake>;

async fn login(State(f): State<Shared>, Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    f.logins.fetch_add(1, Ordering::SeqCst);
    if body["role"] != "orch-model-keys" || body["jwt"] != SA_JWT {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"errors": ["permission denied"]})),
        );
    }
    (
        StatusCode::OK,
        Json(json!({"auth": {"client_token": CLIENT_TOKEN}})),
    )
}

async fn kv(
    State(f): State<Shared>,
    method: Method,
    Path(path): Path<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> (StatusCode, Json<Value>) {
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let n = f.seen.lock().await.len();
    f.seen
        .lock()
        .await
        .push((method.to_string(), path.clone(), body.clone()));
    if f.deny
        || headers.get("x-vault-token").and_then(|v| v.to_str().ok()) != Some(CLIENT_TOKEN)
        || (f.stale_first && n == 0)
    {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"errors": ["permission denied"]})),
        );
    }
    if let Some(status) = f.fail {
        return (
            StatusCode::from_u16(status).unwrap(),
            Json(json!({"errors": [KEY]})),
        );
    }
    if path.starts_with("secret/data/") && method == Method::POST {
        let v = f.version.fetch_add(1, Ordering::SeqCst) + 1;
        return (
            StatusCode::OK,
            Json(json!({"data": {"version": v, "created_time": "2026-12-19T10:00:00Z"}})),
        );
    }
    (StatusCode::NO_CONTENT, Json(Value::Null))
}

async fn serve(fake: Fake) -> (String, Shared) {
    let fake = Arc::new(fake);
    let app = Router::new()
        .route("/v1/auth/kubernetes/login", post(login))
        .route("/v1/{*path}", any(kv))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (address, fake)
}

async fn vault(address: &str, jwt_file: &std::path::Path) -> OpenBaoModelKeys {
    OpenBaoModelKeys::new(OpenBaoModelKeysConfig {
        address: address.to_owned(),
        mount: "secret".to_owned(),
        path_prefix: "people".to_owned(),
        auth: BaoAuth::Kubernetes {
            role: "orch-model-keys".to_owned(),
            mount: "kubernetes".to_owned(),
            token_file: jwt_file.to_path_buf(),
        },
        ca_pem: None,
        timeout: Duration::from_secs(5),
        allow_insecure: true,
    })
    .unwrap()
}

fn jwt_file() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "orch-mk-jwt-{}-{}",
        std::process::id(),
        uuid_like()
    ));
    std::fs::write(&path, format!("{SA_JWT}\n")).unwrap();
    path
}

fn uuid_like() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn key() -> SecretMaterial {
    SecretMaterial::new(KEY.as_bytes()).unwrap()
}

/// The opaque id of a person: random, kept with them, never their own id.
const VAULT_ID: &str = "0123456789abcdef0123456789abcdef";

fn person() -> &'static str {
    VAULT_ID
}

fn openai() -> ProviderId {
    ProviderId::parse("openai").unwrap()
}

#[tokio::test]
async fn a_write_posts_the_key_to_the_persons_path_and_answers_the_version() {
    let (address, fake) = serve(Fake::default()).await;
    let bao = vault(&address, &jwt_file()).await;
    let v1 = bao.write(person(), &openai(), &key()).await.unwrap();
    let v2 = bao.write(person(), &openai(), &key()).await.unwrap();
    assert_eq!((v1, v2), (1, 2));
    let seen = fake.seen.lock().await;
    assert_eq!(seen[0].0, "POST");
    assert_eq!(
        seen[0].1,
        "secret/data/people/0123456789abcdef0123456789abcdef/model-keys/openai"
    );
    assert_eq!(seen[0].2, json!({"data": {"key": KEY}}));
    assert_eq!(
        fake.logins.load(Ordering::SeqCst),
        1,
        "one login serves both"
    );
}

#[tokio::test]
async fn a_destroy_names_the_version_and_a_delete_takes_the_metadata() {
    let (address, fake) = serve(Fake::default()).await;
    let bao = vault(&address, &jwt_file()).await;
    bao.destroy(person(), &openai(), &[3]).await.unwrap();
    bao.delete(person(), &openai()).await.unwrap();
    let seen = fake.seen.lock().await;
    assert_eq!(seen[0].0, "PUT");
    assert_eq!(
        seen[0].1,
        "secret/destroy/people/0123456789abcdef0123456789abcdef/model-keys/openai"
    );
    assert_eq!(seen[0].2, json!({"versions": [3]}));
    assert_eq!(seen[1].0, "DELETE");
    assert_eq!(
        seen[1].1,
        "secret/metadata/people/0123456789abcdef0123456789abcdef/model-keys/openai"
    );
}

#[tokio::test]
async fn one_destroy_names_every_version_given_and_never_an_empty_list() {
    let (address, fake) = serve(Fake::default()).await;
    let bao = vault(&address, &jwt_file()).await;
    bao.destroy(person(), &openai(), &[1, 2, 5]).await.unwrap();
    assert!(matches!(
        bao.destroy(person(), &openai(), &[]).await,
        Err(ModelKeyVaultError::Refused)
    ));
    let seen = fake.seen.lock().await;
    assert_eq!(seen.len(), 1, "the empty list sent nothing");
    assert_eq!(seen[0].2, json!({"versions": [1, 2, 5]}));
}

#[tokio::test]
async fn it_never_reads_and_never_lists() {
    let (address, fake) = serve(Fake::default()).await;
    let bao = vault(&address, &jwt_file()).await;
    bao.write(person(), &openai(), &key()).await.unwrap();
    bao.destroy(person(), &openai(), &[1]).await.unwrap();
    bao.delete(person(), &openai()).await.unwrap();
    let seen = fake.seen.lock().await;
    assert!(
        seen.iter()
            .all(|(method, _, _)| matches!(method.as_str(), "POST" | "PUT" | "DELETE")),
        "{seen:?}"
    );
}

#[tokio::test]
async fn an_expired_token_is_one_fresh_login_then_the_write() {
    let (address, fake) = serve(Fake {
        stale_first: true,
        ..Fake::default()
    })
    .await;
    let bao = vault(&address, &jwt_file()).await;
    assert_eq!(bao.write(person(), &openai(), &key()).await.unwrap(), 1);
    assert_eq!(fake.logins.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_refusal_is_refused_and_a_failure_is_unavailable_and_neither_holds_the_key() {
    let (address, _) = serve(Fake {
        deny: true,
        ..Fake::default()
    })
    .await;
    let err = vault(&address, &jwt_file())
        .await
        .write(person(), &openai(), &key())
        .await
        .unwrap_err();
    assert!(matches!(err, ModelKeyVaultError::Refused), "{err:?}");
    let (address, _) = serve(Fake {
        fail: Some(503),
        ..Fake::default()
    })
    .await;
    let err = vault(&address, &jwt_file())
        .await
        .write(person(), &openai(), &key())
        .await
        .unwrap_err();
    assert!(matches!(err, ModelKeyVaultError::Unavailable), "{err:?}");
    for text in [format!("{err}"), format!("{err:?}")] {
        for secret in [KEY, CLIENT_TOKEN, SA_JWT] {
            assert!(!text.contains(secret), "{text}");
        }
    }
}

#[tokio::test]
async fn an_unreachable_vault_is_unavailable() {
    let bao = vault("http://127.0.0.1:1", &jwt_file()).await;
    let err = bao.write(person(), &openai(), &key()).await.unwrap_err();
    assert!(matches!(err, ModelKeyVaultError::Unavailable), "{err:?}");
}

#[tokio::test]
async fn an_id_that_is_not_a_vault_id_is_refused_before_any_request() {
    let (address, fake) = serve(Fake::default()).await;
    let bao = vault(&address, &jwt_file()).await;
    // an e-mail address, a path, a `+` and a short id are all refused: the person's own id is never in a path
    for bad in [
        "../other",
        "a/b",
        "",
        "..",
        "ann+tag@example.org",
        "a b",
        "0123",
        "0123456789ABCDEF0123456789ABCDEF",
    ] {
        let err = bao.write(bad, &openai(), &key()).await.unwrap_err();
        assert!(
            matches!(err, ModelKeyVaultError::Refused),
            "{bad:?}: {err:?}"
        );
    }
    assert!(fake.seen.lock().await.is_empty());
    assert_eq!(fake.logins.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn erasing_a_person_deletes_the_path_of_every_provider_named_and_is_idempotent() {
    let (address, fake) = serve(Fake::default()).await;
    let bao = vault(&address, &jwt_file()).await;
    let providers = [openai(), ProviderId::parse("mistral").unwrap()];
    bao.erase_person(person(), &providers).await.unwrap();
    bao.erase_person(person(), &providers).await.unwrap();
    let seen = fake.seen.lock().await;
    assert_eq!(seen.len(), 4);
    assert!(seen.iter().all(|(m, p, _)| m == "DELETE"
        && p.starts_with("secret/metadata/people/0123456789abcdef0123456789abcdef/model-keys/")));
    assert!(
        seen.iter()
            .all(|(_, p, _)| !p.contains("sub-") && !p.contains('@'))
    );
}

#[tokio::test]
async fn an_http_address_is_refused_unless_the_configuration_allows_it() {
    let cfg = |allow| OpenBaoModelKeysConfig {
        address: "http://bao.example:8200".to_owned(),
        mount: "secret".to_owned(),
        path_prefix: "people".to_owned(),
        auth: BaoAuth::Token(SecretString::from("t".to_owned())),
        ca_pem: None,
        timeout: Duration::from_secs(1),
        allow_insecure: allow,
    };
    assert!(matches!(
        OpenBaoModelKeys::new(cfg(false)),
        Err(BuildError::Insecure)
    ));
    assert!(OpenBaoModelKeys::new(cfg(true)).is_ok());
}

#[tokio::test]
async fn the_debug_of_the_vault_and_its_config_holds_no_token() {
    let (address, _) = serve(Fake::default()).await;
    let bao = vault(&address, &jwt_file()).await;
    bao.write(person(), &openai(), &key()).await.unwrap();
    let text = format!("{bao:?}");
    assert!(!text.contains(CLIENT_TOKEN) && !text.contains(SA_JWT) && !text.contains(KEY));
    let cfg = format!(
        "{:?}",
        BaoAuth::Token(SecretString::from(CLIENT_TOKEN.to_owned()))
    );
    assert!(!cfg.contains(CLIENT_TOKEN));
}
