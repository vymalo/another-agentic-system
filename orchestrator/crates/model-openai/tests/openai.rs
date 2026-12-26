//! The OpenAI-compatible adapter against an in-process stub of the endpoint, over real HTTP: the
//! `ChatModel` conformance suite, and what only this adapter has to say (the Responses wire shape,
//! the person's envelope and binding byte for byte, no bearer, the 403 codes, redirects, timeouts,
//! size bounds).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_cell::Cell;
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
use orch_core::{Classify, ErrorClass};
use orch_leaf::Signing;
use orch_leaf::testkit::installed_signing;
use orch_model_openai::{BuildError, OpenAiChat, OpenAiConfig};
use orch_ports::testkit::chat_model::ModelFixture;
use orch_ports::{ChatModel, ChatRequest, ModelError};
use serde_json::{Value, json};

/// An envelope and a binding as the orchestrator stores them: base64url, byte for byte.
const SECRET: &str = "oEBAWEAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA_-Zz09";
const BINDING: &str = "hmFhomFiYWNk_-Zz09";

#[derive(Clone)]
enum Mode {
    Answer(String),
    /// An answer whose body says the tokens of the call: text, input, output.
    AnswerSpending(String, u64, u64),
    /// 200 with this body, as it is.
    Body(String),
    Down,
    RateLimit(Option<&'static str>),
    Reject(String),
    RefuseKey,
    /// 403 with the gateway's body for this code.
    Forbidden(&'static str),
    Nonsense,
    Hang,
    Redirect,
    /// 200 with a body over the adapter's bound.
    Huge,
}

thread_local! {
    /// The leaf of the test's thread: the adapter signs with it and the stub verifies with its key. A test runs on one
    /// thread (a current-thread runtime), so each has a leaf of its own.
    static LEAF: (Signing, adam_cose_stream::Key) = installed_signing();
}

const MEDIA: &str = "application/vnd.another.cose+cbor-seq; v=1";

/// What the stub got of the signature: the body, once it verified under the leaf's key, and how it was signed.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Wire {
    Message,
    Stream,
}

fn unsign(headers: &HeaderMap, path: &str, body: &[u8]) -> Option<(Wire, Vec<u8>)> {
    let key = LEAF.with(|(_, key)| key.clone());
    let expect = Expect {
        media_type: MEDIA,
        method: "POST",
        path,
        now: jiff::Timestamp::now().as_second(),
        max_lifetime: 900,
        max_total: 1 << 20,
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
        let mut stream = StreamBody::new(header, key, 1 << 20);
        let chunks = stream.push(body).ok()?;
        stream.finish().ok()?;
        return Some((Wire::Stream, chunks.concat()));
    }
    let Verified::Message(message) = Incoming::parse(body).ok()?.verify(&key, &expect).ok()? else {
        return None;
    };
    (message.content_type == "application/json").then_some((Wire::Message, message.body))
}

struct Stub {
    wire: Cell<Option<Wire>>,
    mode: Cell<Mode>,
    body: Cell<Option<Value>>,
    authorization: Cell<Option<String>>,
    envelope: Cell<Vec<String>>,
    binding: Cell<Vec<String>>,
    paths: Cell<Vec<String>>,
    hits: AtomicUsize,
}

fn completion(text: &str) -> Value {
    json!({
        "id": "resp_1", "object": "response", "status": "completed",
        "output": [
            {"type": "reasoning", "id": "rs_1", "summary": []},
            {"type": "message", "id": "msg_1", "role": "assistant",
             "content": [{"type": "output_text", "text": text, "annotations": []}]}
        ]
    })
}

/// The gateway's body for a refusal: OpenAI's `{"error": {...}}`.
fn gateway_error(code: &str) -> Value {
    json!({"error": {"message": "refused", "type": "invalid_request_error", "code": code}})
}

async fn responses(State(stub): State<Arc<Stub>>, headers: HeaderMap, body: Bytes) -> Response {
    stub.hits.fetch_add(1, Ordering::SeqCst);
    let path = stub
        .paths
        .with(|paths| paths.first().cloned().unwrap_or_default());
    let unsigned = unsign(&headers, &path, &body);
    stub.wire
        .with(|state| *state = unsigned.as_ref().map(|(wire, _)| wire.clone()));
    let body = unsigned
        .map(|(_, body)| String::from_utf8_lossy(&body).into_owned())
        .unwrap_or_default();
    let all = |name: &str| -> Vec<String> {
        headers
            .get_all(name)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .map(str::to_owned)
            .collect()
    };
    stub.authorization.with(|state| {
        *state = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    });
    stub.envelope
        .with(|state| *state = all("prompt-user-signature"));
    stub.binding.with(|state| *state = all("prompt-binding"));
    stub.body
        .with(|state| *state = serde_json::from_str(&body).ok());
    let mode = stub.mode.with(|state| state.clone());
    match mode {
        Mode::Answer(text) => axum::Json(completion(&text)).into_response(),
        Mode::AnswerSpending(text, input, output) => {
            let mut body = completion(&text);
            body["usage"] = json!({
                "input_tokens": input, "output_tokens": output, "total_tokens": input + output,
                "input_tokens_details": {"cached_tokens": 0},
                "output_tokens_details": {"reasoning_tokens": 3}
            });
            axum::Json(body).into_response()
        }
        Mode::Body(text) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json")],
            text,
        )
            .into_response(),
        Mode::Down => (StatusCode::SERVICE_UNAVAILABLE, "overloaded").into_response(),
        Mode::RateLimit(after) => {
            let mut response = (StatusCode::TOO_MANY_REQUESTS, "slow down").into_response();
            if let Some(after) = after {
                response
                    .headers_mut()
                    .insert(header::RETRY_AFTER, after.parse().unwrap());
            }
            response
        }
        Mode::Reject(message) => (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({"error": {"message": message, "type": "invalid_request_error"}})),
        )
            .into_response(),
        Mode::RefuseKey => (StatusCode::UNAUTHORIZED, "bad key").into_response(),
        Mode::Forbidden(code) => {
            (StatusCode::FORBIDDEN, axum::Json(gateway_error(code))).into_response()
        }
        Mode::Nonsense => (StatusCode::OK, "<html>not a response</html>").into_response(),
        Mode::Hang => {
            tokio::time::sleep(Duration::from_secs(30)).await;
            StatusCode::OK.into_response()
        }
        Mode::Redirect => (
            StatusCode::FOUND,
            [(header::LOCATION, "http://127.0.0.1:1/elsewhere")],
        )
            .into_response(),
        Mode::Huge => (StatusCode::OK, "x".repeat(300 * 1024)).into_response(),
    }
}

