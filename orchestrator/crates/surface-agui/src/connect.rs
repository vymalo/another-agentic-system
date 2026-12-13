//! `GET /agui/threads/{threadId}/connect`: the thread's AG-UI events for a viewer, replayed from
//! the start or from a cursor, then followed live across runs.
//!
//! The stream is [`orch_agui_projection::Connect`] driven by the log: the handler reads the
//! thread's events from the first through [`App::event_stream`] (a log read that then follows
//! new events by wakeup, or by polling where there is none), and [`Connect`] folds them, drops
//! what the client holds already, and says when a `?mode=run` stream is over. Nothing about the
//! stream lives in the process: a client whose replica dies reconnects to any other with
//! `Last-Event-ID` and gets the rest of what the log says. Closing the connection never cancels a
//! run.
//!
//! Every refusal is an RFC 9457 problem and comes before the first stream byte: 404 for a thread
//! that does not exist for the caller (missing, malformed id, or someone else's, all the same
//! answer, whatever the caller's roles: ADR 0039), 403 for roles that hold no `thread.read`, 400 for a cursor or `mode` that is not understood, 406 for an `Accept` that excludes
//! `text/event-stream`.

use std::collections::VecDeque;

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use futures::stream::BoxStream;
use futures::{Stream, StreamExt};
use orch_agui_projection::{Connect, FileRoute, Follow, Frame, LiveOverlay};
use orch_api::sse::{
    MAX_STREAM, bounded, hold, shared_stream_headers, stream_budget, stream_headers,
};
use orch_api::{ApiError, ApiQuery, Problem, PublicAccess, parse_thread_id, too_many_streams};
use orch_app::{FeedItem, SharedRead};
use orch_ports::{Clock, DeviceId, Ports, Principal};
use serde::Deserialize;

use crate::State as SurfaceState;
use crate::refuse::{Format, stream_format};
use crate::run::meta_of;
use crate::stream::{Out, respond};

/// The query of the connect route.
#[derive(Debug, Deserialize)]
pub(crate) struct ConnectQuery {
    mode: Option<Mode>,
}

/// `?mode=`: the only value besides the default (stay open) is `run`.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Run,
}

/// `Last-Event-ID` as the cursor: a non-negative integer (the `seq` of a resume point), absent or
/// empty for "from the start".
fn cursor_of(headers: &HeaderMap) -> Result<i64, Problem> {
    let Some(raw) = headers.get("last-event-id") else {
        return Ok(0);
    };
    let text = raw
        .to_str()
        .map_err(|_| Problem::bad_request("Last-Event-ID is not text"))?
        .trim();
    if text.is_empty() {
        return Ok(0);
    }
    text.parse::<i64>().ok().filter(|n| *n >= 0).ok_or_else(|| {
        Problem::bad_request("Last-Event-ID must be a non-negative integer (the id: of a frame)")
    })
}

/// The header that names the caller's device (`docs/api/notifications-v1.md`, *Presence*): while the
/// stream is open, that device gets no push for the thread.
const DEVICE_HEADER: &str = "x-vymalo-device";

/// The device `X-Vymalo-Device` names: a UUID. An absent header, one that is not text and one that is not
/// a UUID are no device, and the stream is opened as it would be without. Whether the device is the
/// caller's is the store's to say ([`App::keep_present`](orch_app::App::keep_present)); a device that is
/// not is ignored, never refused, so that the header cannot tell a person whose devices exist.
fn device_of(headers: &HeaderMap) -> Option<DeviceId> {
    let text = headers.get(DEVICE_HEADER)?.to_str().ok()?.trim();
    // a device id is a UUID, as a thread id is: the one parser reads both
    parse_thread_id(text).ok().map(|id| DeviceId(id.0))
}

