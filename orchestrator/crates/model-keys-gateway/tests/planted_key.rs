//! A key that is planted appears in no log, no error, no `Debug`, no row, no trail line and no request to the
//! gateway: in every path of the service over the real adapters, the failures and the timeout included. The vault's
//! write is the one place it travels, which the test shows so that its search is known to find it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeSet;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};

use orch_cell::Cell;

/// Tests that capture the log take turns: the interest of a callsite is cached across threads, so two capturing
/// subscribers at once can hide an event from one of them.
static CAPTURING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The one subscriber of this test binary, installed once for the whole process: the interest of a callsite is cached
/// across threads, and a subscriber that a test sets for its own thread can miss an event whose callsite another test
/// registered first. The log tests clear its buffer, run in turns (`CAPTURING`) and read it.
fn capture() -> &'static Log {
    static ONCE: tokio::sync::OnceCell<Log> = tokio::sync::OnceCell::const_new();
    orch_cell::get_or_init(&ONCE, || {
        let captured = Log::default();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(captured.clone())
            .with_ansi(false)
            .finish();
        let _ = tracing::subscriber::set_global_default(subscriber);
        captured
    })
}
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use orch_app::{ModelKeyRefusal, ModelKeyService, ModelKeySettings};
use orch_core::{ProviderId, Timestamp, UserId};
use orch_leaf::testkit::installed_signing;
use orch_model_keys_gateway::{GatewayConfig, HttpModelKeyGateway};
use orch_model_keys_openbao::{BaoAuth, OpenBaoModelKeys, OpenBaoModelKeysConfig};
use orch_ports::memory::{MemoryModelKeyStore, MemoryModelKeys};
use orch_ports::{ModelKeyStore, Principal, SecretMaterial};
use secrecy::SecretString;

const KEY: &str = "sk-PLANTED-0123456789-aaaaaaaaaaaa";
const KEY2: &str = "sk-PLANTED-0123456789-bbbbbbbbbbbb";

#[derive(Debug, Clone)]
struct Seen {
    method: String,
    target: String,
    headers: String,
    body: Vec<u8>,
}

#[derive(Clone)]
struct Stub {
    seen: Arc<Cell<Vec<Seen>>>,
    /// 0: answer well; any other: that status
    status: Arc<AtomicU16>,
    version: Arc<AtomicU64>,
    gateway: bool,
}

async fn handle(
    State(stub): State<Stub>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    stub.seen.with(|v| {
        v.push(Seen {
            method: method.to_string(),
            target: uri.to_string(),
            headers: format!("{headers:?}"),
            body: body.to_vec(),
        })
    });
    let fail = stub.status.load(Ordering::SeqCst);
    if fail == 999 {
        // the connection ends with no answer, as a gateway that fell over does
        tokio::time::sleep(Duration::from_millis(50)).await;
        return StatusCode::BAD_GATEWAY.into_response();
    }
    if fail != 0 {
        return (
            StatusCode::from_u16(fail).unwrap(),
            cbor(&serde_json::json!({"class": "auth", "message": "x"})),
        )
            .into_response();
    }
    if stub.gateway {
        return match method {
            Method::PUT if !uri.path().ends_with("/cap") => (
                StatusCode::OK,
                cbor(&serde_json::json!({"models": [{"name": "own.openai.gpt-5", "id": "gpt-5", "label": "GPT 5"}]})),
            )
                .into_response(),
            _ => StatusCode::NO_CONTENT.into_response(),
        };
    }
    match method {
        Method::POST => {
            let v = stub.version.fetch_add(1, Ordering::SeqCst) + 1;
            (
                StatusCode::OK,
                serde_json::json!({"data": {"version": v}}).to_string(),
            )
                .into_response()
        }
        _ => StatusCode::NO_CONTENT.into_response(),
    }
}

fn cbor(json: &serde_json::Value) -> Vec<u8> {
    let mut out = Vec::new();
    ciborium::into_writer(json, &mut out).unwrap();
    out
}

async fn serve(gateway: bool) -> (String, Stub) {
    let stub = Stub {
        seen: Arc::default(),
        status: Arc::default(),
        version: Arc::default(),
        gateway,
    };
    let app = Router::new().fallback(handle).with_state(stub.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, stub)
}

