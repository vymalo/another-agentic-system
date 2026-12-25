//! `ModelForwarder` conformance cases: what the model relay relies on from an adapter, run against
//! the OpenAI-compatible one over real HTTP and against the scripted one.
//!
//! Not asserted: the wording of an error, how the call is signed, and the time to connect.

use std::future::Future;
use std::time::Duration;

use bytes::Bytes;
use futures::StreamExt as _;
use orch_core::{Classify, ErrorClass, SignedPrompt};

use crate::memory::ForwardStep;
use crate::{ForwardAnswer, ForwardError, ForwardRequest, ModelForwarder};

/// How long a case may take before it fails.
const CASE_TIMEOUT: Duration = Duration::from_secs(10);

/// The person's envelope every call of the cases carries: no error and no debug text may show it.
pub const ENVELOPE: &str = "envelope-that-is-never-shown";
/// The binding of that envelope.
pub const BINDING: &str = "binding-that-is-never-shown";

/// An adapter under test, with a model server behind it that does what a case tells it to.
pub trait ForwarderFixture: Send + Sync + 'static {
    /// The adapter under test.
    type Forwarder: ModelForwarder;

    /// The adapter under test.
    fn forwarder(&self) -> &Self::Forwarder;

    /// The name of the one endpoint the adapter holds.
    fn endpoint(&self) -> &str;

    /// The next call gets `step`.
    fn will(&self, step: ForwardStep);

    /// Lets the next held chunk of a [`ForwardStep::Held`] go.
    fn release(&self);

    /// The bodies the server got, each as it was before it was signed.
    fn received(&self) -> Vec<Bytes>;

    /// Whether the server is still answering a call.
    fn is_answering(&self) -> bool;
}

async fn within<T>(case: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, case)
        .await
        .expect("the case timed out")
}

/// A body no adapter may touch: members it cannot know, and spacing a rewrite would lose.
const BODY: &str = r#"{"model": "up", "messages":[{"role":"user","content":"hé"}],  "x_unknown": {"b":1, "a":[1.50]}}"#;

fn call(f: &impl ForwarderFixture) -> ForwardRequest {
    ForwardRequest {
        endpoint: f.endpoint().to_owned(),
        body: Bytes::from_static(BODY.as_bytes()),
        stream: true,
        signed_prompt: Some(SignedPrompt::new(ENVELOPE.to_owned(), BINDING.to_owned())),
    }
}

async fn text(answer: ForwardAnswer) -> String {
    let chunks: Vec<Bytes> = answer
        .body
        .map(|chunk| chunk.expect("a whole body"))
        .collect()
        .await;
    String::from_utf8(chunks.concat()).expect("text")
}

/// The server gets the body the relay gave, byte for byte.
pub async fn the_body_arrives_as_it_was_given<F: ForwarderFixture>(f: F) {
    f.will(ForwardStep::json("{}"));
    within(f.forwarder().forward(call(&f)))
        .await
        .expect("an answer");
    assert_eq!(f.received(), [Bytes::from_static(BODY.as_bytes())]);
}

/// The status, the content type and the body come back as the server gave them.
pub async fn the_answer_comes_back_byte_for_byte<F: ForwarderFixture>(f: F) {
    let body = r#"{"choices" : [ {"reasoning":"…"} ],"usage":{"total_tokens":3}}"#;
    f.will(ForwardStep::json(body));
    let answer = within(f.forwarder().forward(call(&f)))
        .await
        .expect("an answer");
    assert_eq!(answer.status, 200);
    assert_eq!(answer.content_type.as_deref(), Some("application/json"));
    assert_eq!(within(text(answer)).await, body);
}

/// A chunk reaches the caller while the server still holds the next one.
pub async fn a_chunk_is_passed_on_before_the_next_exists<F: ForwarderFixture>(f: F) {
    f.will(ForwardStep::Held(vec![
        Bytes::from_static(b"data: 1\n\n"),
        Bytes::from_static(b"data: 2\n\n"),
    ]));
    let mut answer = within(f.forwarder().forward(call(&f)))
        .await
        .expect("an answer");
    let first = within(answer.body.next())
        .await
        .expect("a chunk")
        .expect("a chunk");
    assert_eq!(first, "data: 1\n\n");
    f.release();
    let second = within(answer.body.next())
        .await
        .expect("a chunk")
        .expect("a chunk");
    assert_eq!(second, "data: 2\n\n");
    assert!(within(answer.body.next()).await.is_none());
}

