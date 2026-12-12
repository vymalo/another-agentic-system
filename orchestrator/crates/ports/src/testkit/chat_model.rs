//! `ChatModel` conformance cases: what the dispatcher relies on from any model adapter, stated once
//! and run against the OpenAI-compatible adapter (over real HTTP, against an in-process stub of
//! the endpoint) and against the scripted in-memory model.
//!
//! An implementation supplies a [`ModelFixture`]: a model, and the means to make what stands
//! behind it answer, fail transiently, ask to slow down, refuse, or say nothing in time. Each case
//! is `async fn(fixture)` and gives up after 10 seconds.
//!
//! What is deliberately not asserted: the wording of any error, the wire format, and how many
//! times the adapter tries before it gives up (it may try more than once, never forever).

use std::future::Future;
use std::time::Duration;

use orch_core::{Classify, ErrorClass};

use crate::{ChatModel, ChatRequest, ModelError};

/// How long a case may take before it fails.
const CASE_TIMEOUT: Duration = Duration::from_secs(10);

/// A model adapter under test, with an endpoint behind it that does what a case tells it to.
pub trait ModelFixture: Send + Sync + 'static {
    /// The adapter under test.
    type Model: ChatModel;

    /// The adapter under test.
    fn model(&self) -> &Self::Model;

    /// The person's envelope every question of the cases carries (ADR 0123). No error and no
    /// debug text may show it.
    fn secret(&self) -> &str;

    /// The name of the one endpoint the adapter holds, which is what a request names. The adapter
    /// holds no other.
    fn endpoint(&self) -> &str;

    /// The next question is answered with `text`.
    fn will_answer(&self, text: &str);

    /// The next question is answered with `text` and the endpoint says the call spent `input`
    /// tokens in and `output` tokens out (the sum is its total).
    fn will_answer_spending(&self, text: &str, input: u64, output: u64);

    /// The next questions find the endpoint failing (a 5xx, a dropped connection).
    fn will_be_unreachable(&self);

    /// The next questions are told to slow down.
    fn will_rate_limit(&self);

    /// The next questions are refused for good (an unknown model, a request it cannot read).
    fn will_reject(&self);

    /// The next questions are refused for the credential (a 401 or a plain 403).
    fn will_refuse_the_credential(&self);

    /// The next questions are refused because the person's signed prompt is too old.
    fn will_say_the_prompt_expired(&self);

    /// The next questions are refused because the person's signed prompt is not valid.
    fn will_say_the_prompt_invalid(&self);

    /// The next questions are answered with something that is not a chat completion.
    fn will_answer_nonsense(&self);

    /// What the endpoint was last asked, when it was asked anything.
    fn last_request(&self) -> Option<ChatRequest>;
}

/// The question every case asks, of the endpoint the fixture holds.
fn question(f: &impl ModelFixture) -> ChatRequest {
    ChatRequest {
        endpoint: f.endpoint().to_owned(),
        model: "mock-title".to_owned(),
        system: "Reply with a short title.".to_owned(),
        user: "Title this: how do I fix the build?".to_owned(),
        max_tokens: 24,
        signed_prompt: Some(orch_core::SignedPrompt::new(
            f.secret().to_owned(),
            "binding-bytes".to_owned(),
        )),
    }
}

async fn within<T>(case: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, case)
        .await
        .expect("the case timed out")
}

async fn failure<F: ModelFixture>(f: &F) -> ModelError {
    within(f.model().complete(&question(f)))
        .await
        .expect_err("the question should fail")
}

/// The answer is the model's text, and the endpoint was asked the question as it was put.
pub async fn the_answer_is_the_models_text<F: ModelFixture>(f: F) {
    f.will_answer("Fix the build");
    let text = within(f.model().complete(&question(&f)))
        .await
        .expect("an answer");
    assert_eq!(text.trim(), "Fix the build");
    let asked = f.last_request().expect("the endpoint was asked");
    assert_eq!(asked.model, "mock-title");
    assert_eq!(asked.system, "Reply with a short title.");
    assert!(asked.user.contains("how do I fix the build?"), "{asked:?}");
}

/// The answer says the tokens the endpoint said the call spent, and its text is the one `complete`
/// gives: the person's usage is made of these numbers (ADR 0065).
pub async fn the_answer_says_the_tokens_the_endpoint_said<F: ModelFixture>(f: F) {
    f.will_answer_spending("Fix the build", 120, 8);
    let answer = within(f.model().answer(&question(&f)))
        .await
        .expect("an answer");
    assert_eq!(answer.text.trim(), "Fix the build");
    let tokens = answer.tokens.expect("the endpoint said its tokens");
    assert_eq!(
        (
            tokens.input_tokens,
            tokens.output_tokens,
            tokens.total_tokens
        ),
        (120, 8, 128)
    );
    // `complete` is the same text
    f.will_answer_spending("Fix the build", 120, 8);
    let text = within(f.model().complete(&question(&f)))
        .await
        .expect("an answer");
    assert_eq!(text.trim(), "Fix the build");
}