pub(crate) async fn connect<P: Ports>(
    State(state): State<SurfaceState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    ApiQuery(query): ApiQuery<ConnectQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let format = stream_format(&headers)?;
    let cursor = cursor_of(&headers)?;
    let follow = match query.mode {
        Some(Mode::Run) => Follow::ThroughRun,
        None => Follow::Forever,
    };
    // 404 is decided here, before any stream byte is sent.
    let thread = parse_thread_id(&id)?;
    let record = state.app.get_thread(&principal, thread).await?;
    let connect = Connect::new(meta_of(&record), cursor, record.last_seq, follow)
        .with_route_prefix(std::sync::Arc::clone(&state.intake.route_prefix));
    // From the first event, always: the fold up to the cursor is silent, and is what makes the
    // preamble the same on every replica. `head` is `record.last_seq`; what arrives after it is
    // live.
    // The log, and the live text of the thread's replies mixed in (ADR 0027).
    let live = state.app.thread_feed(&principal, thread, 0).await?;
    tracing::debug!(
        %thread,
        cursor = connect.cursor(),
        head = record.last_seq,
        ?follow,
        "a viewer connected"
    );
    // The stream lasts as long as the shortest of the token it was opened with (ADR 0033), an hour,
    // and the deployment's lifetime (ADR 0082): the client reconnects with `Last-Event-ID` and a
    // fresh token, and is shown what it missed.
    let budget = stream_budget(&principal, state.app.ports().clock().now(), state.lifetime);
    // The stream holds the device's presence while it is open, and ends it when it is dropped.
    let presence = match device_of(&headers) {
        Some(device) => state.app.keep_present(&principal, thread, device).await,
        None => None,
    };
    let frames = hold(
        bounded(frames(connect, live), budget),
        (presence, state.app.open_subscriber()),
    );
    let response = respond(format, frames, state.keepalive);
    Ok((stream_headers(), response).into_response())
}

/// `GET /agui/shared/{token}/connect`: the shared thread's AG-UI events for a **signed-in reader**
/// (ADR 0040, section 8): the connect stream over the reader projection, read-only, replayed from the
/// start or a cursor and then followed. It ends when the link is taken down, replaced or narrowed
/// below `internal`, at the person's token expiry, and at the deployment's lifetime (ADR 0082), at
/// most an hour. 404 for every link that does not work; 403 for roles that hold no `thread.read`.
pub(crate) async fn connect_shared<P: Ports>(
    State(state): State<SurfaceState<P>>,
    Extension(principal): Extension<Principal>,
    Path(token): Path<String>,
    ApiQuery(query): ApiQuery<ConnectQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let format = stream_format(&headers)?;
    let cursor = cursor_of(&headers)?;
    let read = state.app.open_shared(&principal, &token).await?;
    let budget = stream_budget(&principal, state.app.ports().clock().now(), state.lifetime);
    let files = FileRoute::shared(&token);
    shared_response(&state, &read, &query, (format, cursor), budget, None, files)
}

/// `GET /agui/public/shared/{token}/connect`: the same for **anybody** (outside the identity layer),
/// only for a thread served as `public`, with the public projection. It holds one of the link's
/// stream permits for as long as it is open (429 when the link, or all links together, have theirs),
/// and ends at the deployment's lifetime like any stream (ADR 0082; an hour at most): there is no
/// credential to bound it by, and the reader reopens with its last `id:`.
pub(crate) async fn connect_public<P: Ports>(
    State(state): State<SurfaceState<P>>,
    Extension(access): Extension<PublicAccess>,
    Path(token): Path<String>,
    ApiQuery(query): ApiQuery<ConnectQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let format = stream_format(&headers)?;
    let cursor = cursor_of(&headers)?;
    let read = state.app.open_public(&token).await?;
    // After the link is known to work: a token that does not takes no room from a link that does.
    let permit = match access.stream_permit() {
        Ok(permit) => permit,
        Err(limited) => return Ok(too_many_streams(limited)),
    };
    let files = FileRoute::public(&token);
    shared_response(
        &state,
        &read,
        &query,
        (format, cursor),
        state.lifetime.min(MAX_STREAM),
        Some(permit),
        files,
    )
}