async fn serve(prefix: &str) -> (Arc<Stub>, String) {
    let stub = Arc::new(Stub {
        wire: Cell::new(None),
        mode: Cell::new(Mode::Answer("A title".to_owned())),
        body: Cell::new(None),
        authorization: Cell::new(None),
        envelope: Cell::new(Vec::new()),
        binding: Cell::new(Vec::new()),
        paths: Cell::new(Vec::new()),
        hits: AtomicUsize::new(0),
    });
    let path = format!("{prefix}/responses");
    let app = Router::new()
        .route(&path, post(responses))
        .with_state(Arc::clone(&stub));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    stub.paths.with(|state| state.push(path));
    (stub, format!("http://{addr}{prefix}"))
}

fn signing() -> Option<Signing> {
    Some(LEAF.with(|(signing, _)| signing.clone()))
}

fn model(base: &str, timeout: Duration) -> OpenAiChat {
    let cfg = OpenAiConfig::new(base).with_timeout(timeout);
    OpenAiChat::new([(ENDPOINT.to_owned(), cfg)], signing()).unwrap()
}

/// The name the one endpoint of most tests has.
const ENDPOINT: &str = "default";

fn question() -> ChatRequest {
    ChatRequest {
        endpoint: ENDPOINT.into(),
        model: "mock-title".into(),
        system: "Reply with a short title.".into(),
        user: "Title this: how do I fix the build?".into(),
        max_tokens: 24,
        signed_prompt: Some(orch_core::SignedPrompt::new(
            SECRET.to_owned(),
            BINDING.to_owned(),
        )),
    }
}