/// An endpoint that says no tokens gives an answer with none: a count is never made up.
pub async fn an_answer_without_tokens_has_none<F: ModelFixture>(f: F) {
    f.will_answer("Fix the build");
    let answer = within(f.model().answer(&question(&f)))
        .await
        .expect("an answer");
    assert_eq!(answer.text.trim(), "Fix the build");
    assert_eq!(answer.tokens, None);
}

/// A model that is down is a transient failure: asking again can help.
pub async fn an_endpoint_that_fails_is_transient<F: ModelFixture>(f: F) {
    f.will_be_unreachable();
    let err = failure(&f).await;
    assert_eq!(err.class(), ErrorClass::Transient, "{err}");
    assert!(err.is_retryable());
}

/// An endpoint that says nonsense is not an answer, and asking again can help.
pub async fn nonsense_is_not_an_answer<F: ModelFixture>(f: F) {
    f.will_answer_nonsense();
    let err = failure(&f).await;
    assert_eq!(err.class(), ErrorClass::Transient, "{err}");
}

/// A model that asks to slow down is rate limited, and the wait it names is passed on.
pub async fn a_rate_limit_is_rate_limited<F: ModelFixture>(f: F) {
    f.will_rate_limit();
    let err = failure(&f).await;
    assert_eq!(err.class(), ErrorClass::RateLimited, "{err}");
    assert!(err.is_retryable());
}

/// A request the model refuses for good is invalid: asking the same again never helps.
pub async fn a_refusal_is_permanent<F: ModelFixture>(f: F) {
    f.will_reject();
    let err = failure(&f).await;
    assert_eq!(err.class(), ErrorClass::Invalid, "{err}");
    assert!(!err.is_retryable());
}

/// A credential the endpoint refuses is unauthenticated, permanently.
pub async fn a_refused_credential_is_unauthenticated<F: ModelFixture>(f: F) {
    f.will_refuse_the_credential();
    let err = failure(&f).await;
    assert_eq!(err.class(), ErrorClass::Unauthenticated, "{err}");
    assert!(!err.is_retryable());
}

/// A signed prompt the endpoint calls expired is its own error, retried by nobody: the call waits
/// for the person's next signed message.
pub async fn an_expired_prompt_is_its_own_error<F: ModelFixture>(f: F) {
    f.will_say_the_prompt_expired();
    let err = failure(&f).await;
    assert!(matches!(err, ModelError::PromptExpired), "{err}");
    assert!(!err.is_retryable());
}

/// A signed prompt the endpoint refuses is its own error, not a refused credential.
pub async fn an_invalid_prompt_is_its_own_error<F: ModelFixture>(f: F) {
    f.will_say_the_prompt_invalid();
    let err = failure(&f).await;
    assert!(matches!(err, ModelError::PromptInvalid), "{err}");
    assert!(!err.is_retryable());
}

/// Whatever went wrong, the person's envelope is in no error text and no debug text.
pub async fn the_credential_is_never_in_an_error<F: ModelFixture>(f: F) {
    let secret = f.secret().to_owned();
    assert!(
        !secret.is_empty(),
        "the fixture must have an envelope to hide"
    );
    for arm in 0..7 {
        match arm {
            0 => f.will_be_unreachable(),
            1 => f.will_rate_limit(),
            2 => f.will_reject(),
            3 => f.will_refuse_the_credential(),
            4 => f.will_say_the_prompt_expired(),
            5 => f.will_say_the_prompt_invalid(),
            _ => f.will_answer_nonsense(),
        }
        let err = failure(&f).await;
        let shown = format!("{err} | {err:?} | {}", orch_core::report(&err));
        assert!(!shown.contains(&secret), "arm {arm}: {shown}");
    }
}

/// A request that names an endpoint the model does not hold is not configured, for good: the
/// configuration decides which names exist, and asking again never helps. Nothing reaches the
/// endpoint it does hold.
pub async fn an_unknown_endpoint_is_not_configured<F: ModelFixture>(f: F) {
    f.will_answer("Fix the build");
    let unknown = ChatRequest {
        endpoint: "no-such-endpoint".to_owned(),
        ..question(&f)
    };
    let err = within(f.model().complete(&unknown))
        .await
        .expect_err("an endpoint that is not held");
    assert!(matches!(err, ModelError::NotConfigured), "{err}");
    assert_eq!(err.class(), ErrorClass::Unsupported, "{err}");
    assert!(!err.is_retryable());
    assert!(
        f.last_request().is_none(),
        "the question went to an endpoint it did not name"
    );
    // and the endpoint that is held still answers
    let text = within(f.model().complete(&question(&f)))
        .await
        .expect("an answer");
    assert_eq!(text.trim(), "Fix the build");
}
