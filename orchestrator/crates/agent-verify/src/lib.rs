//! The check of an agent's signature on the agents' listener (ADR 0126, decision 3).
//!
//! An agent that calls the thread tools signs the call with its own leaf, a certificate of kind `agent` from the identity provider,
//! as a `Request-Signature` (a detached `COSE_Sign1` over the audience, the method, the path, the query and the SHA-256 of the body).
//! [`require_agent_signature`] is the layer that checks it: the key's sealed record, the signature, the time window, the replay claim
//! and the deny lists are `adam-request-verify`'s, and this crate adds the two rules of the listener: the call must be signed, and the
//! signer must be of kind `agent`. The per-thread token stays the capability: this layer answers who calls, not what it may do.
//!
//! The stores behind the [`Verifier`] are the caller's, so a deployment without them mounts no layer and the listener checks the
//! token alone, as before.

use std::sync::Arc;

use adam_request_verify::error::Reason;
use adam_request_verify::verify::{Plan, Policy, ReqView, Verifier};
use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// The header that carries the signature.
pub const SIGNATURE_HEADER: &str = "request-signature";

/// The kind of record an agent's leaf has. A signature of another kind is refused.
pub const AGENT_KIND: &str = "agent";

/// The largest body of a call, bytes, unless [`AgentVerify::with_max_body`] says another. A thread-tools call is a JSON-RPC message.
pub const MAX_BODY: usize = 1024 * 1024;

/// What the layer knows about the signer of a call that passed: an extension of the request, for the handler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedAgent {
    /// The record's subject, `agent:<namespace>/<serviceaccount>`.
    pub sub: String,
    /// The workload's name, `<namespace>/<serviceaccount>` (the record's device).
    pub name: String,
    /// The key id, in hex.
    pub kid: String,
}

/// The layer's state: the verifier, the audience a signature must name and the body bound.
#[derive(Clone)]
pub struct AgentVerify {
    verifier: Arc<Verifier>,
    audience: Arc<str>,
    max_body: usize,
}

impl std::fmt::Debug for AgentVerify {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentVerify")
            .field("audience", &self.audience)
            .field("max_body", &self.max_body)
            .finish_non_exhaustive()
    }
}

impl AgentVerify {
    /// The check over `verifier`, for signatures made for `audience` (the listener's origin).
    #[must_use]
    pub fn new(verifier: Verifier, audience: impl Into<Arc<str>>) -> Self {
        Self {
            verifier: Arc::new(verifier),
            audience: audience.into(),
            max_body: MAX_BODY,
        }
    }

    /// The same, with bodies of at most `max_body` bytes.
    #[must_use]
    pub fn with_max_body(mut self, max_body: usize) -> Self {
        self.max_body = max_body;
        self
    }

    /// Whether the store the records are read from answers (a readiness check).
    pub async fn ready(&self) -> bool {
        self.verifier.ready().await
    }
}

/// The answer for a refusal. The reason goes to the log, never to the caller.
fn refuse(reason: Reason) -> Response {
    tracing::info!(reason = reason.as_str(), "an agent's call was refused");
    let status = match reason {
        Reason::TooLarge | Reason::Oversize => StatusCode::PAYLOAD_TOO_LARGE,
        Reason::RateLimited(_) => StatusCode::TOO_MANY_REQUESTS,
        Reason::Unavailable | Reason::Timeout | Reason::Saturated => {
            StatusCode::SERVICE_UNAVAILABLE
        }
        _ => StatusCode::UNAUTHORIZED,
    };
    status.into_response()
}

/// The layer: `axum::middleware::from_fn_with_state(state, require_agent_signature)`.
///
/// It reads the body (at most the bound), checks the signature over its hash, and passes the same body on with a [`VerifiedAgent`]
/// in the request's extensions. A call with no `Request-Signature`, a signature that fails, and a signer that is not of kind `agent`
/// are 401; a store that does not answer is 503.
pub async fn require_agent_signature(
    State(check): State<AgentVerify>,
    request: Request,
    next: Next,
) -> Response {
    let (parts, body) = request.into_parts();
    let Some(signature) = parts
        .headers
        .get(SIGNATURE_HEADER)
        .and_then(|v| v.to_str().ok())
    else {
        return refuse(Reason::Malformed);
    };
    let content_length = parts
        .headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let view = ReqView {
        method: parts.method.as_str(),
        addr: None,
        path: parts.uri.path(),
        query: parts.uri.query(),
        request_signature: Some(signature),
        stream_header: None,
        content_type: None,
        has_body: true,
        content_length,
    };
    let policy = Policy {
        audience: &check.audience,
        max_body: check.max_body as u64,
        max_stream: check.max_body as u64,
    };
    let plan = match check.verifier.admit(&view, &policy).await {
        Ok(plan) => plan,
        Err(reason) => return refuse(reason),
    };
    let (identity, bytes) = match plan {
        Plan::Buffer(pending) => {
            let max = usize::try_from(pending.max).unwrap_or(usize::MAX);
            let Ok(bytes) = to_bytes(body, max).await else {
                return refuse(Reason::TooLarge);
            };
            match pending.finish(&check.verifier, &bytes).await {
                Ok(identity) => (identity, bytes),
                Err(reason) => return refuse(reason),
            }
        }
        Plan::Done(identity) => {
            let Ok(bytes) = to_bytes(body, check.max_body).await else {
                return refuse(Reason::TooLarge);
            };
            // A signature decided without the body binds an empty one: a body that follows is not what was signed.
            if !bytes.is_empty() {
                return refuse(Reason::BadSignature);
            }
            (identity, bytes)
        }
        // A signed body or stream is not what this listener takes: the agent's call is a plain body with a detached signature.
        Plan::Stream(_) | Plan::Message(_) => return refuse(Reason::UnsupportedMediaType),
    };
    if identity.kind != AGENT_KIND {
        // Not a `Reason` of the verifier: the signature is good and nothing is revoked. The caller gets the same bare 401.
        tracing::info!(reason = "wrong_kind", kind = %identity.kind, "an agent's call was refused");
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut request = Request::from_parts(parts, Body::from(bytes));
    request.extensions_mut().insert(VerifiedAgent {
        sub: identity.sub,
        name: identity.device,
        kid: identity.kid,
    });
    next.run(request).await
}
