//! The OpenBao reader against an in-process stand-in of KV v2 and the Kubernetes login, written from OpenBao's
//! documented API: what it asks, which secrets it returns, and that nothing it says holds a value.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::Json;
use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use futures::StreamExt;
use orch_github_apps::{
    OpenBaoAuth, OpenBaoWebhookConfig, OpenBaoWebhookSecrets, WebhookSecretSource,
};
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};

const CLIENT_TOKEN: &str = "s.SENTINEL-CLIENT-TOKEN-abcdef";
const SA_JWT: &str = "SENTINEL-SA-JWT-0123456789";

#[derive(Default)]
struct Fake {
    /// `path` to its versions, oldest first.
    secrets: HashMap<String, Vec<Option<String>>>,
    logins: AtomicUsize,
    reads: AtomicUsize,
    /// A token the first read is refused for (an expired one).
    stale_first: bool,
    wrong_role: bool,
}

type Shared = Arc<Fake>;

async fn login(State(f): State<Shared>, Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    f.logins.fetch_add(1, Ordering::SeqCst);
    if f.wrong_role || body["role"] != "orch-hooks" || body["jwt"] != SA_JWT {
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

async fn read(
    State(f): State<Shared>,
    Path(path): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> (StatusCode, Json<Value>) {
    let n = f.reads.fetch_add(1, Ordering::SeqCst);
    if headers.get("x-vault-token").and_then(|v| v.to_str().ok()) != Some(CLIENT_TOKEN)
        || (f.stale_first && n == 0)
    {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"errors": ["permission denied"]})),
        );
    }
    let Some(versions) = f.secrets.get(&path) else {
        return (StatusCode::NOT_FOUND, Json(json!({"errors": []})));
    };
    let version: usize = q
        .get("version")
        .and_then(|v| v.parse().ok())
        .unwrap_or(versions.len());
    let Some(entry) = versions.get(version.wrapping_sub(1)) else {
        return (StatusCode::NOT_FOUND, Json(json!({"errors": []})));
    };
    let data = entry
        .as_ref()
        .map(|s| json!({"private_key": "SENTINEL-PEM", "webhook_secret": s}));
    (
        StatusCode::OK,
        Json(json!({"data": {"data": data, "metadata": {"version": version}}})),
    )
}

async fn serve(fake: Fake) -> (String, Shared) {
    let fake = Arc::new(fake);
    let app = Router::new()
        .route("/v1/auth/kubernetes/login", post(login))
        .route("/v1/secret/data/{*path}", get(read))
        .with_state(Arc::clone(&fake));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}"), fake)
}

fn reader(address: &str, token_file: &std::path::Path) -> OpenBaoWebhookSecrets {
    OpenBaoWebhookSecrets::new(OpenBaoWebhookConfig {
        address: address.to_owned(),
        mount: "secret".to_owned(),
        auth: OpenBaoAuth::Kubernetes {
            role: "orch-hooks".to_owned(),
            mount: "kubernetes".to_owned(),
            token_file: token_file.to_owned(),
        },
        ca_pem: None,
        timeout: Duration::from_secs(5),
    })
    .unwrap()
}

fn token_file() -> (tempfile_like::Dir, std::path::PathBuf) {
    let dir = tempfile_like::Dir::new();
    let path = dir.path().join("token");
    std::fs::write(&path, format!("{SA_JWT}\n")).unwrap();
    (dir, path)
}