// ---- the conformance suite -----------------------------------------------------------------

struct Fixture {
    model: OpenAiChat,
    stub: Arc<Stub>,
}

impl Fixture {
    fn set(&self, mode: Mode) {
        self.stub.mode.with(|state| *state = mode);
    }
}

impl ModelFixture for Fixture {
    type Model = OpenAiChat;

    fn model(&self) -> &OpenAiChat {
        &self.model
    }

    fn secret(&self) -> &str {
        SECRET
    }

    fn endpoint(&self) -> &str {
        ENDPOINT
    }

    fn will_answer(&self, text: &str) {
        self.set(Mode::Answer(text.to_owned()));
    }

    fn will_answer_spending(&self, text: &str, input: u64, output: u64) {
        self.set(Mode::AnswerSpending(text.to_owned(), input, output));
    }

    fn will_be_unreachable(&self) {
        self.set(Mode::Down);
    }

    fn will_rate_limit(&self) {
        self.set(Mode::RateLimit(Some("2")));
    }

    fn will_reject(&self) {
        self.set(Mode::Reject("no such model: mock-title".to_owned()));
    }

    fn will_refuse_the_credential(&self) {
        self.set(Mode::RefuseKey);
    }

    fn will_say_the_prompt_expired(&self) {
        self.set(Mode::Forbidden("prompt_expired"));
    }

    fn will_say_the_prompt_invalid(&self) {
        self.set(Mode::Forbidden("prompt_signature_invalid"));
    }

    fn will_answer_nonsense(&self) {
        self.set(Mode::Nonsense);
    }

    fn last_request(&self) -> Option<ChatRequest> {
        let body = self.stub.body.with(|state| state.clone())?;
        Some(ChatRequest {
            endpoint: ENDPOINT.to_owned(),
            model: body["model"].as_str()?.to_owned(),
            system: body["instructions"].as_str()?.to_owned(),
            user: body["input"].as_str()?.to_owned(),
            max_tokens: u32::try_from(body["max_output_tokens"].as_u64()?).ok()?,
            signed_prompt: None,
        })
    }
}

async fn make() -> Option<Fixture> {
    let (stub, base) = serve("/v1").await;
    Some(Fixture {
        model: model(&base, Duration::from_secs(5)),
        stub,
    })
}

orch_ports::chat_model_conformance!(make);

// ---- what only this adapter says -----------------------------------------------------------

#[tokio::test]
async fn the_request_is_a_non_streaming_responses_call_with_both_headers_and_no_bearer() {
    let (stub, base) = serve("/v1").await;
    let m = model(&base, Duration::from_secs(5));
    assert_eq!(m.complete(&question()).await.unwrap(), "A title");
    assert_eq!(
        stub.body.with(|state| state.clone().unwrap()),
        json!({
            "model": "mock-title",
            "instructions": "Reply with a short title.",
            "input": "Title this: how do I fix the build?",
            "max_output_tokens": 24,
            "stream": false,
            "store": false
        })
    );
    // each header once, byte for byte
    assert_eq!(stub.envelope.get(), vec![SECRET.to_owned()]);
    assert_eq!(stub.binding.get(), vec![BINDING.to_owned()]);
    // the orchestrator holds no key and sends no bearer
    assert_eq!(stub.authorization.get(), None);
}

