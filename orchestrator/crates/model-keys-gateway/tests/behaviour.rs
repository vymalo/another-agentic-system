//! What the adapter does around the golden answers: https only, a leaf or nothing, retries (a check never, a forget
//! once), a gateway that hangs, and the gateway's words reaching no error and no log.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use orch_cell::Cell;

/// Tests that capture the log take turns: the interest of a callsite is cached across threads, so two capturing
/// subscribers at once can hide an event from one of them.
static CAPTURING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The one subscriber of this test binary, installed once for the whole process: the interest of a callsite is cached
/// across threads, and a subscriber that a test sets for its own thread can miss an event whose callsite another test
/// registered first. The log tests clear its buffer, run in turns (`CAPTURING`) and read it.
fn capture() -> &'static Captured {
    static ONCE: tokio::sync::OnceCell<Captured> = tokio::sync::OnceCell::const_new();
    orch_cell::get_or_init(&ONCE, || {
        let captured = Captured::default();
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
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use orch_core::{ProviderId, UserId};
use orch_leaf::testkit::installed_signing;
use orch_model_keys_gateway::{BuildError, GatewayConfig, HttpModelKeyGateway};
use orch_ports::{ModelKeyGateway, ModelKeyGatewayError};

const WORDS: &str = "PLANTED-PROVIDER-WORDS-sk-live-0123456789";

#[derive(Clone)]
struct Behaviour {
    hits: Arc<AtomicUsize>,
    status: StatusCode,
    hang: bool,
}

async fn handle(State(b): State<Behaviour>) -> Response {
    b.hits.fetch_add(1, Ordering::SeqCst);
    if b.hang {
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
    // a body that holds the provider's words, which no caller may see
    let mut body = Vec::new();
    ciborium::into_writer(
        &serde_json::json!({"class": "auth", "message": WORDS}),
        &mut body,
    )
    .unwrap();
    (b.status, body).into_response()
}

async fn serve(status: StatusCode, hang: bool) -> (String, Arc<AtomicUsize>) {
    let hits = Arc::new(AtomicUsize::new(0));
    let app = Router::new().fallback(handle).with_state(Behaviour {
        hits: hits.clone(),
        status,
        hang,
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, hits)
}

fn config(base: &str) -> GatewayConfig {
    GatewayConfig {
        base_url: base.to_owned(),
        audience: "gateway".to_owned(),
        ca_pem: None,
    }
}

fn adapter(base: &str) -> HttpModelKeyGateway {
    let (signing, _) = installed_signing();
    HttpModelKeyGateway::new(&config(base), Some(signing)).unwrap()
}

fn person() -> UserId {
    UserId::new("ana@example.com")
}

fn openai() -> ProviderId {
    ProviderId::parse("openai").unwrap()
}

#[test]
fn the_address_is_http_or_https_as_the_model_connection_is_and_nothing_else() {
    let (signing, _) = installed_signing();
    let build =
        |url: &str| HttpModelKeyGateway::new(&config(url), Some(signing.clone())).map(|_| ());
    // the internal API carries no key: the same rule as the connection of a model call
    assert!(build("http://gateway.internal:8443").is_ok());
    assert!(build("https://gateway.internal:8443").is_ok());
    for bad in [
        "ftp://x",
        "https://user:pass@gateway.internal",
        "https://gateway.internal/?a=b",
        "https://gateway.internal/#f",
        "not a url",
        "",
    ] {
        assert!(matches!(build(bad), Err(BuildError::BadUrl)), "{bad:?}");
    }
    let mut cfg = config("https://gateway.internal");
    cfg.audience = String::new();
    assert!(matches!(
        HttpModelKeyGateway::new(&cfg, None),
        Err(BuildError::BadAudience)
    ));
}

#[tokio::test]
async fn a_process_with_no_leaf_sends_nothing() {
    let (base, hits) = serve(StatusCode::NO_CONTENT, false).await;
    let none = HttpModelKeyGateway::new(&config(&base), None).unwrap();
    assert_eq!(
        none.forget_all(&person()).await,
        Err(ModelKeyGatewayError::Unavailable)
    );
    assert_eq!(
        none.status(&person()).await,
        Err(ModelKeyGatewayError::Unavailable)
    );
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_check_is_never_repeated_and_a_forget_is_repeated_once() {
    let (base, hits) = serve(StatusCode::SERVICE_UNAVAILABLE, false).await;
    let gateway = adapter(&base);
    assert_eq!(
        gateway
            .check(
                &person(),
                "0123456789abcdef0123456789abcdef",
                &openai(),
                1,
                None
            )
            .await,
        Err(ModelKeyGatewayError::Unavailable)
    );
    assert_eq!(
        hits.load(Ordering::SeqCst),
        1,
        "a check is the person's offer, not the adapter's to repeat"
    );
    assert_eq!(
        gateway.forget(&person(), &openai()).await,
        Err(ModelKeyGatewayError::Unavailable)
    );
    assert_eq!(hits.load(Ordering::SeqCst), 3, "a forget is repeated once");
    assert_eq!(
        gateway.set_cap(&person(), &openai(), Some(5)).await,
        Err(ModelKeyGatewayError::Unavailable)
    );
    assert_eq!(hits.load(Ordering::SeqCst), 5);
}

#[tokio::test(start_paused = true)]
async fn a_gateway_that_hangs_is_unavailable_after_the_time_of_its_call() {
    let (base, hits) = serve(StatusCode::OK, true).await;
    let gateway = adapter(&base);
    let started = tokio::time::Instant::now();
    assert_eq!(
        gateway.status(&person()).await,
        Err(ModelKeyGatewayError::Unavailable)
    );
    assert!(
        started.elapsed() <= Duration::from_secs(6),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[derive(Clone, Default)]
struct Captured(Arc<Cell<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.with(|v| v.extend_from_slice(buf));
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Captured;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[tokio::test]
async fn the_gateways_words_reach_no_error_and_no_log() {
    let _serial = CAPTURING.lock().await;
    let captured = capture();
    captured.0.set(Vec::new());
    for status in [
        StatusCode::OK,
        StatusCode::UNPROCESSABLE_ENTITY,
        StatusCode::UNAUTHORIZED,
        StatusCode::SERVICE_UNAVAILABLE,
        StatusCode::INTERNAL_SERVER_ERROR,
    ] {
        let (base, _) = serve(status, false).await;
        let gateway = adapter(&base);
        let mut seen = vec![format!("{gateway:?}")];
        seen.push(format!(
            "{:?}",
            gateway
                .check(
                    &person(),
                    "0123456789abcdef0123456789abcdef",
                    &openai(),
                    1,
                    None
                )
                .await
        ));
        seen.push(format!("{:?}", gateway.status(&person()).await));
        seen.push(format!("{:?}", gateway.forget(&person(), &openai()).await));
        seen.push(format!(
            "{:?}",
            gateway.served(&person(), "2026-12".parse().unwrap()).await
        ));
        for text in seen {
            assert!(!text.contains("PLANTED"), "{status}: {text}");
        }
    }
    let log = String::from_utf8(captured.0.get()).unwrap();
    assert!(!log.contains("PLANTED"), "{log}");
    assert!(!log.contains("sk-live"), "{log}");
}

/// A stub that answers `status` with `body` (CBOR of `json`, or the raw bytes) and says nothing else.
async fn serve_body(status: StatusCode, body: Vec<u8>) -> String {
    let app = Router::new().fallback(move || {
        let body = body.clone();
        async move { (status, body).into_response() }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    base
}

fn cbor_of(json: serde_json::Value) -> Vec<u8> {
    let mut out = Vec::new();
    ciborium::into_writer(&json, &mut out).unwrap();
    out
}

#[tokio::test]
async fn an_error_class_it_does_not_know_and_an_answer_it_cannot_read_are_unavailable_never_a_check_verdict()
 {
    let hash = "0123456789abcdef0123456789abcdef";
    for body in [
        cbor_of(serde_json::json!({"class": "teapot", "message": "x"})),
        cbor_of(serde_json::json!({"class": 7})),
        cbor_of(serde_json::json!(["auth"])),
        b"{\"class\":\"auth\"}".to_vec(),
        Vec::new(),
        vec![0xff; 64],
    ] {
        let gateway = adapter(&serve_body(StatusCode::UNPROCESSABLE_ENTITY, body).await);
        assert_eq!(
            gateway.check(&person(), hash, &openai(), 1, None).await,
            Err(ModelKeyGatewayError::Unavailable)
        );
    }
    // a 200 that is not a list of models, and one that is JSON, are not a list either
    for body in [
        cbor_of(serde_json::json!({"models": "x"})),
        b"{\"models\":[]}".to_vec(),
    ] {
        let gateway = adapter(&serve_body(StatusCode::OK, body).await);
        assert_eq!(
            gateway.check(&person(), hash, &openai(), 1, None).await,
            Err(ModelKeyGatewayError::Unavailable)
        );
        assert_eq!(
            gateway.status(&person()).await,
            Err(ModelKeyGatewayError::Unavailable)
        );
    }
}

#[tokio::test]
async fn a_refused_call_logs_its_status_at_warn_and_nothing_of_the_body() {
    let _serial = CAPTURING.lock().await;
    let captured = capture();
    captured.0.set(Vec::new());
    for status in [
        StatusCode::FORBIDDEN,
        StatusCode::UNAUTHORIZED,
        StatusCode::NOT_FOUND,
    ] {
        let (base, _) = serve(status, false).await;
        let gateway = adapter(&base);
        let _ = gateway.status(&person()).await;
        let _ = gateway
            .check(
                &person(),
                "0123456789abcdef0123456789abcdef",
                &openai(),
                1,
                None,
            )
            .await;
    }
    let log = String::from_utf8(captured.0.get()).unwrap();
    for code in ["403", "401", "404"] {
        assert!(log.contains(code), "{code} is in the log: {log}");
    }
    assert!(log.contains("WARN"), "{log}");
    assert!(
        !log.contains("PLANTED") && !log.contains("ana@example.com"),
        "{log}"
    );
}
