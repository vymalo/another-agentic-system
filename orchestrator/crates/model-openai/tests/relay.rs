//! The relay's forwarder against an in-process model server, over real HTTP: the `ModelForwarder`
//! conformance suite, and what only this adapter says (the path, the signature, the headers).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use adam_cose_stream::{Expect, Incoming, StreamBody, Verified};
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use bytes::Bytes;
use futures::StreamExt as _;
use orch_cell::Cell;
use orch_leaf::Signing;
use orch_leaf::testkit::installed_signing;
use orch_model_openai::{BuildError, OpenAiForwarder};
use orch_ports::memory::ForwardStep;
use orch_ports::testkit::model_forwarder::{BINDING, ENVELOPE, ForwarderFixture};
use orch_ports::{ForwardError, ForwardRequest, ModelForwarder};
use tokio::sync::Notify;

thread_local! {
    static LEAF: (Signing, adam_cose_stream::Key) = installed_signing();
}

const ENDPOINT: &str = "default";
const PATH: &str = "/v1/chat/completions";

#[derive(Default)]
struct Stub {
    steps: Cell<VecDeque<ForwardStep>>,
    bodies: Cell<Vec<Bytes>>,
    headers: Cell<Vec<HeaderMap>>,
    open: AtomicUsize,
    release: Arc<Notify>,
}

/// The body of a signed call, once it verifies under the leaf's key.
fn unsign(headers: &HeaderMap, body: &[u8]) -> Option<Vec<u8>> {
    use base64::Engine as _;
    let key = LEAF.with(|(_, key)| key.clone());
    let max = 16 << 20;
    let expect = Expect {
        media_type: "application/vnd.another.cose+cbor-seq; v=1",
        method: "POST",
        path: PATH,
        now: jiff::Timestamp::now().as_second(),
        max_lifetime: 900,
        max_total: max,
    };
    let Some(head) = headers.get("stream-header") else {
        let Verified::Message(message) = Incoming::parse(body).ok()?.verify(&key, &expect).ok()?
        else {
            return None;
        };
        return Some(message.body);
    };
    let head = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(head.to_str().ok()?)
        .ok()?;
    let Verified::Stream(header) = Incoming::parse(&head).ok()?.verify(&key, &expect).ok()? else {
        return None;
    };
    let mut stream = StreamBody::new(header, key, max);
    let chunks = stream.push(body).ok()?;
    stream.finish().ok()?;
    Some(chunks.concat())
}

/// Counts an answer as open until the server drops its body.
struct Open(Arc<Stub>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.open.fetch_sub(1, Ordering::SeqCst);
    }
}

async fn chat(State(stub): State<Arc<Stub>>, headers: HeaderMap, body: Bytes) -> Response {
    let Some(body) = unsign(&headers, &body) else {
        return (StatusCode::IM_A_TEAPOT, "the call is not signed").into_response();
    };
    stub.bodies.with(|b| b.push(body.into()));
    stub.headers.with(|h| h.push(headers));
    let step = stub.steps.with(VecDeque::pop_front).unwrap();
    let events = [(header::CONTENT_TYPE, "text/event-stream")];
    stub.open.fetch_add(1, Ordering::SeqCst);
    let open = Open(Arc::clone(&stub));
    match step {
        ForwardStep::Answer {
            status,
            content_type,
            retry_after,
            chunks,
        } => {
            let mut answer = (
                StatusCode::from_u16(status).unwrap(),
                [(header::CONTENT_TYPE, content_type)],
                chunks.concat(),
            )
                .into_response();
            if let Some(wait) = retry_after {
                answer
                    .headers_mut()
                    .insert(header::RETRY_AFTER, wait.as_secs().into());
            }
            answer
        }
        ForwardStep::Held(chunks) => {
            let release = Arc::clone(&stub.release);
            let body =
                futures::stream::iter(chunks.into_iter().enumerate()).then(move |(i, chunk)| {
                    let _held = &open;
                    let release = Arc::clone(&release);
                    async move {
                        if i > 0 {
                            release.notified().await;
                        }
                        Ok::<_, Infallible>(chunk)
                    }
                });
            (events, Body::from_stream(body)).into_response()
        }
        ForwardStep::Stalled(chunks) => {
            let body = futures::stream::iter(chunks.into_iter().map(Ok::<_, Infallible>))
                .chain(futures::stream::pending())
                .map(move |chunk| {
                    let _held = &open;
                    chunk
                });
            (events, Body::from_stream(body)).into_response()
        }
        ForwardStep::Redirect => (
            StatusCode::TEMPORARY_REDIRECT,
            [(header::LOCATION, PATH.to_owned())],
        )
            .into_response(),
        other => panic!("the server cannot {other:?}"),
    }
}

struct Fixture {
    stub: Arc<Stub>,
    forwarder: OpenAiForwarder,
    /// A forwarder to a port nobody listens on, for the next call when it is set.
    down: OpenAiForwarder,
}

/// The adapter of a case: the real one, or the one to a dead port for a call that must find the
/// endpoint down.
struct Switch {
    up: OpenAiForwarder,
    down: OpenAiForwarder,
    stub: Arc<Stub>,
}

