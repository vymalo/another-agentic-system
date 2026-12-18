//! The transcription call against an in-process stub of the model gateway, over real HTTP: the path,
//! the signature, the person's envelope and binding, the multipart form with the WAV file, and how
//! each failure of the gateway reads.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use adam_cose_stream::{Expect, Incoming, StreamBody, Verified};
use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use orch_cell::Cell;
use orch_leaf::Signing;
use orch_leaf::testkit::installed_signing;
use orch_model_openai::{OpenAiChat, OpenAiConfig};
use orch_ports::{ChatModel, ModelError, TranscribeRequest};
use serde_json::json;

const SECRET: &str = "oEBAWEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA_-Zz09";
const BINDING: &str = "hmFhomFiYWNk_-Zz09";
const MEDIA: &str = "application/vnd.another.cose+cbor-seq; v=1";
const PATH: &str = "/openai/v1/audio/transcriptions";

thread_local! {
    static LEAF: (Signing, adam_cose_stream::Key) = installed_signing();
}

#[derive(Clone)]
enum Mode {
    Say(&'static str),
    Down,
    Forbidden(&'static str),
    Nonsense,
    /// Answers `hello there` after this many milliseconds.
    Slow(u64),
}

/// What the stub saw of the last call.
#[derive(Default, Clone)]
struct Seen {
    inner_type: String,
    body: Vec<u8>,
    envelope: Vec<String>,
    binding: Vec<String>,
    authorization: Option<String>,
}

struct Stub {
    mode: Cell<Mode>,
    seen: Cell<Option<Seen>>,
    hits: AtomicUsize,
}

fn unsign(headers: &HeaderMap, body: &[u8]) -> Option<(String, Vec<u8>)> {
    let key = LEAF.with(|(_, key)| key.clone());
    let expect = Expect {
        media_type: MEDIA,
        method: "POST",
        path: PATH,
        now: jiff::Timestamp::now().as_second(),
        max_lifetime: 900,
        max_total: 1 << 22,
    };
    if let Some(head) = headers.get("stream-header") {
        use base64::Engine as _;
        let head = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(head.to_str().ok()?)
            .ok()?;
        if !body.starts_with(&head) {
            return None;
        }
        let Verified::Stream(header) = Incoming::parse(&head).ok()?.verify(&key, &expect).ok()?
        else {
            return None;
        };
        let content_type = header.content_type.clone();
        let mut stream = StreamBody::new(header, key, 1 << 22);
        let chunks = stream.push(body).ok()?;
        stream.finish().ok()?;
        return Some((content_type, chunks.concat()));
    }
    let Verified::Message(message) = Incoming::parse(body).ok()?.verify(&key, &expect).ok()? else {
        return None;
    };
    Some((message.content_type, message.body))
}

async fn transcriptions(
    State(stub): State<Arc<Stub>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    stub.hits.fetch_add(1, Ordering::SeqCst);
    let all = |name: &str| -> Vec<String> {
        headers
            .get_all(name)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .map(str::to_owned)
            .collect()
    };
    let (inner_type, inner) = unsign(&headers, &body).unwrap_or_default();
    stub.seen.with(|seen| {
        *seen = Some(Seen {
            inner_type,
            body: inner,
            envelope: all("prompt-user-signature"),
            binding: all("prompt-binding"),
            authorization: headers
                .get(header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned),
        });
    });
    match stub.mode.with(|mode| mode.clone()) {
        Mode::Say(text) => axum::Json(json!({"text": text})).into_response(),
        Mode::Down => (StatusCode::SERVICE_UNAVAILABLE, "overloaded").into_response(),
        Mode::Forbidden(code) => (
            StatusCode::FORBIDDEN,
            axum::Json(json!({"error": {"message": "refused", "code": code}})),
        )
            .into_response(),
        Mode::Nonsense => (StatusCode::OK, "<html>no</html>").into_response(),
        Mode::Slow(ms) => {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            axum::Json(json!({"text": "hello there"})).into_response()
        }
    }
}

async fn serve() -> (Arc<Stub>, OpenAiChat) {
    serve_with(Duration::from_secs(5)).await
}

async fn serve_with(endpoint_timeout: Duration) -> (Arc<Stub>, OpenAiChat) {
    let stub = Arc::new(Stub {
        mode: Cell::new(Mode::Say("hello there")),
        seen: Cell::new(None),
        hits: AtomicUsize::new(0),
    });
    let app = Router::new()
        .route(PATH, post(transcriptions))
        .with_state(Arc::clone(&stub));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let cfg = OpenAiConfig::new(format!("http://{addr}/openai/v1")).with_timeout(endpoint_timeout);
    let signing = Some(LEAF.with(|(signing, _)| signing.clone()));
    let model = OpenAiChat::new([("default".to_owned(), cfg)], signing).unwrap();
    (stub, model)
}

fn wav(len: usize) -> Vec<u8> {
    let mut wav = b"RIFF".to_vec();
    wav.extend_from_slice(&u32::try_from(36 + len).unwrap().to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend(std::iter::repeat_n(7u8, len));
    wav
}

fn request(len: usize) -> TranscribeRequest {
    TranscribeRequest {
        endpoint: "default".into(),
        model: "whisper-1".into(),
        wav: wav(len),
        signed_prompt: Some(orch_core::SignedPrompt::new(
            SECRET.to_owned(),
            BINDING.to_owned(),
        )),
        timeout: None,
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_transcription_is_a_signed_multipart_post_with_the_wav_and_the_persons_envelope() {
    let (stub, model) = serve().await;
    // a small body is one signed message, a large one a stream
    for len in [1000, 600 * 1024] {
        let text = model.transcribe(&request(len)).await.unwrap();
        assert_eq!(text, "hello there");
        let seen = stub
            .seen
            .with(|seen| seen.clone())
            .expect("the stub was called");
        assert!(
            seen.inner_type
                .starts_with("multipart/form-data; boundary=orch-transcription-"),
            "{}",
            seen.inner_type
        );
        let boundary = seen.inner_type.split("boundary=").nth(1).unwrap();
        let form = String::from_utf8_lossy(&seen.body).into_owned();
        assert!(form.starts_with(&format!("--{boundary}\r\n")));
        assert!(form.contains("name=\"model\"\r\n\r\nwhisper-1\r\n"));
        assert!(form.contains("name=\"response_format\"\r\n\r\njson\r\n"));
        assert!(form.contains("name=\"file\"; filename=\"voice-note.wav\""));
        assert!(form.contains("Content-Type: audio/wav"));
        assert!(form.ends_with(&format!("\r\n--{boundary}--\r\n")));
        // the WAV file travels whole, after the form's headers
        let at = seen.body.windows(4).position(|w| w == b"RIFF").unwrap();
        assert_eq!(&seen.body[at + 8..at + 16], b"WAVEfmt ");
        assert!(seen.body.len() > len);
        assert_eq!(seen.envelope, vec![SECRET.to_owned()]);
        assert_eq!(seen.binding, vec![BINDING.to_owned()]);
        assert_eq!(seen.authorization, None, "the adapter sends no bearer");
    }
    assert_eq!(stub.hits.load(Ordering::SeqCst), 2);
}

#[tokio::test(flavor = "current_thread")]
async fn a_transcription_with_no_signed_prompt_is_not_sent() {
    let (stub, model) = serve().await;
    let mut asked = request(100);
    asked.signed_prompt = None;
    assert!(matches!(
        model.transcribe(&asked).await,
        Err(ModelError::Rejected(_))
    ));
    assert_eq!(stub.hits.load(Ordering::SeqCst), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn the_failures_of_the_gateway_read_as_they_do_for_a_question() {
    let (stub, model) = serve().await;
    stub.mode.with(|mode| *mode = Mode::Down);
    assert!(matches!(
        model.transcribe(&request(100)).await,
        Err(ModelError::Unreachable { .. })
    ));
    stub.mode
        .with(|mode| *mode = Mode::Forbidden("prompt_expired"));
    assert!(matches!(
        model.transcribe(&request(100)).await,
        Err(ModelError::PromptExpired)
    ));
    stub.mode.with(|mode| *mode = Mode::Nonsense);
    assert!(matches!(
        model.transcribe(&request(100)).await,
        Err(ModelError::Protocol { .. })
    ));
}

#[tokio::test(flavor = "current_thread")]
async fn an_endpoint_the_model_does_not_hold_is_not_configured() {
    let (stub, model) = serve().await;
    let mut asked = request(100);
    asked.endpoint = "other".into();
    assert!(matches!(
        model.transcribe(&asked).await,
        Err(ModelError::NotConfigured)
    ));
    assert_eq!(stub.hits.load(Ordering::SeqCst), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn a_transcription_has_its_own_timeout_apart_from_the_endpoints() {
    // the endpoint's own bound is short, as a chat call's is
    let (stub, model) = serve_with(Duration::from_millis(300)).await;
    stub.mode.with(|mode| *mode = Mode::Slow(900));
    // with no bound of its own, the call is held to the endpoint's
    assert!(matches!(
        model.transcribe(&request(100)).await,
        Err(ModelError::Unreachable { .. })
    ));
    // with one, that bound is the call's: a longer wait is allowed
    let mut asked = request(100);
    asked.timeout = Some(Duration::from_secs(5));
    assert_eq!(model.transcribe(&asked).await.unwrap(), "hello there");
    // and a shorter one is kept
    let (stub, model) = serve().await;
    stub.mode.with(|mode| *mode = Mode::Slow(900));
    let mut asked = request(100);
    asked.timeout = Some(Duration::from_millis(300));
    assert!(matches!(
        model.transcribe(&asked).await,
        Err(ModelError::Unreachable { .. })
    ));
}
