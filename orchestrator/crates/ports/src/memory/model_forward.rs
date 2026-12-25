//! A scripted model server behind the relay: answers what a test says, and remembers what it got.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use futures::StreamExt as _;
use orch_cell::Cell;
use tokio::sync::Notify;

use crate::{ForwardAnswer, ForwardError, ForwardRequest, ModelForwarder};

/// What the scripted forwarder does with the next call.
#[derive(Debug, Clone)]
pub enum ForwardStep {
    /// Answers with this status, content type and body, chunk by chunk.
    Answer {
        /// The status.
        status: u16,
        /// The `Content-Type`.
        content_type: &'static str,
        /// The `Retry-After`.
        retry_after: Option<Duration>,
        /// The body's chunks, in order.
        chunks: Vec<Bytes>,
    },
    /// Answers 200 with these chunks as a stream of events, holding each after the first until
    /// [`ScriptedForwarder::release`].
    Held(Vec<Bytes>),
    /// Answers 200 with these chunks, and then the connection breaks.
    Broken(Vec<Bytes>),
    /// Answers 200 with these chunks, and then says nothing more and never ends.
    Stalled(Vec<Bytes>),
    /// Never answers.
    Hang,
    /// The endpoint is down.
    Unreachable,
    /// The endpoint redirects.
    Redirect,
}

impl ForwardStep {
    /// 200 and this JSON.
    pub fn json(body: &str) -> ForwardStep {
        ForwardStep::status(200, body)
    }

    /// `status` and this JSON.
    pub fn status(status: u16, body: &str) -> ForwardStep {
        ForwardStep::Answer {
            status,
            content_type: "application/json",
            retry_after: None,
            chunks: vec![Bytes::copy_from_slice(body.as_bytes())],
        }
    }
}

#[derive(Default)]
struct Inner {
    steps: VecDeque<ForwardStep>,
    calls: Vec<ForwardRequest>,
    open: usize,
}

/// The in-memory [`ModelForwarder`]. Clones share the script and the record. A call with no step
/// left finds the endpoint down.
#[derive(Clone)]
pub struct ScriptedForwarder {
    endpoint: String,
    inner: Arc<Cell<Inner>>,
    release: Arc<Notify>,
}

/// Counts the answer as open until its body is dropped.
struct Open(Arc<Cell<Inner>>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.with(|s| s.open -= 1);
    }
}

impl ScriptedForwarder {
    /// A forwarder that holds the one endpoint `endpoint`.
    pub fn new(endpoint: &str) -> ScriptedForwarder {
        ScriptedForwarder {
            endpoint: endpoint.to_owned(),
            inner: Arc::default(),
            release: Arc::default(),
        }
    }

    /// The next call gets `step`, after the ones already scripted.
    pub fn then(&self, step: ForwardStep) -> &Self {
        self.inner.with(|s| s.steps.push_back(step));
        self
    }

    /// Every call that was sent.
    pub fn calls(&self) -> Vec<ForwardRequest> {
        self.inner.with(|s| s.calls.clone())
    }

    /// How many answers are still being read: 0 once every body was read to its end or dropped.
    pub fn open(&self) -> usize {
        self.inner.with(|s| s.open)
    }

    /// Lets the next held chunk go.
    pub fn release(&self) {
        self.release.notify_one();
    }
}

impl ModelForwarder for ScriptedForwarder {
    async fn forward(&self, request: ForwardRequest) -> Result<ForwardAnswer, ForwardError> {
        if request.endpoint != self.endpoint {
            return Err(ForwardError::NotConfigured);
        }
        if request
            .signed_prompt
            .as_ref()
            .is_none_or(|p| p.binding.is_none())
        {
            return Err(ForwardError::NotSigned);
        }
        let step = self.inner.with(|s| {
            s.calls.push(request);
            s.steps.pop_front()
        });
        let broken = || ForwardError::Broken { source: None };
        const EVENTS: &str = "text/event-stream";
        let (status, content_type, retry_after, body) = match step {
            Some(ForwardStep::Answer {
                status,
                content_type,
                retry_after,
                chunks,
            }) => (
                status,
                content_type,
                retry_after,
                futures::stream::iter(chunks.into_iter().map(Ok)).boxed(),
            ),
            Some(ForwardStep::Held(chunks)) => {
                let release = Arc::clone(&self.release);
                let body = futures::stream::iter(chunks.into_iter().enumerate())
                    .then(move |(i, chunk)| {
                        let release = Arc::clone(&release);
                        async move {
                            if i > 0 {
                                release.notified().await;
                            }
                            Ok(chunk)
                        }
                    })
                    .boxed();
                (200, EVENTS, None, body)
            }
            Some(ForwardStep::Broken(chunks)) => {
                let body = futures::stream::iter(
                    chunks
                        .into_iter()
                        .map(Ok)
                        .chain(std::iter::once(Err(broken()))),
                )
                .boxed();
                (200, EVENTS, None, body)
            }
            Some(ForwardStep::Stalled(chunks)) => {
                let body = futures::stream::iter(chunks.into_iter().map(Ok))
                    .chain(futures::stream::pending())
                    .boxed();
                (200, EVENTS, None, body)
            }
            Some(ForwardStep::Hang) => return std::future::pending().await,
            Some(ForwardStep::Redirect) => return Err(ForwardError::Redirected),
            Some(ForwardStep::Unreachable) | None => {
                return Err(ForwardError::Unreachable {
                    detail: "could not connect to the model",
                    source: None,
                });
            }
        };
        self.inner.with(|s| s.open += 1);
        let open = Open(Arc::clone(&self.inner));
        Ok(ForwardAnswer {
            status,
            content_type: Some(content_type.to_owned()),
            retry_after,
            body: body
                .map(move |chunk| {
                    let _held = &open;
                    chunk
                })
                .boxed(),
        })
    }
}
