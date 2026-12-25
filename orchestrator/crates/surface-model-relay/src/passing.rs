//! A stream on its way to the agent.
//!
//! It is read by a task of its own and not by the agent's connection: an agent that stops reading, or
//! hangs up, neither holds the call past its time nor keeps its cost off the record.

use std::convert::Infallible;
use std::time::Duration;

use axum::http::StatusCode;
use bytes::Bytes;
use futures::{Stream, StreamExt as _};
use orch_core::report;
use orch_ports::{ForwardBody, Ports};
use tokio::sync::mpsc;
use tokio::time::{
    Instant as Deadline, Interval, MissedTickBehavior, interval_at, sleep_until, timeout_at,
};

use crate::Timeouts;
use crate::error::Refusal;
use crate::meter::StreamMeter;
use crate::record::{Forwarded, Outcome};
use crate::relay::Place;

/// How many chunks wait for an agent that reads slowly.
const WAITING_CHUNKS: usize = 8;
/// How long the endpoint is still read, after the agent hung up or its job ended, for the usage it
/// says at its end.
const LAST_WORDS: Duration = Duration::from_secs(5);

/// Why a stream ends before the endpoint is done.
enum Cut {
    /// The agent hung up.
    Gone,
    /// The job is over.
    TaskOver,
    /// The endpoint or the agent took too long.
    Late,
    /// The connection to the endpoint broke.
    Broken,
}

pub(crate) struct Passing<P: Ports> {
    call: Forwarded<P>,
    body: ForwardBody,
    meter: StreamMeter,
    agent: mpsc::Sender<Bytes>,
    check: Interval,
    idle: Duration,
    end: Deadline,
    _place: Place,
}

impl<P: Ports> Passing<P> {
    /// Starts to pass `body`, whose first chunk is `first`, on: what the agent reads.
    pub(crate) fn start(
        call: Forwarded<P>,
        body: ForwardBody,
        first: Bytes,
        times: Timeouts,
        end: Deadline,
        place: Place,
    ) -> impl Stream<Item = Result<Bytes, Infallible>> + use<P> {
        let (agent, chunks) = mpsc::channel(WAITING_CHUNKS);
        let mut check = interval_at(Deadline::now() + times.check, times.check);
        check.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let passing = Passing {
            call,
            body,
            meter: StreamMeter::default(),
            agent,
            check,
            idle: times.idle,
            end,
            _place: place,
        };
        tokio::spawn(passing.run(first));
        futures::stream::unfold(chunks, |mut chunks| async move {
            chunks.recv().await.map(|chunk| (Ok(chunk), chunks))
        })
    }

    async fn run(mut self, first: Bytes) {
        let (outcome, refusal) = match self.pass(first).await {
            Ok(()) => {
                self.call.settle().await;
                self.call.log(Outcome::Finished, 200);
                return;
            }
            Err(Cut::Gone) => (Outcome::Cancelled, None),
            Err(Cut::TaskOver) => (Outcome::Cancelled, Some(Refusal::TaskOver)),
            Err(Cut::Late) => (Outcome::TimedOut, Some(Refusal::UpstreamTimeout)),
            Err(Cut::Broken) => (
                Outcome::Failed,
                Some(Refusal::Upstream(StatusCode::BAD_GATEWAY)),
            ),
        };
        if let Some(refusal) = refusal {
            // an event of its own whatever line was cut, and never `[DONE]`; an agent that reads
            // nothing has no use for it
            let event = format!("\n\ndata: {}\n\n", refusal.body());
            drop(self.agent.try_send(Bytes::from(event)));
        }
        if outcome == Outcome::Cancelled {
            self.last_words().await;
        }
        self.call.cut = outcome != Outcome::Failed;
        self.call.settle().await;
        self.call.log(outcome, 200);
    }

    /// The chunks as they come, each read by the meter before it is passed on.
    async fn pass(&mut self, first: Bytes) -> Result<(), Cut> {
        let mut chunk = first;
        loop {
            self.read(&chunk);
            // The agent may make its next call as soon as it reads this: the budget knows this one by
            // then.
            if self.meter.done {
                self.call.settle().await;
            }
            let (agent, end) = (self.agent.clone(), self.end);
            self.within(end, agent.send(chunk))
                .await?
                .map_err(|_| Cut::Gone)?;
            let until = (Deadline::now() + self.idle).min(self.end);
            chunk = match self.next(until).await? {
                Some(chunk) => chunk,
                None => return Ok(()),
            };
        }
    }

    fn read(&mut self, chunk: &[u8]) {
        self.meter.push(chunk);
        self.call.usage = self.meter.usage;
        self.call.answered = Some(self.meter.events);
    }

    async fn next(&mut self, until: Deadline) -> Result<Option<Bytes>, Cut> {
        let mut body = std::mem::replace(&mut self.body, futures::stream::empty().boxed());
        let next = self.within(until, body.next()).await;
        self.body = body;
        match next? {
            None => Ok(None),
            Some(Ok(chunk)) => Ok(Some(chunk)),
            Some(Err(_)) => Err(Cut::Broken),
        }
    }

    /// `work`, given up when `until` comes, the agent hangs up or its job ends.
    async fn within<T>(
        &mut self,
        until: Deadline,
        work: impl Future<Output = T>,
    ) -> Result<T, Cut> {
        tokio::pin!(work);
        loop {
            tokio::select! {
                biased;
                () = self.agent.closed() => return Err(Cut::Gone),
                () = sleep_until(until) => return Err(Cut::Late),
                _ = self.check.tick() => {
                    if !works(&self.call).await {
                        return Err(Cut::TaskOver);
                    }
                }
                done = &mut work => return Ok(done),
            }
        }
    }

    /// Reads on, for a moment and for nobody, until the endpoint says what the call cost.
    async fn last_words(&mut self) {
        let until = (Deadline::now() + LAST_WORDS).min(self.end);
        while self.meter.usage.is_none()
            && let Ok(Some(Ok(chunk))) = timeout_at(until, self.body.next()).await
        {
            self.read(&chunk);
        }
    }
}

/// Whether the caller still works on its job. A store that cannot answer is asked again at the next
/// check: the call was allowed when it began, and has an end of its own.
async fn works<P: Ports>(call: &Forwarded<P>) -> bool {
    let claims = &call.claims;
    call.app
        .relay_works(claims.thread, claims.job, &claims.agent, claims.caller)
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(thread = %claims.thread, call = %call.id, error = %report(&error), "whether a job still runs could not be read");
            true
        })
}