/// A model that thinks spends the 32 tokens of a title before it writes a word, so an endpoint can name the effort
/// every call asks for. The test above is the other half: without one, the body has no `reasoning` member at all.
#[tokio::test]
async fn an_endpoint_that_names_an_effort_sends_it_as_reasoning_effort() {
    let (stub, base) = serve("/v1").await;
    let cfg = OpenAiConfig::new(base)
        .with_timeout(Duration::from_secs(5))
        .with_reasoning_effort(Some("none"));
    let m = OpenAiChat::new([(ENDPOINT.to_owned(), cfg)], signing()).unwrap();
    assert_eq!(m.complete(&question()).await.unwrap(), "A title");
    assert_eq!(
        stub.body.with(|state| state.clone().unwrap()),
        json!({
            "model": "mock-title",
            "instructions": "Reply with a short title.",
            "input": "Title this: how do I fix the build?",
            "max_output_tokens": 24,
            "stream": false,
            "store": false,
            "reasoning": {"effort": "none"}
        })
    );
}

#[tokio::test]
async fn a_request_with_no_envelope_or_no_binding_is_not_sent() {
    let (stub, base) = serve("/v1").await;
    let m = model(&base, Duration::from_secs(5));
    let mut none = question();
    none.signed_prompt = None;
    let mut half = question();
    half.signed_prompt = Some(orch_core::SignedPrompt {
        envelope: SECRET.to_owned().into(),
        binding: None,
        content: None,
        forwarded_props: None,
        pledge: None,
    });
    for ask in [none, half] {
        let err = m.complete(&ask).await.unwrap_err();
        assert!(matches!(err, ModelError::Rejected(_)), "{err:?}");
        assert!(!format!("{err} {err:?}").contains(SECRET));
    }
    assert_eq!(stub.hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn the_403_codes_of_the_gateway_are_told_apart_and_nothing_else_is() {
    let (stub, base) = serve("/v1").await;
    let m = model(&base, Duration::from_secs(5));
    for (code, class) in [
        ("prompt_expired", ErrorClass::Rejected),
        ("prompt_signature_invalid", ErrorClass::Invalid),
        ("agent_key_required", ErrorClass::Unauthenticated),
        ("something_else", ErrorClass::Unauthenticated),
    ] {
        stub.mode.with(|state| *state = Mode::Forbidden(code));
        let err = m.complete(&question()).await.unwrap_err();
        assert_eq!(err.class(), class, "{code}: {err:?}");
        let shown = format!("{err} {err:?} {}", orch_core::report(&err));
        assert!(
            !shown.contains(SECRET) && !shown.contains(BINDING),
            "{shown}"
        );
    }
}

#[tokio::test]
async fn the_base_url_may_end_in_a_slash_and_have_a_path() {
    let (_, base) = serve("/openai/v1").await;
    for url in [base.clone(), format!("{base}/"), format!("  {base}  ")] {
        let m = model(&url, Duration::from_secs(5));
        assert_eq!(m.complete(&question()).await.unwrap(), "A title", "{url}");
    }
}

#[tokio::test]
async fn an_answer_without_text_is_a_protocol_error_that_can_be_retried() {
    let (stub, base) = serve("/v1").await;
    let m = model(&base, Duration::from_secs(5));
    for body in [
        r#"{"output": []}"#,
        r#"{}"#,
        r#"{"output": [{"type": "reasoning", "summary": []}]}"#,
        r#"{"output": [{"type": "message", "content": [{"type": "refusal", "refusal": "no"}]}]}"#,
        r#"{"output": [{"type": "message", "content": [{"type": "output_text"}]}]}"#,
        "[]",
        "",
    ] {
        stub.mode.with(|state| *state = Mode::Body(body.to_owned()));
        let err = m.complete(&question()).await.unwrap_err();
        assert!(
            matches!(err, ModelError::Protocol { .. }),
            "{body:?}: {err:?}"
        );
        assert_eq!(err.class(), ErrorClass::Transient);
    }
}

#[tokio::test]
async fn the_wait_an_endpoint_asks_for_is_passed_on_and_bounded() {
    let (stub, base) = serve("/v1").await;
    let m = model(&base, Duration::from_secs(5));
    for (header, want) in [
        (Some("7"), Some(Duration::from_secs(7))),
        (Some("999999"), Some(Duration::from_secs(3600))),
        (Some("Wed, 21 Oct 2026 07:28:00 GMT"), None),
        (None, None),
    ] {
        stub.mode.with(|state| *state = Mode::RateLimit(header));
        let err = m.complete(&question()).await.unwrap_err();
        assert_eq!(err.class(), ErrorClass::RateLimited);
        assert_eq!(err.retry_after(), want, "{header:?}");
    }
}

#[tokio::test]
async fn a_refusal_carries_the_endpoints_own_words_cut_and_never_the_request() {
    let (stub, base) = serve("/v1").await;
    let m = model(&base, Duration::from_secs(5));
    stub.mode
        .with(|state| *state = Mode::Reject(format!("  no such   model\n{}", "x".repeat(1_000))));
    let err = m.complete(&question()).await.unwrap_err();
    let ModelError::Rejected(text) = &err else {
        panic!("{err:?}")
    };
    assert!(
        text.starts_with("400 Bad Request: no such model xxx"),
        "{text}"
    );
    assert!(text.chars().count() < 340, "cut: {}", text.chars().count());
    assert!(!text.contains("fix the build"), "{text}");
    assert!(!text.contains(SECRET));
}

#[tokio::test]
async fn a_redirect_is_never_followed_and_is_a_permanent_misconfiguration() {
    let (stub, base) = serve("/v1").await;
    stub.mode.with(|state| *state = Mode::Redirect);
    let m = model(&base, Duration::from_secs(5));
    let err = m.complete(&question()).await.unwrap_err();
    assert!(matches!(err, ModelError::Rejected(_)), "{err:?}");
    assert!(err.to_string().contains("redirected"), "{err}");
    assert_eq!(stub.hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn an_endpoint_that_does_not_answer_in_time_is_unreachable_and_says_so_without_the_url() {
    let (stub, base) = serve("/v1").await;
    stub.mode.with(|state| *state = Mode::Hang);
    let m = model(&base, Duration::from_millis(200));
    let err = m.complete(&question()).await.unwrap_err();
    assert!(matches!(err, ModelError::Unreachable { .. }), "{err:?}");
    assert_eq!(err.class(), ErrorClass::Transient);
    let logged = format!("{err} {}", orch_core::report(&err));
    assert!(!logged.contains("127.0.0.1"), "{logged}");
}

#[tokio::test]
async fn an_endpoint_nobody_listens_on_is_unreachable() {
    // a port that was free a moment ago
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let m = model(
        &format!("http://127.0.0.1:{port}/v1"),
        Duration::from_secs(2),
    );
    let err = m.complete(&question()).await.unwrap_err();
    assert!(matches!(err, ModelError::Unreachable { .. }), "{err:?}");
    // what is logged (the message and the flattened chain) names no address and no key; the
    // transport error behind it, in `Debug`, may name the address and still never the key
    let logged = format!("{err} {}", orch_core::report(&err));
    assert!(!logged.contains("127.0.0.1"), "{logged}");
}

#[tokio::test]
async fn an_answer_over_the_bound_is_not_read() {
    let (stub, base) = serve("/v1").await;
    stub.mode.with(|state| *state = Mode::Huge);
    let m = model(&base, Duration::from_secs(5));
    let err = m.complete(&question()).await.unwrap_err();
    assert!(matches!(err, ModelError::Protocol { .. }), "{err:?}");
}

#[test]
fn a_base_url_that_is_not_http_is_refused_when_the_adapter_is_built() {
    for bad in [
        "",
        "   ",
        "ftp://example.com/v1",
        "localhost:8080/v1",
        "http://",
        "example.com",
    ] {
        let err =
            OpenAiChat::new([("small".to_owned(), OpenAiConfig::new(bad))], signing()).unwrap_err();
        assert!(
            matches!(&err, BuildError::BadBaseUrl { endpoint } if endpoint == "small"),
            "{bad:?}: {err:?}"
        );
        assert!(err.to_string().contains("`small`"), "{err}");
    }
}

#[test]
fn nothing_the_adapter_prints_has_the_address_in_it() {
    let cfg = OpenAiConfig::new("https://api.example.com/v1");
    let shown = format!("{cfg:?}");
    // nor the address: a deployment may keep it in a secret store (`baseUrl: { file }`)
    assert!(!shown.contains("api.example.com"), "{shown}");
    assert!(shown.contains("<redacted>"), "{shown}");
    let m = OpenAiChat::new([("default".to_owned(), cfg)], signing()).unwrap();
    let shown = format!("{m:?}");
    assert!(!shown.contains("api.example.com"), "{shown}");
    assert!(shown.contains("default"), "the endpoint is named: {shown}");
    // nor the person's envelope, in a request
    let shown = format!("{:?}", question());
    assert!(
        !shown.contains(SECRET) && !shown.contains(BINDING),
        "{shown}"
    );
}

// ---- several endpoints ------------------------------------------------------------------------

#[tokio::test]
async fn each_request_goes_to_the_endpoint_it_names_with_that_endpoints_timeout() {
    let (default_stub, default_base) = serve("/v1").await;
    let (small_stub, small_base) = serve("/small/v1").await;
    small_stub
        .mode
        .with(|state| *state = Mode::Answer("From the small endpoint".to_owned()));
    let chat = OpenAiChat::new(
        [
            ("default".to_owned(), OpenAiConfig::new(&default_base)),
            (
                "small".to_owned(),
                OpenAiConfig::new(&small_base).with_timeout(Duration::from_millis(300)),
            ),
        ],
        signing(),
    )
    .unwrap();
    assert_eq!(
        chat.endpoint_names().collect::<Vec<_>>(),
        ["default", "small"]
    );

    let ask = |endpoint: &str, model: &str| ChatRequest {
        endpoint: endpoint.to_owned(),
        model: model.to_owned(),
        ..question()
    };
    assert_eq!(
        chat.complete(&ask("small", "small-model")).await.unwrap(),
        "From the small endpoint"
    );
    assert_eq!(small_stub.hits.load(Ordering::SeqCst), 1);
    assert_eq!(
        default_stub.hits.load(Ordering::SeqCst),
        0,
        "only the one named is asked"
    );
    assert_eq!(
        small_stub.body.get().as_ref().unwrap()["model"],
        "small-model"
    );
    assert_eq!(small_stub.envelope.get(), vec![SECRET.to_owned()]);
    assert_eq!(
        chat.complete(&ask("default", "big-model")).await.unwrap(),
        "A title"
    );
    assert_eq!(default_stub.hits.load(Ordering::SeqCst), 1);
    assert_eq!(default_stub.authorization.get(), None);

    // each endpoint has its own timeout
    small_stub.mode.with(|state| *state = Mode::Hang);
    let err = chat.complete(&ask("small", "m")).await.unwrap_err();
    assert!(matches!(err, ModelError::Unreachable { .. }), "{err:?}");
}

#[tokio::test]
async fn a_name_the_model_does_not_hold_is_not_configured_and_nothing_is_sent() {
    let (stub, base) = serve("/v1").await;
    let chat = OpenAiChat::new(
        [("default".to_owned(), OpenAiConfig::new(&base))],
        signing(),
    )
    .unwrap();
    for name in ["small", "", "Default", "default "] {
        let err = chat
            .complete(&ChatRequest {
                endpoint: name.to_owned(),
                ..question()
            })
            .await
            .unwrap_err();
        assert!(
            matches!(err, ModelError::NotConfigured),
            "{name:?}: {err:?}"
        );
    }
    assert_eq!(stub.hits.load(Ordering::SeqCst), 0);
    // a model that holds none is not configured for any name
    let none = OpenAiChat::new(std::iter::empty(), signing()).unwrap();
    let err = none.complete(&question()).await.unwrap_err();
    assert!(matches!(err, ModelError::NotConfigured), "{err:?}");
}

// ---- the signature (ADR 0126) -----------------------------------------------------------------

#[tokio::test]
async fn a_small_call_is_a_signed_message_that_verifies_under_the_leaf() {
    let (stub, base) = serve("/openai/v1").await;
    let m = model(&base, Duration::from_secs(5));
    assert_eq!(m.complete(&question()).await.unwrap(), "A title");
    assert_eq!(stub.wire.get(), Some(Wire::Message));
    // the body is the Responses request, recovered from the signed message
    let body = stub.body.get().expect("a body that verified");
    assert_eq!(body["model"], "mock-title");
    // no bearer and no key: the signature is the credential; the person's pair passes through unchanged
    assert_eq!(stub.authorization.get(), None);
    assert_eq!(stub.envelope.get(), vec![SECRET.to_owned()]);
    assert_eq!(stub.binding.get(), vec![BINDING.to_owned()]);
}

#[tokio::test]
async fn a_call_over_four_kib_is_a_signed_stream_with_its_header() {
    let (stub, base) = serve("/openai/v1").await;
    let m = model(&base, Duration::from_secs(5));
    let big = ChatRequest {
        user: "x".repeat(3 * orch_leaf::MESSAGE_MAX),
        ..question()
    };
    assert_eq!(m.complete(&big).await.unwrap(), "A title");
    assert_eq!(stub.wire.get(), Some(Wire::Stream));
    let body = stub.body.get().expect("a body that verified");
    assert!(body["input"].as_str().unwrap().len() >= 3 * orch_leaf::MESSAGE_MAX);
    assert_eq!(stub.authorization.get(), None);
    assert_eq!(stub.envelope.get(), vec![SECRET.to_owned()]);
}

#[tokio::test]
async fn with_no_leaf_nothing_is_sent() {
    let (stub, base) = serve("/openai/v1").await;
    let cfg = OpenAiConfig::new(&base);
    // no signing at all
    let none = OpenAiChat::new([(ENDPOINT.to_owned(), cfg.clone())], None).unwrap();
    let err = none.complete(&question()).await.unwrap_err();
    assert!(matches!(err, ModelError::Unreachable { .. }), "{err:?}");
    assert!(err.to_string().contains("not sent unsigned"), "{err}");
    // a signing that holds no leaf yet
    let empty = Signing::new(orch_leaf::LeafHolder::new());
    let waiting = OpenAiChat::new([(ENDPOINT.to_owned(), cfg)], Some(empty)).unwrap();
    let err = waiting.complete(&question()).await.unwrap_err();
    assert!(matches!(err, ModelError::Unreachable { .. }), "{err:?}");
    assert_eq!(stub.hits.load(Ordering::SeqCst), 0, "nothing was sent");
}

#[tokio::test]
async fn an_answers_usage_that_does_not_add_up_is_no_tokens_and_the_answer_stands() {
    let (stub, base) = serve("/v1").await;
    let model = model(&base, Duration::from_secs(5));
    let request = question();
    // a total that is not the sum is an endpoint's mistake, not a number to put in a ledger
    let mut body = completion("A title");
    body["usage"] = json!({"input_tokens": 5, "output_tokens": 5, "total_tokens": 99});
    stub.mode.with(|mode| *mode = Mode::Body(body.to_string()));
    let answer = model.answer(&request).await.unwrap();
    assert_eq!(answer.text, "A title");
    assert_eq!(answer.tokens, None);
    // and the parts ride along when they are there
    stub.mode
        .with(|mode| *mode = Mode::AnswerSpending("A title".to_owned(), 10, 4));
    let tokens = model.answer(&request).await.unwrap().tokens.unwrap();
    assert_eq!(tokens.reasoning_tokens, Some(3));
    assert_eq!(tokens.cached_input_tokens, Some(0));
}
