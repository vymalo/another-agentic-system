//! The forwarder: a procedure call turned back into the request a handler of the HTTP edge serves,
//! sent in process, and its answer turned back into the procedure's output.
//!
//! The request goes to an [`axum::Router`] with `tower::ServiceExt::oneshot`: no socket, no second
//! parse of the credentials. That router is the one **in front of** the identity layer, so the
//! caller's [`Principal`] is put in the request's extensions here, as the layer would have. The handler
//! runs on a task of its own (see `send`), so that its stack does not stand on the dispatcher's.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::response::IntoResponse;
use cratestack::{CratestackContext, CratestackError, Value};
use futures::stream::BoxStream;
use futures::{Stream, StreamExt};
use orch_agui_proto::compact::{Decoder, Item};
use orch_ports::Principal;
use tower::ServiceExt;
use tracing::Instrument;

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

/// One item of a file answer, before it takes the shape of a schema's `FileFrame` (ADR 0133).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileItem {
    /// What the handler's headers said of the file.
    Head {
        /// `Content-Type`.
        media_type: Option<String>,
        /// `Content-Disposition`.
        content_disposition: Option<String>,
        /// `Cache-Control`.
        cache_control: Option<String>,
        /// `ETag`.
        etag: Option<String>,
        /// `Content-Length`.
        size: Option<u64>,
    },
    /// A piece of the file, in order.
    Data(bytes::Bytes),
    /// The file is read from `location` (a presigned URL), not from here.
    Redirect {
        /// `Location`.
        location: String,
        /// `Cache-Control`.
        cache_control: Option<String>,
    },
}

/// The most bytes of a file one item carries: a piece that is larger is cut.
pub const MAX_PIECE_BYTES: usize = 256 * 1024;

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
        self.answer(route, request).await
    }

    /// Sends `request` and reads the JSON answer.
    async fn answer<O: serde::de::DeserializeOwned>(
        &self,
        route: &Route,
        request: axum::http::Request<Body>,
    ) -> Result<O, CratestackError> {
        let response = send(self.internal.clone(), request).await;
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

    /// Runs a call that carries a file (`data`, the raw body) and returns the JSON body of the answer.
    ///
    /// # Errors
    ///
    /// As [`unary`](Self::unary).
    pub async fn upload<O: serde::de::DeserializeOwned>(
        &self,
        route: &Route,
        ctx: &CratestackContext,
        args: &impl serde::Serialize,
        data: Vec<u8>,
    ) -> Result<O, CratestackError> {
        let principal = self.caller(ctx)?;
        let args = serde_json::to_value(args).map_err(|e| bad_request(e.to_string()))?;
        let request = route.upload_request(&args, principal.as_ref(), data)?;
        self.answer(route, request).await
    }

    /// Runs a call whose answer is a file and yields it as the handler sends it: its head, then its
    /// pieces (each at most [`MAX_PIECE_BYTES`]), or the redirect the handler answers. A refusal
    /// before the file opens is the first and only item, an error.
    pub fn file(
        &self,
        route: &'static Route,
        ctx: &CratestackContext,
        args: &impl serde::Serialize,
    ) -> BoxStream<'static, Result<FileItem, CratestackError>> {
        file_of(self.internal.clone(), route, self.request(route, ctx, args)).boxed()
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

/// Ends the task of a call when the call is dropped, so that a caller that goes away stops its handler
/// as it did when the handler ran inside the call.
struct AbortOnDrop(tokio::task::AbortHandle);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Sends `request` to the router of the handlers and answers what they answer, **on a task of its
/// own**.
///
/// A task starts at the base of a worker's stack. Run inside the call instead, the handler's frames
/// would stand on top of the dispatcher's: in a debug build the generated dispatcher of the schema has
/// a frame of about 600 KiB that grows with every procedure, and the deepest handler (`run`) needs more
/// than a megabyte below it, so together they pass the 2 MiB of a worker (`tests/stack_headroom.rs`).
/// Apart, the depth is the larger of the two. The task is aborted when the call is dropped, the span of
/// the call is kept, and a panic of the handler is raised again here, as it would have been.
async fn send(router: Router, request: axum::http::Request<Body>) -> axum::response::Response {
    let task = tokio::spawn(
        async move {
            router
                .oneshot(request)
                .await
                .unwrap_or_else(|never| match never {})
        }
        .instrument(tracing::Span::current()),
    );
    let _abort = AbortOnDrop(task.abort_handle());
    match task.await {
        Ok(response) => response,
        Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
        // the runtime is shutting down: nothing can answer
        Err(_) => axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

/// The text of a header, when it is one.
fn header_text(headers: &axum::http::HeaderMap, name: axum::http::HeaderName) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// The items of the file the handler answers to `request`: see [`Forwarder::file`].
fn file_of(
    internal_router: Router,
    route: &'static Route,
    request: Result<axum::http::Request<Body>, CratestackError>,
) -> impl Stream<Item = Result<FileItem, CratestackError>> + Send + use<> {
    use axum::http::header::{
        CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE, ETAG, LOCATION,
    };
    cratestack::async_stream::stream! {
        let request = match request {
            Ok(request) => request,
            Err(error) => {
                yield Err(error);
                return;
            }
        };
        let response = send(internal_router, request).await;
        let status = response.status();
        if status.is_redirection() {
            // the handler signed a URL the file is read from (`artifacts.s3.downloads: redirect`)
            match header_text(response.headers(), LOCATION) {
                Some(location) => yield Ok(FileItem::Redirect {
                    location,
                    cache_control: header_text(response.headers(), CACHE_CONTROL),
                }),
                None => yield Err(internal(format!("{}: a redirect without a location", route.name))),
            }
            return;
        }
        if !status.is_success() {
            let body = to_bytes(response.into_body(), MAX_ANSWER_BYTES)
                .await
                .unwrap_or_default();
            yield Err(from_answer(status, &body));
            return;
        }
        let headers = response.headers();
        yield Ok(FileItem::Head {
            media_type: header_text(headers, CONTENT_TYPE),
            content_disposition: header_text(headers, CONTENT_DISPOSITION),
            cache_control: header_text(headers, CACHE_CONTROL),
            etag: header_text(headers, ETAG),
            size: header_text(headers, CONTENT_LENGTH).and_then(|text| text.parse().ok()),
        });
        let mut body = response.into_body().into_data_stream();
        while let Some(chunk) = body.next().await {
            match chunk {
                Ok(mut chunk) => {
                    while chunk.len() > MAX_PIECE_BYTES {
                        yield Ok(FileItem::Data(chunk.split_to(MAX_PIECE_BYTES)));
                    }
                    if !chunk.is_empty() {
                        yield Ok(FileItem::Data(chunk));
                    }
                }
                Err(e) => {
                    yield Err(internal(format!("{}: the file broke off: {e}", route.name)));
                    return;
                }
            }
        }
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
            let response = send(internal_router, request).await;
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