/// A temporary directory with no dependency.
mod tempfile_like {
    pub struct Dir(std::path::PathBuf);
    impl Dir {
        pub fn new() -> Self {
            let p = std::env::temp_dir().join(format!("orch-gha-{}", uuid_like()));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        pub fn path(&self) -> &std::path::Path {
            &self.0
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn uuid_like() -> String {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        format!("{n}-{}", std::process::id())
    }
}

fn secrets_of(v: &[SecretString]) -> Vec<&str> {
    v.iter().map(ExposeSecret::expose_secret).collect()
}

fn one(path: &str, versions: &[Option<&str>]) -> Fake {
    Fake {
        secrets: HashMap::from([(
            path.to_owned(),
            versions.iter().map(|v| v.map(str::to_owned)).collect(),
        )]),
        ..Fake::default()
    }
}

#[tokio::test]
async fn the_current_secret_is_read_over_the_kubernetes_login() {
    let (address, fake) = serve(one("github-apps/4242", &[Some("only-one")])).await;
    let (_dir, file) = token_file();
    let got = reader(&address, &file)
        .webhook_secrets("github-apps/4242")
        .await
        .unwrap();
    assert_eq!(secrets_of(&got), ["only-one"]);
    assert_eq!(fake.logins.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn during_a_rotation_the_version_before_is_returned_too() {
    let (address, _) = serve(one(
        "github-apps/4242",
        &[Some("oldest"), Some("previous"), Some("current")],
    ))
    .await;
    let (_dir, file) = token_file();
    let got = reader(&address, &file)
        .webhook_secrets("github-apps/4242")
        .await
        .unwrap();
    assert_eq!(secrets_of(&got), ["current", "previous"]);
}

#[tokio::test]
async fn a_previous_version_that_is_gone_is_no_error() {
    let (address, _) = serve(one("github-apps/4242", &[None, Some("current")])).await;
    let (_dir, file) = token_file();
    let got = reader(&address, &file)
        .webhook_secrets("github-apps/4242")
        .await
        .unwrap();
    assert_eq!(secrets_of(&got), ["current"]);
}

#[tokio::test]
async fn a_token_openbao_no_longer_accepts_is_replaced_once() {
    let mut fake = one("github-apps/4242", &[Some("only-one")]);
    fake.stale_first = true;
    let (address, fake) = serve(fake).await;
    let (_dir, file) = token_file();
    let got = reader(&address, &file)
        .webhook_secrets("github-apps/4242")
        .await
        .unwrap();
    assert_eq!(secrets_of(&got), ["only-one"]);
    assert_eq!(
        fake.logins.load(Ordering::SeqCst),
        2,
        "one login, one more after the refusal"
    );
}

#[tokio::test]
async fn an_app_with_no_secret_is_an_error() {
    let (address, _) = serve(Fake::default()).await;
    let (_dir, file) = token_file();
    let e = reader(&address, &file)
        .webhook_secrets("github-apps/9")
        .await
        .unwrap_err();
    assert!(e.0.contains("no webhook secret"), "{e}");
}

#[tokio::test]
async fn a_refused_login_is_an_error_that_holds_no_value() {
    let mut fake = one("github-apps/4242", &[Some("only-one")]);
    fake.wrong_role = true;
    let (address, _) = serve(fake).await;
    let (_dir, file) = token_file();
    let e = reader(&address, &file)
        .webhook_secrets("github-apps/4242")
        .await
        .unwrap_err();
    let shown = format!("{e} {e:?}");
    for value in [
        SA_JWT,
        CLIENT_TOKEN,
        "only-one",
        "SENTINEL-PEM",
        "4242",
        &address,
    ] {
        assert!(!shown.contains(value), "{shown}");
    }
}

#[tokio::test]
async fn a_path_that_climbs_is_refused_before_anything_is_sent() {
    let (address, fake) = serve(Fake::default()).await;
    let (_dir, file) = token_file();
    let r = reader(&address, &file);
    for path in ["../x", "github-apps/../x", "", "a b"] {
        assert!(r.webhook_secrets(path).await.is_err(), "{path:?}");
    }
    assert_eq!(fake.logins.load(Ordering::SeqCst), 0);
}

#[test]
fn a_bad_address_mount_or_ca_is_refused() {
    let base = |address: &str, mount: &str, ca: Option<&str>| {
        OpenBaoWebhookSecrets::new(OpenBaoWebhookConfig {
            address: address.to_owned(),
            mount: mount.to_owned(),
            auth: OpenBaoAuth::Token(SecretString::from("t".to_owned())),
            ca_pem: ca.map(str::to_owned),
            timeout: Duration::from_secs(1),
        })
    };
    assert!(base("https://bao:8200", "secret", None).is_ok());
    assert!(base("ftp://bao", "secret", None).is_err());
    assert!(base("https://u:p@bao", "secret", None).is_err());
    assert!(base("https://bao", "se cret", None).is_err());
    assert!(base("https://bao", "secret", Some("not pem")).is_err());
}

/// A body over the cap that then never ends: only a reader that stops at the cap gets past it.
async fn unending() -> axum::body::Body {
    let over = std::iter::repeat_n(vec![b' '; 64 * 1024], 5);
    axum::body::Body::from_stream(
        futures::stream::iter(over.map(Ok::<_, std::convert::Infallible>))
            .chain(futures::stream::pending()),
    )
}

#[tokio::test]
async fn an_answer_over_the_cap_is_refused_without_reading_the_rest() {
    let (_dir, token) = token_file();
    let flood_login = Router::new().route("/v1/auth/kubernetes/login", post(unending));
    let flood_read = Router::new()
        .route("/v1/auth/kubernetes/login", post(login))
        .route("/v1/secret/data/{*path}", get(unending))
        .with_state(Arc::new(Fake::default()));
    for (app, said) in [
        (flood_login, "the login answer is too large"),
        (flood_read, "the read answer is too large"),
    ] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let err = reader(&address, &token)
            .webhook_secrets("apps/one")
            .await
            .unwrap_err();
        assert!(err.to_string().contains(said), "{err}");
    }
}
