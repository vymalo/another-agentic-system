//! What the relay answers when it does not pass an answer on: OpenAI's error envelope with a code
//! of the contract (`docs/api/model-relay-v1/answers.md`).

use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

/// Every answer the relay makes itself. The closed list of the contract: a code is never made up at
/// the place that refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// No bearer token at all.
    NoToken,
    /// A token that fails a check, whichever.
    InvalidToken,
    /// An `Origin`, or a `Host` that is not allowed.
    Forbidden,
    /// The task the token was minted for is over.
    TaskOver,
    /// The person's message was not signed, so the call cannot be billed.
    PromptNotSigned,
    /// A body that is not a call: why.
    InvalidRequest(&'static str),
    /// A body that did not arrive in time.
    RequestTimeout,
    /// A body over the limit.
    TooLarge,
    /// A model the token does not allow.
    ModelNotFound,
    /// Another route.
    UnsupportedEndpoint,
    /// The thread's budget is used.
    BudgetExhausted,
    /// The person's limits are used.
    LimitReached,
    /// As many calls as one job may make.
    TooManyCalls,
    /// As many calls at once as one thread may make.
    TooManyRequests,
    /// The orchestrator cannot answer now.
    Unavailable,
    /// The endpoint refused the orchestrator.
    UpstreamAuth,
    /// The endpoint cannot be reached, answered something that cannot be passed on, or failed with
    /// this status.
    Upstream(StatusCode),
    /// The endpoint did not answer in time.
    UpstreamTimeout,
}

impl Refusal {
    fn parts(self) -> (StatusCode, &'static str, &'static str) {
        use StatusCode as S;
        match self {
            Refusal::NoToken | Refusal::InvalidToken => (
                S::UNAUTHORIZED,
                "invalid_token",
                "a valid bearer token is required",
            ),
            Refusal::Forbidden => (S::FORBIDDEN, "forbidden", "this request is not served here"),
            Refusal::TaskOver => (S::FORBIDDEN, "task_over", "this task is over"),
            Refusal::PromptNotSigned => (
                S::FORBIDDEN,
                "prompt_not_signed",
                "the person's message was not signed, so no model can be called for it",
            ),
            Refusal::InvalidRequest(why) => (S::BAD_REQUEST, "invalid_request", why),
            Refusal::RequestTimeout => (
                S::REQUEST_TIMEOUT,
                "request_timeout",
                "the request did not arrive in time",
            ),
            Refusal::TooLarge => (
                S::PAYLOAD_TOO_LARGE,
                "request_too_large",
                "the request is too large",
            ),
            Refusal::ModelNotFound => (
                S::NOT_FOUND,
                "model_not_found",
                "this model is not offered here: see /v1/models",
            ),
            Refusal::UnsupportedEndpoint => (
                S::NOT_FOUND,
                "unsupported_endpoint",
                "only /v1/chat/completions and /v1/models are served",
            ),
            Refusal::BudgetExhausted => (
                S::TOO_MANY_REQUESTS,
                "budget_exhausted",
                "this thread's model budget is used up",
            ),
            Refusal::LimitReached => (
                S::TOO_MANY_REQUESTS,
                "budget_exhausted",
                "the person has reached their usage limit",
            ),
            Refusal::TooManyCalls => (
                S::TOO_MANY_REQUESTS,
                "budget_exhausted",
                "this task has made as many model calls as one task may",
            ),
            Refusal::TooManyRequests => (
                S::TOO_MANY_REQUESTS,
                "too_many_requests",
                "too many model calls at once",
            ),
            Refusal::Unavailable => (
                S::SERVICE_UNAVAILABLE,
                "unavailable",
                "temporarily unavailable",
            ),
            Refusal::UpstreamAuth => (
                S::BAD_GATEWAY,
                "upstream_auth",
                "the model endpoint refused the orchestrator",
            ),
            Refusal::Upstream(status) => (status, "upstream_error", "the model endpoint failed"),
            Refusal::UpstreamTimeout => (
                S::GATEWAY_TIMEOUT,
                "upstream_timeout",
                "the model endpoint did not answer in time",
            ),
        }
    }

    /// The `code`: what the log says of the call.
    pub(crate) fn code(self) -> &'static str {
        self.parts().1
    }

    /// The envelope.
    pub(crate) fn body(self) -> Value {
        let (_, code, message) = self.parts();
        json!({"error": {"message": message, "type": code, "code": code}})
    }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let mut response = (self.parts().0, Json(self.body())).into_response();
        let headers = response.headers_mut();
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        // RFC 6750: no error code when the request carried no credentials
        let extra = match self {
            Refusal::NoToken => Some((header::WWW_AUTHENTICATE, "Bearer")),
            Refusal::InvalidToken => {
                Some((header::WWW_AUTHENTICATE, r#"Bearer error="invalid_token""#))
            }
            Refusal::TooManyRequests | Refusal::Unavailable => Some((header::RETRY_AFTER, "2")),
            _ => None,
        };
        if let Some((name, value)) = extra {
            headers.insert(name, HeaderValue::from_static(value));
        }
        response
    }
}
