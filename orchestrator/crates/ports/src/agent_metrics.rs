//! What the orchestrator measures of its calls to agents (ADR 0127, decision 2): `orch_agent_call_duration_seconds{agent}`, the time an
//! agent takes, kept apart; `orch_hop_added_seconds{phase="event"}`, the time the orchestrator itself holds each event of a stream before it
//! asks for the next one; and `orch_agent_streams_open`, the agent streams in flight.
//!
//! [`MeteredAgentClient`] wraps any [`AgentClient`] and changes nothing it answers. A stream is timed from the side of its consumer: the time
//! spent waiting inside the agent's stream is the agent's (added to its call), the time between handing an event out and being asked for the
//! next is the orchestrator's (`hop`), so **`orch_hop_added_seconds` never contains the agent's time**. The series are process-wide, like a
//! default registry: the orchestrator has one agent client, and `/metrics` renders them.
//!
//! The label of an agent is its configured id, so cardinality is the number of configured agents. Counters are atomics.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::Instant;

use futures::Stream;
use jiff::Timestamp;

use crate::{
    AgentCardInfo, AgentClient, AgentEndpoint, AgentError, AgentStream, PersonStamp, SendRequest,
    TaskHandle, TaskSnapshot,
};

/// The upper bounds of the buckets, seconds: from 1 ms (the hop) to 5 minutes (a long agent call).
const BOUNDS: [f64; 14] = [
    0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 10.0, 30.0, 120.0, 300.0,
];

#[derive(Default)]
struct Histogram {
    buckets: [AtomicU64; BOUNDS.len() + 1],
    sum_micros: AtomicU64,
    count: AtomicU64,
}

impl Histogram {
    fn observe(&self, seconds: f64) {
        let slot = BOUNDS
            .iter()
            .position(|bound| seconds <= *bound)
            .unwrap_or(BOUNDS.len());
        self.buckets[slot].fetch_add(1, Ordering::Relaxed);
        let micros = (seconds.max(0.0) * 1_000_000.0).round();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        self.sum_micros.fetch_add(micros as u64, Ordering::Relaxed);
        self.count.fetch_add(1, Ordering::Relaxed);
    }

    /// The lines of this histogram of `name`, under the label set `labels` (`agent="x"`).
    fn render(&self, out: &mut String, name: &str, labels: &str) {
        let count = self.count.load(Ordering::Relaxed);
        if count == 0 {
            return;
        }
        let mut cumulative = 0u64;
        for (i, bound) in BOUNDS.iter().enumerate() {
            cumulative += self.buckets[i].load(Ordering::Relaxed);
            out.push_str(&format!(
                "{name}_bucket{{{labels},le=\"{bound}\"}} {cumulative}\n"
            ));
        }
        #[allow(clippy::cast_precision_loss)]
        let sum = self.sum_micros.load(Ordering::Relaxed) as f64 / 1_000_000.0;
        out.push_str(&format!(
            "{name}_bucket{{{labels},le=\"+Inf\"}} {count}\n{name}_sum{{{labels}}} {sum}\n{name}_count{{{labels}}} {count}\n"
        ));
    }
}

/// The series of the calls to agents.
#[derive(Default)]
pub struct AgentMetrics {
    calls: orch_cell::Cell<BTreeMap<String, Arc<Histogram>>>,
    hop_first_byte: Histogram,
    hop_event: Histogram,
    streams_open: AtomicI64,
    lagged: AtomicU64,
}

/// The process's series.
static GLOBAL: orch_cell::OnceCell<AgentMetrics> = orch_cell::OnceCell::const_new();

/// A label value that cannot break the exposition text.
fn label(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c == '"' || c == '\\' || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect()
}