/// The stream of a shared thread: [`Connect`] over [`App::shared_feed`](orch_app::App::shared_feed).
/// `files` is the route the reader fetches the thread's kept files by: the link's own, since the
/// owner's is a 404 for somebody who has the link and not the thread.
fn shared_response<P: Ports>(
    state: &SurfaceState<P>,
    read: &SharedRead,
    query: &ConnectQuery,
    (format, cursor): (Format, i64),
    budget: std::time::Duration,
    permit: Option<orch_api::StreamPermit>,
    files: FileRoute,
) -> Result<Response, ApiError> {
    let follow = match query.mode {
        Some(Mode::Run) => Follow::ThroughRun,
        None => Follow::Forever,
    };
    let record = read.thread();
    let connect = Connect::new(meta_of(record), cursor, record.last_seq, follow)
        .with_file_route(files)
        .with_route_prefix(std::sync::Arc::clone(&state.intake.route_prefix));
    let live = state.app.shared_feed(read, 0);
    tracing::debug!(
        thread = %record.id,
        cursor = connect.cursor(),
        head = record.last_seq,
        "a reader of a shared thread connected"
    );
    let frames = hold(
        bounded(frames(connect, live), budget),
        (permit, state.app.open_subscriber()),
    );
    let response = respond(format, frames, state.keepalive);
    Ok((shared_stream_headers(), response).into_response())
}

/// The SSE messages of a connect stream. It ends when [`Connect::finished`] says so, or when
/// `live` does (the process is shutting down): the client then holds a truncated stream and
/// reconnects with the last `id:` it saw.
///
/// The words of a reply that is still being written (ADR 0027) are frames of the connection's own
/// [`LiveOverlay`], beside the fold of the log: never a resume point, merged by message id with the
/// log's final message. A new connection has an empty overlay, which is why it is told the text so
/// far by the sender's refresh.
///
/// When the log has reached a head that no frame's `id:` names (it ends in events that have no
/// frame, such as `thread_shared`), the stream says it with an `id:` alone, once the frames of
/// that event are written ([`Connect::head_marker`]): a viewer that waits for its `id:` to reach
/// the thread's `lastSeq` would otherwise wait for ever.
fn frames(connect: Connect, live: BoxStream<'static, FeedItem>) -> impl Stream<Item = Out> + Send {
    struct St {
        connect: Connect,
        overlay: LiveOverlay,
        live: BoxStream<'static, FeedItem>,
        pending: VecDeque<Frame>,
        /// The `seq` the log has been read to, to be written as an `id:` alone once `pending` is
        /// empty: it comes after the frames of the event it names.
        head: Option<i64>,
    }
    let st = St {
        connect,
        overlay: LiveOverlay::new(),
        live,
        pending: VecDeque::new(),
        head: None,
    };
    futures::stream::unfold(st, |mut st| async move {
        loop {
            if let Some(frame) = st.pending.pop_front() {
                return Some((Out::Frame(frame), st));
            }
            if let Some(seq) = st.head.take() {
                return Some((Out::Head(seq), st));
            }
            if st.connect.finished() {
                tracing::debug!("a ?mode=run connect stream is over");
                return None;
            }
            let Some(item) = st.live.next().await else {
                tracing::debug!(
                    "the event stream ended (shutdown): the viewer reconnects with its cursor"
                );
                return None;
            };
            match item {
                FeedItem::Event(event) => {
                    let said = st.connect.feed(&event);
                    let said = st.overlay.logged(st.connect.projector(), said);
                    st.pending.extend(said);
                    st.head = st.connect.head_marker();
                }
                // Before the replay is over the pieces would be attributed to an old invocation.
                FeedItem::Live(piece) if st.connect.caught_up() => {
                    let said = st.overlay.live(st.connect.projector(), &piece);
                    st.pending.extend(said);
                }
                FeedItem::Live(_) => {}
            }
        }
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use axum::http::{HeaderMap, HeaderValue};

    use super::device_of;

    fn headers(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("X-Vymalo-Device", HeaderValue::from_str(value).unwrap());
        headers
    }

    #[test]
    fn the_header_names_a_device_by_its_uuid_and_nothing_else_is_a_device() {
        let id = "0190f2a4-7b3c-7000-8000-00000000d0d0";
        assert_eq!(
            device_of(&headers(id)).map(|d| d.to_string()).as_deref(),
            Some(id)
        );
        assert_eq!(
            device_of(&headers(&format!("  {id} ")))
                .map(|d| d.to_string())
                .as_deref(),
            Some(id),
            "surrounding spaces are not part of the id"
        );
        assert!(
            device_of(&HeaderMap::new()).is_none(),
            "no header, no device"
        );
        for bad in [
            "",
            "   ",
            "laptop",
            "0190f2a4",
            "0190f2a4-7b3c-7000-8000-00000000d0dz",
        ] {
            assert!(
                device_of(&headers(bad)).is_none(),
                "`{bad}` is no device id"
            );
        }
    }
}
