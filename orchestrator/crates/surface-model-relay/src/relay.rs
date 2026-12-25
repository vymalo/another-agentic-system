//! The two routes: the list of models, and a call from the agent to the endpoint and back.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Json;
use axum::body::{Body, to_bytes};
use axum::extract::{Extension, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use bytes::Bytes;
use futures::StreamExt as _;
use orch_app::{App, RelayClosed, RelaySeat};
use orch_cell::Cell;
use orch_core::{ThreadId, report, resolve_model};
use orch_ports::{ForwardAnswer, ForwardBody, ForwardError, ForwardRequest, ModelForwarder, Ports};
use orch_thread_token::RelayClaims;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::{Instant as Deadline, timeout, timeout_at};

use crate::ModelRelayConfig;
use crate::call::{Call, models};
use crate::error::Refusal;
use crate::meter::usage_of;
use crate::passing::Passing;
use crate::record::{Forwarded, Outcome};

/// How long the body of a call may take to arrive.
const BODY_TIMEOUT: Duration = Duration::from_secs(60);
/// The largest answer that is not a stream, which is read whole before any of it is passed on.
const MAX_ANSWER_BYTES: usize = 32 << 20;
/// The largest refusal that is passed on; the rest of a longer one is cut.
const MAX_REFUSAL_BYTES: usize = 64 << 10;
/// The bodies of calls this process holds at once, of all threads, counted in units of
/// [`HELD_UNIT`]: from before one is read until the endpoint has it.
pub(crate) const MAX_HELD_BYTES: usize = 512 << 20;
pub(crate) const HELD_UNIT: usize = 64 << 10;
/// How long what a job may do, read before the body, still holds once the body is here.
const SEAT_HOLDS: Duration = Duration::from_secs(1);

/// What the routes share.
pub(crate) struct Relay<P: Ports, F> {
    pub(crate) app: Arc<App<P>>,
    pub(crate) forwarder: F,
    pub(crate) config: ModelRelayConfig,
    /// How many calls each thread has open on this replica.
    pub(crate) open: Arc<Cell<HashMap<ThreadId, usize>>>,
    /// Room for the bodies of calls, of all threads.
    pub(crate) held: Arc<Semaphore>,
}

/// The size the request says its body has.
fn declared(request: &Request) -> Option<usize> {
    let length = request.headers().get(header::CONTENT_LENGTH)?;
    length.to_str().ok()?.parse().ok()
}

/// A place among the calls a thread may have open at once, given back when it is dropped.
pub(crate) struct Place {
    open: Arc<Cell<HashMap<ThreadId, usize>>>,
    thread: ThreadId,
}

impl Place {
    fn take(
        open: &Arc<Cell<HashMap<ThreadId, usize>>>,
        thread: ThreadId,
        most: usize,
    ) -> Option<Place> {
        open.with(|calls| {
            let n = calls.entry(thread).or_insert(0);
            (*n < most).then(|| *n += 1)
        })?;
        Some(Place {
            open: Arc::clone(open),
            thread,
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.open.with(|calls| {
            if let Some(n) = calls.get_mut(&self.thread) {
                *n -= 1;
                if *n == 0 {
                    calls.remove(&self.thread);
                }
            }
        });
    }
}

/// `GET /v1/models`: the models of the token.
pub(crate) async fn list(Extension(claims): Extension<RelayClaims>) -> Response {
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(models(&claims.models)),
    )
        .into_response()
}

/// Any other route of a thread.
pub(crate) async fn unsupported() -> Response {
    Refusal::UnsupportedEndpoint.into_response()
}

/// `POST /v1/chat/completions`.
pub(crate) async fn complete<P: Ports, F: ModelForwarder>(
    State(relay): State<Arc<Relay<P, F>>>,
    Extension(claims): Extension<RelayClaims>,
    request: Request,
) -> Response {
    let (thread, job) = (claims.base.thread, claims.base.job);
    let agent = claims.base.agent.clone();
    match relay.serve(claims, request).await {
        Ok(response) => response,
        Err(refusal) => {
            tracing::info!(%thread, job, %agent, outcome = "refused", code = refusal.code(), "a model call was refused");
            refusal.into_response()
        }
    }
}

impl<P: Ports, F: ModelForwarder> Relay<P, F> {
    async fn serve(&self, claims: RelayClaims, request: Request) -> Result<Response, Refusal> {
        // the place first: what a thread may hold in memory is this many bodies
        let place = Place::take(
            &self.open,
            claims.base.thread,
            self.config.max_concurrent_per_thread,
        )
        .ok_or(Refusal::TooManyRequests)?;
        // the job before the body: a token whose job is over makes nobody read eight megabytes
        let (mut signed_prompt, asked) = (self.seat(&claims).await?, Instant::now());
        let held = self.hold(&request)?;
        let body = self.read(request).await?;
        let call = Call::read(&body)?;
        drop(body);
        let model = resolve_model(
            claims.pick.as_ref(),
            &claims.models,
            self.config.offer.default(),
            call.model.as_deref(),
        )
        .ok_or(Refusal::ModelNotFound)?;
        // a model the deployment took off its list since the token was minted
        let upstream = self
            .config
            .upstreams
            .get(model)
            .ok_or(Refusal::ModelNotFound)?;
        if asked.elapsed() > SEAT_HOLDS {
            signed_prompt = self.seat(&claims).await?;
        }
        let (stream, max_output) = (call.stream, call.max_output);
        let body = call.into_body(&upstream.model)?;
        let started = Instant::now();
        let forwarded = Forwarded {
            app: Arc::clone(&self.app),
            claims: claims.base.clone(),
            id: format!("relay-{}", uuid::Uuid::new_v4()),
            model: model.clone(),
            endpoint: upstream.endpoint.clone(),
            context_window: self
                .config
                .offer
                .models()
                .iter()
                .find(|m| &m.id == model)
                .and_then(|m| m.context_window),
            request_bytes: body.len(),
            max_output,
            started,
            usage: None,
            answered: None,
            cut: false,
            recorded: false,
        };
        let request = ForwardRequest {
            endpoint: upstream.endpoint.clone(),
            body,
            stream,
            signed_prompt: Some(signed_prompt),
        };
        self.forward(forwarded, request, (place, held)).await
    }

    /// Room for the body among all the calls this process holds.
    fn hold(&self, request: &Request) -> Result<OwnedSemaphorePermit, Refusal> {
        let max = self.config.max_request_bytes;
        let bytes = declared(request).map_or(max, |n| n.min(max));
        let units = u32::try_from(bytes / HELD_UNIT + 1).unwrap_or(u32::MAX);
        Arc::clone(&self.held)
            .try_acquire_many_owned(units)
            .map_err(|_| Refusal::TooManyRequests)
    }

    /// The body, whole and within the limits.
    async fn read(&self, request: Request) -> Result<Bytes, Refusal> {
        let max = self.config.max_request_bytes;
        if declared(&request).is_some_and(|n| n > max) {
            return Err(Refusal::TooLarge);
        }
        match timeout(BODY_TIMEOUT, to_bytes(request.into_body(), max)).await {
            Ok(Ok(body)) => Ok(body),
            // the limit, or a connection that broke and reads no answer
            Ok(Err(_)) => Err(Refusal::TooLarge),
            Err(_) => Err(Refusal::RequestTimeout),
        }
    }

    /// Whether the call may be made now, and whose signed prompt it is billed to.
    async fn seat(&self, claims: &RelayClaims) -> Result<orch_core::SignedPrompt, Refusal> {
        let base = &claims.base;
        let seat = self
            .app
            .relay_seat(base.thread, base.job, &base.agent, base.caller)
            .await
            .map_err(|e| {
                tracing::error!(thread = %base.thread, error = %report(&e), "whether a model call may be made could not be read");
                Refusal::Unavailable
            })?;
        match seat {
            RelaySeat::Open(Some(signed)) => Ok(*signed),
            RelaySeat::Open(None) => Err(Refusal::PromptNotSigned),
            RelaySeat::Closed(RelayClosed::TaskOver) => Err(Refusal::TaskOver),
            RelaySeat::Closed(RelayClosed::NotGiven) => Err(Refusal::Forbidden),
            RelaySeat::Closed(RelayClosed::BudgetSpent) => Err(Refusal::BudgetExhausted),
            RelaySeat::Closed(RelayClosed::PersonLimit) => Err(Refusal::LimitReached),
            RelaySeat::Closed(RelayClosed::TooManyCalls) => Err(Refusal::TooManyCalls),
        }
    }

    /// Sends the call and answers with what comes back, once its first byte is there.
    async fn forward(
        &self,
        mut call: Forwarded<P>,
        request: ForwardRequest,
        (place, held): (Place, OwnedSemaphorePermit),
    ) -> Result<Response, Refusal> {
        let stream = request.stream;
        let limits = self.config.timeouts;
        let end = Deadline::now() + limits.call;
        let first_byte = (Deadline::now() + limits.first_byte).min(end);
        let answer = match timeout_at(first_byte, self.forwarder.forward(request)).await {
            Ok(Ok(answer)) => answer,
            Ok(Err(error)) => {
                if matches!(error, ForwardError::Broken { .. }) {
                    // the endpoint may have read it
                    call.answered = Some(0);
                    call.settle().await;
                } else {
                    // nothing was sent
                    call.costs_nothing();
                }
                let refusal = refusal_of(&error);
                tracing::warn!(endpoint = %call.endpoint, error = %report(&error), "a model call could not be forwarded");
                call.log(Outcome::Failed, StatusCode::BAD_GATEWAY.as_u16());
                return Err(refusal);
            }
            Err(_) => return Err(timed_out(call).await),
        };
        // the body is the endpoint's now
        drop(held);
        let status = StatusCode::from_u16(answer.status).unwrap_or(StatusCode::BAD_GATEWAY);
        if !status.is_success() {
            call.costs_nothing();
            call.log(Outcome::Failed, answer.status);
            return refused(status, answer, first_byte).await;
        }
        let headers = passed_on(&answer);
        let events = answer
            .content_type
            .as_deref()
            .is_some_and(|t| t.trim_start().starts_with("text/event-stream"));
        if !stream || !events {
            return whole(call, status, headers, answer.body, first_byte).await;
        }
        let mut body = answer.body;
        let first = match timeout_at(first_byte, body.next()).await {
            Ok(Some(Ok(chunk))) => chunk,
            Ok(None) => Bytes::new(),
            Ok(Some(Err(_))) => {
                call.settle().await;
                call.log(Outcome::Failed, StatusCode::BAD_GATEWAY.as_u16());
                return Err(Refusal::Upstream(StatusCode::BAD_GATEWAY));
            }
            Err(_) => return Err(timed_out(call).await),
        };
        let stream = Passing::start(call, body, first, limits, end, place);
        let mut response = (status, headers, Body::from_stream(stream)).into_response();
        response
            .headers_mut()
            .insert("x-accel-buffering", HeaderValue::from_static("no"));
        Ok(response)
    }
}

/// An answer that is not a stream: read whole, recorded, and passed on as it was.
async fn whole<P: Ports>(
    mut call: Forwarded<P>,
    status: StatusCode,
    headers: HeaderMap,
    body: ForwardBody,
    until: Deadline,
) -> Result<Response, Refusal> {
    let read = match timeout_at(until, collect(body, MAX_ANSWER_BYTES)).await {
        Ok(read) => read,
        Err(_) => return Err(timed_out(call).await),
    };
    let (bytes, ended) = read;
    call.answered = Some(u64::try_from(bytes.len()).unwrap_or(0) / 4);
    call.usage = usage_of(&bytes);
    call.settle().await;
    if !ended {
        call.log(Outcome::Failed, StatusCode::BAD_GATEWAY.as_u16());
        return Err(Refusal::Upstream(StatusCode::BAD_GATEWAY));
    }
    call.log(Outcome::Finished, status.as_u16());
    Ok((status, headers, bytes).into_response())
}

/// At most `max` bytes of `body`, and whether that is all of it.
async fn collect(mut body: ForwardBody, max: usize) -> (Vec<u8>, bool) {
    let mut bytes = Vec::new();
    while let Some(chunk) = body.next().await {
        let Ok(chunk) = chunk else {
            return (bytes, false);
        };
        let room = max - bytes.len();
        if chunk.len() > room {
            bytes.extend_from_slice(&chunk[..room]);
            return (bytes, false);
        }
        bytes.extend_from_slice(&chunk);
    }
    (bytes, true)
}

async fn timed_out<P: Ports>(mut call: Forwarded<P>) -> Refusal {
    call.cut = true;
    call.settle().await;
    call.log(Outcome::TimedOut, StatusCode::GATEWAY_TIMEOUT.as_u16());
    Refusal::UpstreamTimeout
}

/// What the agent is told of a refusing status: the endpoint's own words when they are about the
/// request, and only our own when they may be about the orchestrator, its credential or its failure.
async fn refused(
    status: StatusCode,
    answer: ForwardAnswer,
    until: Deadline,
) -> Result<Response, Refusal> {
    match status.as_u16() {
        400 | 404 | 409 | 413 | 422 | 429 => {
            let headers = passed_on(&answer);
            let (bytes, _) = timeout_at(until, collect(answer.body, MAX_REFUSAL_BYTES))
                .await
                .unwrap_or_default();
            Ok((status, headers, bytes).into_response())
        }
        401 | 403 => Err(Refusal::UpstreamAuth),
        400..=599 => Err(Refusal::Upstream(status)),
        _ => Err(Refusal::Upstream(StatusCode::BAD_GATEWAY)),
    }
}

fn refusal_of(error: &ForwardError) -> Refusal {
    match error {
        ForwardError::NotSigned => Refusal::PromptNotSigned,
        ForwardError::CannotSign => Refusal::Unavailable,
        ForwardError::NotConfigured
        | ForwardError::Redirected
        | ForwardError::Broken { .. }
        | ForwardError::Unreachable { .. } => Refusal::Upstream(StatusCode::BAD_GATEWAY),
    }
}

/// The two headers of an answer the agent gets, and `no-store`.
fn passed_on(answer: &ForwardAnswer) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    let content_type = answer
        .content_type
        .as_deref()
        .and_then(|t| HeaderValue::from_str(t).ok())
        .unwrap_or_else(|| HeaderValue::from_static("application/json"));
    headers.insert(header::CONTENT_TYPE, content_type);
    if let Some(wait) = answer.retry_after {
        headers.insert(header::RETRY_AFTER, wait.as_secs().into());
    }
    headers
}