impl AgentMetrics {
    /// The process's series, which [`MeteredAgentClient`] writes and `/metrics` renders.
    #[must_use]
    pub fn global() -> &'static AgentMetrics {
        orch_cell::get_or_init(&GLOBAL, AgentMetrics::default)
    }

    fn call(&self, agent: &str) -> Arc<Histogram> {
        self.calls
            .with(|calls| Arc::clone(calls.entry(label(agent)).or_default()))
    }

    /// Record one call of `agent` that took the agent `seconds`.
    pub fn observe_call(&self, agent: &str, seconds: f64) {
        self.call(agent).observe(seconds);
    }

    /// Record the time the orchestrator took before it called the agent: from the request's row being made to the call going out.
    pub fn observe_hop_first_byte(&self, seconds: f64) {
        self.hop_first_byte.observe(seconds);
    }

    /// Record the time the orchestrator held one event of a stream.
    pub fn observe_hop_event(&self, seconds: f64) {
        self.hop_event.observe(seconds);
    }

    /// Count `skipped` events a subscriber of the wakeup channel lost because it fell behind the broadcast (its queue was full): the
    /// stream resynchronises from the store, so nothing is lost for the person, but a queue that overflows is a stream that is too slow.
    pub fn note_lagged(&self, skipped: u64) {
        self.lagged.fetch_add(skipped, Ordering::Relaxed);
    }

    /// The agent streams in flight.
    pub fn streams_open(&self) -> i64 {
        self.streams_open.load(Ordering::Relaxed)
    }

    /// The exposition text.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::from(
            "# HELP orch_agent_call_duration_seconds How long an agent takes: its calls and the waits for its events, never the orchestrator's own time.\n\
             # TYPE orch_agent_call_duration_seconds histogram\n",
        );
        self.calls.read(|calls| {
            for (agent, histogram) in calls {
                histogram.render(
                    &mut out,
                    "orch_agent_call_duration_seconds",
                    &format!("agent=\"{agent}\""),
                );
            }
        });
        out.push_str(
            "# HELP orch_hop_added_seconds The orchestrator's own time: how long it holds an event of an agent's stream before it asks for the next.\n\
             # TYPE orch_hop_added_seconds histogram\n",
        );
        self.hop_first_byte
            .render(&mut out, "orch_hop_added_seconds", "phase=\"first_byte\"");
        self.hop_event
            .render(&mut out, "orch_hop_added_seconds", "phase=\"event\"");
        out.push_str(&format!(
            "# HELP orch_stream_lagged_events_total Wakeup events a stream's queue overflowed and dropped (the stream resynchronises from the store).\n\
             # TYPE orch_stream_lagged_events_total counter\n\
             orch_stream_lagged_events_total {}\n",
            self.lagged.load(Ordering::Relaxed)
        ));
        out.push_str(&format!(
            "# HELP orch_agent_streams_open Streams from agents in flight in this process.\n\
             # TYPE orch_agent_streams_open gauge\n\
             orch_agent_streams_open {}\n",
            self.streams_open()
        ));
        out
    }
}

/// An [`AgentClient`] that counts what it carries and answers as the client it wraps.
#[derive(Debug, Clone)]
pub struct MeteredAgentClient<C> {
    inner: C,
}

impl<C> MeteredAgentClient<C> {
    /// `inner`, measured into [`AgentMetrics::global`].
    pub fn new(inner: C) -> Self {
        Self { inner }
    }
}

impl<C: AgentClient> MeteredAgentClient<C> {
    async fn timed(
        agent: String,
        opened: impl Future<Output = Result<AgentStream, AgentError>>,
    ) -> Result<AgentStream, AgentError> {
        let started = Instant::now();
        let stream = opened.await?;
        Ok(Box::pin(MeteredStream::start(
            agent,
            stream,
            started.elapsed().as_secs_f64(),
        )))
    }
}

/// A stream whose waits for the agent and whose holds by the consumer are told apart.
struct MeteredStream {
    agent: String,
    inner: AgentStream,
    /// The agent's time so far: the opening, and every wait inside `inner`.
    agent_seconds: f64,
    /// When the last event was handed out; `None` before the first and after the end.
    handed_out: Option<Instant>,
    /// When the wait for the next event began.
    waiting_since: Option<Instant>,
}

impl MeteredStream {
    fn start(agent: String, inner: AgentStream, opening_seconds: f64) -> Self {
        AgentMetrics::global()
            .streams_open
            .fetch_add(1, Ordering::Relaxed);
        Self {
            agent,
            inner,
            agent_seconds: opening_seconds,
            handed_out: None,
            waiting_since: None,
        }
    }
}

impl Stream for MeteredStream {
    type Item = <AgentStream as Stream>::Item;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        let now = Instant::now();
        if let Some(handed) = this.handed_out.take() {
            // The consumer asks again: what passed since the last event went out is the orchestrator's.
            AgentMetrics::global().observe_hop_event(now.duration_since(handed).as_secs_f64());
        }
        let since = *this.waiting_since.get_or_insert(now);
        match this.inner.as_mut().poll_next(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(item) => {
                let now = Instant::now();
                this.agent_seconds += now.duration_since(since).as_secs_f64();
                this.waiting_since = None;
                if item.is_some() {
                    this.handed_out = Some(now);
                }
                Poll::Ready(item)
            }
        }
    }
}

impl Drop for MeteredStream {
    fn drop(&mut self) {
        let metrics = AgentMetrics::global();
        metrics.streams_open.fetch_sub(1, Ordering::Relaxed);
        metrics.observe_call(&self.agent, self.agent_seconds);
    }
}

impl<C: AgentClient> AgentClient for MeteredAgentClient<C> {
    fn read_card(
        &self,
        ep: &AgentEndpoint,
    ) -> impl Future<Output = Result<AgentCardInfo, AgentError>> + Send {
        self.inner.read_card(ep)
    }

    fn send_stream(
        &self,
        req: SendRequest,
    ) -> impl Future<Output = Result<AgentStream, AgentError>> + Send {
        let agent = req.endpoint.id.as_str().to_owned();
        Self::timed(agent, self.inner.send_stream(req))
    }

    fn resubscribe(
        &self,
        task: &TaskHandle,
    ) -> impl Future<Output = Result<AgentStream, AgentError>> + Send {
        let agent = task.endpoint.id.as_str().to_owned();
        Self::timed(agent, self.inner.resubscribe(task))
    }