impl ModelForwarder for Switch {
    async fn forward(
        &self,
        request: ForwardRequest,
    ) -> Result<orch_ports::ForwardAnswer, ForwardError> {
        let next_is_down = self.stub.steps.with(|steps| {
            let down = matches!(steps.front(), Some(ForwardStep::Unreachable));
            if down {
                steps.pop_front();
            }
            down
        });
        if next_is_down {
            return self.down.forward(request).await;
        }
        self.up.forward(request).await
    }
}

struct Case {
    switch: Switch,
}

impl ForwarderFixture for Case {
    type Forwarder = Switch;

    fn forwarder(&self) -> &Switch {
        &self.switch
    }

    fn endpoint(&self) -> &str {
        ENDPOINT
    }

    fn will(&self, step: ForwardStep) {
        self.switch.stub.steps.with(|s| s.push_back(step));
    }

    fn release(&self) {
        self.switch.stub.release.notify_one();
    }

    fn received(&self) -> Vec<Bytes> {
        self.switch.stub.bodies.get()
    }

    fn is_answering(&self) -> bool {
        self.switch.stub.open.load(Ordering::SeqCst) > 0
    }
}

fn forwarder(base: &str, signing: Option<Signing>) -> OpenAiForwarder {
    OpenAiForwarder::new(
        [(ENDPOINT.to_owned(), base.to_owned())],
        Duration::from_secs(5),
        signing,
    )
    .unwrap()
}

fn signing() -> Option<Signing> {
    Some(LEAF.with(|(signing, _)| signing.clone()))
}

async fn serve() -> Fixture {
    let stub = Arc::new(Stub::default());
    let app = Router::new()
        .route(
            PATH,
            post(chat).layer(axum::extract::DefaultBodyLimit::disable()),
        )
        .with_state(Arc::clone(&stub));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let dead = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead_addr = dead.local_addr().unwrap();
    drop(dead);
    Fixture {
        stub,
        forwarder: forwarder(&format!("http://{addr}/v1/"), signing()),
        down: forwarder(&format!("http://{dead_addr}/v1"), signing()),
    }
}

async fn make() -> Option<Case> {
    let f = serve().await;
    Some(Case {
        switch: Switch {
            up: f.forwarder,
            down: f.down,
            stub: f.stub,
        },
    })
}

orch_ports::model_forwarder_conformance!(make);

fn call(body: Vec<u8>, stream: bool) -> ForwardRequest {
    ForwardRequest {
        endpoint: ENDPOINT.to_owned(),
        body: body.into(),
        stream,
        signed_prompt: Some(orch_core::SignedPrompt::new(
            ENVELOPE.to_owned(),
            BINDING.to_owned(),
        )),
    }
}

#[tokio::test]
async fn the_call_is_signed_and_carries_the_person_and_no_bearer() {
    let f = serve().await;
    // one within a signed message, and one as large as the relay lets through, which is a stream
    for (size, stream) in [(10, true), (8 << 20, false)] {
        let body = vec![b'x'; size];
        f.stub.steps.with(|s| s.push_back(ForwardStep::json("{}")));
        let answer = f
            .forwarder
            .forward(call(body.clone(), stream))
            .await
            .unwrap();
        assert_eq!(answer.status, 200, "the server verified the signature");
        assert_eq!(f.stub.bodies.get().last().unwrap(), &body);
        let headers = f.stub.headers.get().pop().unwrap();
        assert_eq!(headers["prompt-user-signature"], ENVELOPE);
        assert_eq!(headers["prompt-binding"], BINDING);
        assert!(!headers.contains_key("project-pledge"));
        assert!(!headers.contains_key(header::AUTHORIZATION));
        let accept = if stream {
            "text/event-stream"
        } else {
            "application/json"
        };
        assert_eq!(headers[header::ACCEPT], accept);
    }
}

#[tokio::test]
async fn a_process_with_no_leaf_sends_nothing() {
    let unsigned = forwarder("http://127.0.0.1:1/v1", None);
    let error = unsigned.forward(call(vec![], false)).await.unwrap_err();
    assert!(matches!(error, ForwardError::CannotSign), "{error:?}");
}

#[test]
fn a_base_url_that_is_no_http_url_is_refused_by_name() {
    let error = OpenAiForwarder::new(
        [("wrong".to_owned(), "ftp://x.example".to_owned())],
        Duration::from_secs(1),
        None,
    )
    .unwrap_err();
    assert!(matches!(&error, BuildError::BadBaseUrl { endpoint } if endpoint == "wrong"));
}

#[tokio::test]
async fn a_call_of_a_shared_project_carries_the_statement_of_its_owner() {
    let f = serve().await;
    f.stub.steps.with(|s| s.push_back(ForwardStep::json("{}")));
    let mut request = call(b"{}".to_vec(), false);
    request.signed_prompt = request.signed_prompt.map(|s| s.with_pledge("b3duZXI"));
    f.forwarder.forward(request).await.unwrap();
    let headers = f.stub.headers.get().pop().unwrap();
    assert_eq!(headers["prompt-user-signature"], ENVELOPE);
    assert_eq!(headers["project-pledge"], "b3duZXI");
}