#[derive(Clone, Default)]
struct Log(Arc<Cell<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.with(|v| v.extend_from_slice(buf));
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Log {
    type Writer = Log;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

fn secret(text: &str) -> SecretMaterial {
    SecretMaterial::new(text.as_bytes()).unwrap()
}

fn at(n: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + n).unwrap()
}

struct World {
    service: ModelKeyService,
    store: MemoryModelKeyStore,
    vault: Stub,
    gateway: Stub,
}

async fn world() -> World {
    let (vault_url, vault) = serve(false).await;
    let (gateway_url, gateway) = serve(true).await;
    let (signing, _) = installed_signing();
    let store = MemoryModelKeyStore::new();
    let service = ModelKeyService::new(
        store.clone(),
        OpenBaoModelKeys::new(OpenBaoModelKeysConfig {
            address: vault_url,
            mount: "secret".to_owned(),
            path_prefix: "people".to_owned(),
            auth: BaoAuth::Token(SecretString::from("dev-token")),
            ca_pem: None,
            timeout: Duration::from_secs(5),
            allow_insecure: true,
        })
        .unwrap(),
        HttpModelKeyGateway::new(
            &GatewayConfig {
                base_url: gateway_url,
                audience: "gateway".to_owned(),
                ca_pem: None,
            },
            Some(signing),
        )
        .unwrap(),
        ModelKeySettings::new(BTreeSet::from([ProviderId::parse("openai").unwrap()])),
    );
    World {
        service,
        store,
        vault,
        gateway,
    }
}

fn me() -> Principal {
    Principal::of(UserId::new("ana-sub"))
}

fn ent() -> [u8; 16] {
    [9; 16]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_planted_key_is_in_no_log_error_row_trail_or_request_to_the_gateway_in_any_path() {
    let _serial = CAPTURING.lock().await;
    let log = capture();
    log.0.set(Vec::new());
    let w = world().await;
    let mut shown: Vec<String> = Vec::new();
    let mut note = |label: &str, what: String| shown.push(format!("{label}: {what}"));

    // a good set, then a good replacement
    note(
        "set",
        format!(
            "{:?}",
            w.service
                .set(&me(), "openai", &secret(KEY), at(1), ent())
                .await
        ),
    );
    note(
        "replace",
        format!(
            "{:?}",
            w.service
                .set(&me(), "openai", &secret(KEY2), at(2), ent())
                .await
        ),
    );
    let rows_after_good = w.store.list(&me().user).await.unwrap();
    assert_eq!(rows_after_good[0].version, 2);

    // the gateway refuses the next key: the version it wrote is destroyed and the old key serves
    w.gateway.status.store(422, Ordering::SeqCst);
    let refused = w
        .service
        .set(&me(), "openai", &secret(KEY), at(3), ent())
        .await;
    note("refused", format!("{refused:?}"));
    assert!(refused.is_err());
    let after = w.store.list(&me().user).await.unwrap();
    assert_eq!(after[0].version, 2, "the earlier key keeps serving");
    assert!(
        w.vault
            .seen
            .get()
            .iter()
            .any(|r| r.method == "PUT" && r.target.contains("/destroy/")),
        "the version that did not pass is destroyed"
    );

    // the gateway is down, answers 503, or ends the connection
    for status in [503, 999] {
        w.gateway.status.store(status, Ordering::SeqCst);
        let r = w
            .service
            .set(&me(), "openai", &secret(KEY), at(4), ent())
            .await;
        note("gateway down", format!("{r:?}"));
        assert!(r.is_err());
        assert_eq!(w.store.list(&me().user).await.unwrap()[0].version, 2);
    }
    w.gateway.status.store(0, Ordering::SeqCst);

    // the vault is down: nothing is kept and the gateway is not asked
    let gateway_calls = w.gateway.seen.read(Vec::len);
    w.vault.status.store(503, Ordering::SeqCst);
    let r = w
        .service
        .set(&me(), "openai", &secret(KEY2), at(5), ent())
        .await;
    note("vault down", format!("{r:?}"));
    assert!(!r.unwrap_err().to_string().contains("PLANTED"));
    assert_eq!(w.gateway.seen.read(Vec::len), gateway_calls);
    assert_eq!(w.store.list(&me().user).await.unwrap()[0].version, 2);
    w.vault.status.store(0, Ordering::SeqCst);

    // a cap, a list, a delete and an erase, with the gateway failing and then not
    note(
        "cap",
        format!(
            "{:?}",
            w.service.set_cap(&me(), "openai", Some(10), at(6)).await
        ),
    );
    w.gateway.status.store(503, Ordering::SeqCst);
    note(
        "cap down",
        format!(
            "{:?}",
            w.service.set_cap(&me(), "openai", Some(20), at(7)).await
        ),
    );
    w.service.sync_status(&me().user, at(8), ent()).await;
    note("list", format!("{:?}", w.service.list(&me()).await));
    let erase = w.service.erase_person(&me().user, ent()).await;
    note("erase down", format!("{erase:?}"));
    assert!(erase.is_err());
    assert_eq!(
        w.store.list(&me().user).await.unwrap().len(),
        1,
        "the rows stay for the retry"
    );
    w.gateway.status.store(0, Ordering::SeqCst);
    note(
        "delete",
        format!(
            "{:?}",
            w.service.delete(&me(), "openai", at(9), ent()).await
        ),
    );
    note(
        "erase",
        format!("{:?}", w.service.erase_person(&me().user, ent()).await),
    );
    assert!(w.store.list(&me().user).await.unwrap().is_empty());
    assert!(w.store.events(&me().user).await.unwrap().is_empty());

    // what the stores hold and what the person was shown: no key, no part of one
    for line in &shown {
        assert!(!line.contains("PLANTED"), "{line}");
    }
    let log = String::from_utf8(log.0.get()).unwrap();
    assert!(!log.contains("PLANTED"), "{log}");

    // the gateway never saw a key: not in a path, a header or a body
    for request in w.gateway.seen.get().iter() {
        assert!(!contains(&request.body, "PLANTED"), "{request:?}");
        assert!(!request.headers.contains("PLANTED") && !request.target.contains("PLANTED"));
    }
    // the vault saw it where it had to: in the body of a write, and nowhere else
    let vault = w.vault.seen.get();
    let holding: Vec<_> = vault
        .iter()
        .filter(|r| contains(&r.body, "PLANTED"))
        .collect();
    assert!(!holding.is_empty(), "the search finds the key where it is");
    assert!(
        holding
            .iter()
            .all(|r| r.method == "POST" && r.target.contains("/data/"))
    );
    assert!(
        vault
            .iter()
            .all(|r| !r.headers.contains("PLANTED") && !r.target.contains("PLANTED"))
    );
}

#[tokio::test(start_paused = true)]
async fn a_gateway_that_hangs_leaves_nothing_half_done_and_no_key_anywhere() {
    let _serial = CAPTURING.lock().await;
    let log = capture();
    log.0.set(Vec::new());
    // the vault in memory (no I/O under a paused clock), the gateway real and hanging
    let (url, _hits) = hang().await;
    let (signing, _) = installed_signing();
    let keys = MemoryModelKeys::new();
    keys.accept(KEY);
    let store = MemoryModelKeyStore::new();
    let service = ModelKeyService::new(
        store.clone(),
        keys.clone(),
        HttpModelKeyGateway::new(
            &GatewayConfig {
                base_url: url,
                audience: "gateway".to_owned(),
                ca_pem: None,
            },
            Some(signing),
        )
        .unwrap(),
        ModelKeySettings::new(BTreeSet::from([ProviderId::parse("openai").unwrap()])),
    );
    let r = service
        .set(&me(), "openai", &secret(KEY), at(1), ent())
        .await;
    assert_eq!(
        r.unwrap_err().to_string(),
        ModelKeyRefusal::Unavailable.to_string()
    );
    assert!(store.list(&me().user).await.unwrap().is_empty(), "no row");
    assert_eq!(
        keys.versions_held(),
        0,
        "the version that was written is destroyed"
    );
    let log = String::from_utf8(log.0.get()).unwrap();
    assert!(!log.contains("PLANTED"), "{log}");
}

async fn hang() -> (String, ()) {
    let app = Router::new().fallback(|| async {
        tokio::time::sleep(Duration::from_secs(600)).await;
        StatusCode::OK
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, ())
}
