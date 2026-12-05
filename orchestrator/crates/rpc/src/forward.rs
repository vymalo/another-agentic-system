//! The forwarder: a procedure call turned back into the request a handler of the HTTP edge serves,
//! sent in process, and its answer turned back into the procedure's output.
//!
//! The request goes to an [`axum::Router`] with `tower::ServiceExt::oneshot`: no socket, no second
//! parse of the credentials. That router is the one **in front of** the identity layer, so the
//! caller's [`Principal`] is put in the request's extensions here, as the layer would have.

use axum::Router;
use axum::body::{Body, to_bytes};
use cratestack::{CratestackContext, CratestackError, Value};
use futures::stream::BoxStream;
use futures::{Stream, StreamExt};
use orch_agui_proto::compact::{Decoder, Item};
use orch_ports::Principal;
use tower::ServiceExt;

use crate::auth::principal_of;
use crate::error::{bad_request, from_answer, internal};
use crate::route::Route;

/// The most an answer of a handler may weigh before it is refused: far above any thread or page.
const MAX_ANSWER_BYTES: usize = 32 * 1024 * 1024;

/// One item of an AG-UI stream, before it takes the shape of a schema's `AguiFrame`.
#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    /// An AG-UI event and, when it is a resume point, its id.
    Event {
        /// The log's `seq`, for a resume point.
        id: Option<i64>,
        /// The event, as JSON.
        event: serde_json::Value,
    },
    /// Where the log ends.
    Cursor(i64),
    /// A keep-alive.
    Keepalive,
}

/// Sends the calls of one schema to one router.
#[derive(Clone)]
pub struct Forwarder {
    internal: Router,
    /// Whether the calls carry a person: the chat schema's do, the public one's do not.
    identity: bool,
}

impl Forwarder {
    /// A forwarder to `internal`; `identity` says the calls carry a [`Principal`].
    #[must_use]
    pub fn new(internal: Router, identity: bool) -> Self {
        Forwarder { internal, identity }
    }

    /// The caller, rebuilt from the context, for a call that carries one.
    fn caller(&self, ctx: &CratestackContext) -> Result<Option<Principal>, CratestackError> {
        if self.identity {
            principal_of(ctx).map(Some)
        } else {
            Ok(None)
        }
    }

    /// The request of a call, ready to send.
    fn request(
        &self,
        route: &Route,
        ctx: &CratestackContext,
        args: &impl serde::Serialize,
    ) -> Result<axum::http::Request<Body>, CratestackError> {
        let principal = self.caller(ctx)?;
        let args = serde_json::to_value(args).map_err(|e| bad_request(e.to_string()))?;
        route.request(&args, principal.as_ref())
    }

    /// Runs a call whose answer is one JSON body and returns the body.
    ///
    /// A 2xx with no body (a 202, a 204) is `{}`, the schema's `NoContent`.
    ///
    /// # Errors
    ///
    /// The error a non-2xx answer maps to (see [`crate::error`]), or an internal error when the
    /// answer is not JSON.
    pub async fn unary<O: serde::de::DeserializeOwned>(
        &self,
        route: &Route,
        ctx: &CratestackContext,
        args: &impl serde::Serialize,
    ) -> Result<O, CratestackError> {
        let request = self.request(route, ctx, args)?;
        let response = self
            .internal
            .clone()
            .oneshot(request)
            .await
            .unwrap_or_else(|never| match never {});
        let status = response.status();
        let body = to_bytes(response.into_body(), MAX_ANSWER_BYTES)
            .await
            .map_err(|e| internal(format!("{}: the answer could not be read: {e}", route.name)))?;
        if !status.is_success() {
            return Err(from_answer(status, &body));
        }
        let json: serde_json::Value = if body.is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_slice(&body)
                .map_err(|e| internal(format!("{}: the answer is not JSON: {e}", route.name)))?
        };
        serde_json::from_value(json).map_err(|e| {
            internal(format!(
                "{}: the answer is not what the schema says: {e}",
                route.name
            ))
        })
    }

    /// Runs a call whose answer is a stream of AG-UI frames and yields them as they arrive.
    ///
    /// The handler is asked for `application/cbor-seq` (ADR 0118, `agui/1`) and its body is decoded
    /// incrementally: a frame leaves as soon as its bytes have. A non-2xx answer before the stream
    /// opens is the first and only item, an error.
    pub fn frames(
        &self,
        route: &'static Route,
        ctx: &CratestackContext,
        args: &impl serde::Serialize,
    ) -> BoxStream<'static, Result<Frame, CratestackError>> {
        stream_of(self.internal.clone(), route, self.request(route, ctx, args)).boxed()
    }
}

/// The frames of the answer to `request`, which is the error the request could not be built with
/// when it could not.
fn stream_of(
    internal_router: Router,
    route: &'static Route,
    request: Result<axum::http::Request<Body>, CratestackError>,
) -> impl Stream<Item = Result<Frame, CratestackError>> + Send + use<> {
    {
        cratestack::async_stream::stream! {
            let request = match request {
                Ok(request) => request,
                Err(error) => {
                    yield Err(error);
                    return;
                }
            };
            let response = internal_router
                .oneshot(request)
                .await
                .unwrap_or_else(|never| match never {});
            let status = response.status();
            if !status.is_success() {
                let body = to_bytes(response.into_body(), MAX_ANSWER_BYTES)
                    .await
                    .unwrap_or_default();
                yield Err(from_answer(status, &body));
                return;
            }
            let mut body = response.into_body().into_data_stream();
            let mut decoder = Decoder::new();
            while let Some(chunk) = body.next().await {
                let chunk = match chunk {
                    Ok(chunk) => chunk,
                    Err(e) => {
                        yield Err(internal(format!("{}: the stream broke: {e}", route.name)));
                        return;
                    }
                };
                let items = match decoder.push(&chunk) {
                    Ok(items) => items,
                    Err(e) => {
                        yield Err(internal(format!("{}: {e}", route.name)));
                        return;
                    }
                };
                for item in items {
                    match item {
                        Item::Frame { id, event } => yield Ok(Frame::Event { id, event }),
                        Item::Head(seq) => yield Ok(Frame::Cursor(seq)),
                        Item::KeepAlive => yield Ok(Frame::Keepalive),
                        // a kind this version does not know is skipped, as the layout says
                        Item::Unknown(_) => {}
                    }
                }
            }
            if let Err(e) = decoder.finish() {
                yield Err(internal(format!("{}: {e}", route.name)));
            }
        }
    }
}

/// An AG-UI event as the schema's open `Json`.
pub(crate) fn json_value(value: serde_json::Value) -> Value {
    Value::from_plain_json(value)
}