/// Dropping the body ends the call at the server: nobody pays for an answer nobody reads.
pub async fn dropping_the_answer_hangs_up<F: ForwarderFixture>(f: F) {
    f.will(ForwardStep::Stalled(vec![Bytes::from_static(
        b"data: 1\n\n",
    )]));
    let mut answer = within(f.forwarder().forward(call(&f)))
        .await
        .expect("an answer");
    within(answer.body.next())
        .await
        .expect("a chunk")
        .expect("a chunk");
    assert!(f.is_answering());
    drop(answer);
    within(async {
        while f.is_answering() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
}

/// A refusal is the server's answer, with its status, its body and the wait it names.
pub async fn a_refusal_is_an_answer_with_its_status<F: ForwarderFixture>(f: F) {
    for status in [400, 401, 403, 429, 500] {
        f.will(ForwardStep::Answer {
            status,
            content_type: "application/json",
            retry_after: (status == 429).then_some(Duration::from_secs(2)),
            chunks: vec![Bytes::from_static(b"{\"error\":{}}")],
        });
        let answer = within(f.forwarder().forward(call(&f)))
            .await
            .expect("an answer");
        assert_eq!(answer.status, status);
        let wait = (status == 429).then_some(Duration::from_secs(2));
        assert_eq!(answer.retry_after, wait);
        assert_eq!(within(text(answer)).await, "{\"error\":{}}");
    }
    assert_eq!(f.received().len(), 5, "nothing is tried again");
}

/// An endpoint nobody answers at is a transient failure.
pub async fn an_endpoint_that_is_down_is_transient<F: ForwarderFixture>(f: F) {
    f.will(ForwardStep::Unreachable);
    let error = within(f.forwarder().forward(call(&f)))
        .await
        .expect_err("no answer");
    assert_eq!(error.class(), ErrorClass::Transient, "{error}");
}

/// A redirect is an error of its own, and the place it names is never asked.
pub async fn a_redirect_is_never_followed<F: ForwarderFixture>(f: F) {
    f.will(ForwardStep::Redirect);
    let error = within(f.forwarder().forward(call(&f)))
        .await
        .expect_err("no answer");
    assert!(matches!(error, ForwardError::Redirected), "{error:?}");
    assert_eq!(f.received().len(), 1);
}

/// Without the person's envelope and its binding nothing is sent.
pub async fn a_call_with_no_whole_signed_prompt_is_not_sent<F: ForwarderFixture>(f: F) {
    let mut none = call(&f);
    none.signed_prompt = None;
    let mut half = call(&f);
    half.signed_prompt = half
        .signed_prompt
        .map(|p| SignedPrompt { binding: None, ..p });
    for request in [none, half] {
        let error = within(f.forwarder().forward(request))
            .await
            .expect_err("no answer");
        assert!(matches!(error, ForwardError::NotSigned), "{error:?}");
    }
    assert!(f.received().is_empty());
}

/// A name the adapter does not hold is sent nowhere.
pub async fn an_unknown_endpoint_is_not_configured<F: ForwarderFixture>(f: F) {
    let request = ForwardRequest {
        endpoint: "another-endpoint".to_owned(),
        ..call(&f)
    };
    let error = within(f.forwarder().forward(request))
        .await
        .expect_err("no answer");
    assert!(matches!(error, ForwardError::NotConfigured), "{error:?}");
    assert!(f.received().is_empty());
}

/// Neither a request, an answer nor an error shows the body or the person's envelope.
pub async fn no_error_shows_the_signed_prompt<F: ForwarderFixture>(f: F) {
    let mut shown = format!("{:?}", call(&f));
    for step in [ForwardStep::Unreachable, ForwardStep::Redirect] {
        f.will(step);
        let error = within(f.forwarder().forward(call(&f)))
            .await
            .expect_err("no answer");
        shown.push_str(&format!("{error} {error:?}"));
    }
    f.will(ForwardStep::status(401, "bad key"));
    let answer = within(f.forwarder().forward(call(&f)))
        .await
        .expect("an answer");
    shown.push_str(&format!("{answer:?}"));
    for secret in [ENVELOPE, BINDING, "x_unknown", "bad key"] {
        assert!(!shown.contains(secret), "{secret} is in {shown}");
    }
}