    fn get_task(
        &self,
        task: &TaskHandle,
    ) -> impl Future<Output = Result<TaskSnapshot, AgentError>> + Send {
        let agent = task.endpoint.id.as_str().to_owned();
        let call = self.inner.get_task(task);
        async move {
            let started = Instant::now();
            let answer = call.await;
            AgentMetrics::global().observe_call(&agent, started.elapsed().as_secs_f64());
            answer
        }
    }

    fn cancel(
        &self,
        task: &TaskHandle,
    ) -> impl Future<Output = Result<TaskSnapshot, AgentError>> + Send {
        let agent = task.endpoint.id.as_str().to_owned();
        let call = self.inner.cancel(task);
        async move {
            let started = Instant::now();
            let answer = call.await;
            AgentMetrics::global().observe_call(&agent, started.elapsed().as_secs_f64());
            answer
        }
    }

    fn find_task_by_message(
        &self,
        ep: &AgentEndpoint,
        person: Option<&PersonStamp>,
        context_id: Option<&str>,
        message_id: &str,
    ) -> impl Future<Output = Result<Option<String>, AgentError>> + Send {
        self.inner
            .find_task_by_message(ep, person, context_id, message_id)
    }

    fn forget_project(
        &self,
        ep: &AgentEndpoint,
        person: &PersonStamp,
        grant: &orch_core::IdentityGrant,
    ) -> impl Future<Output = Result<Option<u64>, AgentError>> + Send {
        self.inner.forget_project(ep, person, grant)
    }

    fn lesson_call(
        &self,
        ep: &AgentEndpoint,
        person: &PersonStamp,
        grant: &orch_core::IdentityGrant,
        call: crate::LessonCall,
    ) -> impl Future<Output = Result<Option<crate::LessonAnswer>, AgentError>> + Send {
        self.inner.lesson_call(ep, person, grant, call)
    }

    fn schedule_call(
        &self,
        ep: &AgentEndpoint,
        call: crate::ScheduleCall,
    ) -> impl Future<Output = Result<crate::ScheduleAnswer, crate::AgentScheduleError>> + Send {
        self.inner.schedule_call(ep, call)
    }

    fn scheduled_firings(
        &self,
        ep: &AgentEndpoint,
        since: Timestamp,
    ) -> impl Future<Output = Result<Vec<crate::ScheduledFiring>, crate::AgentScheduleError>> + Send
    {
        self.inner.scheduled_firings(ep, since)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::time::Duration;

    use futures::StreamExt;

    use super::*;
    use crate::AgentEnvelope;

    fn envelope() -> AgentEnvelope {
        AgentEnvelope {
            task_id: "t".into(),
            context_id: "c".into(),
            task_state: None,
            revision: None,
            key: crate::IdemKey::Turn("k".into()),
            update: None,
            live: None,
        }
    }

    /// The agent's time and the orchestrator's are kept apart: an agent that takes 60 ms an event and a consumer that holds each event
    /// 30 ms record 60 ms to the agent's call and 30 ms to the hop, never the one in the other.
    #[tokio::test]
    async fn the_hop_excludes_the_agents_time_and_the_call_excludes_the_orchestrators() {
        let agent = "the-timed-agent";
        let inner: AgentStream = futures::stream::unfold(0u8, |n| async move {
            if n == 3 {
                return None;
            }
            tokio::time::sleep(Duration::from_millis(60)).await;
            Some((Ok(envelope()), n + 1))
        })
        .boxed();
        let before = AgentMetrics::global()
            .hop_event
            .count
            .load(Ordering::Relaxed);
        let open = AgentMetrics::global().streams_open();
        let mut stream = Box::pin(MeteredStream::start(agent.to_owned(), inner, 0.0));
        assert_eq!(AgentMetrics::global().streams_open(), open + 1);
        while stream.next().await.is_some() {
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        drop(stream);
        assert_eq!(AgentMetrics::global().streams_open(), open);

        let metrics = AgentMetrics::global();
        let call = metrics.call(agent);
        let call_seconds = call.sum_micros.load(Ordering::Relaxed) as f64 / 1e6;
        assert_eq!(call.count.load(Ordering::Relaxed), 1);
        // three waits of 60 ms (a fourth, the end, is instant): the agent's, and none of the 90 ms the consumer held
        assert!((0.17..0.26).contains(&call_seconds), "{call_seconds}");
        // two events were held then asked past (the third is held when the end is asked for): three holds of 30 ms
        let held = metrics.hop_event.count.load(Ordering::Relaxed) - before;
        assert_eq!(held, 3);
        let text = metrics.render();
        assert!(
            text.contains("orch_agent_call_duration_seconds_count{agent=\"the-timed-agent\"} 1"),
            "{text}"
        );
        assert!(
            text.contains("orch_hop_added_seconds_bucket{phase=\"event\""),
            "{text}"
        );
    }

    #[test]
    fn a_label_cannot_break_the_text() {
        assert_eq!(label("a\"b\\c\nd"), "a_b_c_d");
    }
}
