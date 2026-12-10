//! The schedule worker: the loop and the timing of firing the schedules that are due and of reading
//! the firings the agents kept. What a firing is (the claim, the message, the thread) stays in the
//! application, behind [`ScheduleFirer`]; this worker only decides when to ask. Stateless: the due
//! time is a column, so any number of replicas may run it and a restart loses nothing.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use orch_core::Timestamp;
use orch_ports::{Clock, Ports};
use tokio_util::sync::CancellationToken;

/// What the schedule worker needs of the application.
#[async_trait]
pub trait ScheduleFirer: Send + Sync + 'static {
    /// The ports the worker reads the time from.
    type Ports: Ports;

    /// The ports.
    fn ports(&self) -> &Self::Ports;

    /// Fires what is due at `now`, at most `limit` schedules. Returns how many it fired.
    async fn fire_due(&self, now: Timestamp, limit: u32) -> usize;

    /// Reads the firings the agents left as tasks since `since` (at most `rows` schedules) and
    /// tells each finished one to its schedule's thread. Returns how many it recorded.
    async fn import_firings(&self, since: Timestamp, rows: u32) -> usize;
}

/// The tunables of the schedule worker.
#[derive(Debug, Clone)]
pub struct ScheduleConfig {
    /// How long the worker waits between passes when nothing was due.
    pub poll_interval: Duration,
    /// Schedules fired in one pass.
    pub batch: u32,
    /// How often the worker reads the agents' firings (`source: "agent"`): each read is a card
    /// and a few pages of `ListTasks` per agent that keeps a schedule.
    pub agent_poll_interval: Duration,
    /// How far back a read looks for firings. A firing older than this, left unread because the
    /// orchestrator was down that long, is lost to the thread (the agent still ran it).
    pub agent_lookback: Duration,
    /// The most agent-kept schedules one read considers.
    pub agent_rows: u32,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        ScheduleConfig {
            poll_interval: Duration::from_secs(5),
            batch: 32,
            agent_poll_interval: Duration::from_secs(30),
            agent_lookback: Duration::from_secs(24 * 3600),
            agent_rows: 500,
        }
    }
}

/// Fires the due schedules, over and over, until it is told to stop. Stateless: the due time is a
/// column, so any number of replicas may run it and a restart loses nothing.
pub struct ScheduleWorker<A: ScheduleFirer> {
    app: Arc<A>,
    cfg: ScheduleConfig,
    /// When the agents' firings were last read by this process: a pacing of its own reads, never
    /// state (a replica that restarts reads at once, and a repeat is a no-op by its key).
    last_agent_read: tokio::sync::Mutex<Option<std::time::Instant>>,
}

impl<A: ScheduleFirer> ScheduleWorker<A> {
    /// A worker over `app`.
    pub fn new(app: Arc<A>, cfg: ScheduleConfig) -> Arc<Self> {
        Arc::new(ScheduleWorker {
            app,
            cfg,
            last_agent_read: tokio::sync::Mutex::new(None),
        })
    }

    /// One pass: fires what is due now. Returns how many it fired. Tests call it to step the worker.
    pub async fn tick(&self) -> usize {
        let now = self.app.ports().clock().now();
        let fired = self.app.fire_due(now, self.cfg.batch).await;
        let read_agents = {
            let mut last = self.last_agent_read.lock().await;
            let due = last.is_none_or(|at| at.elapsed() >= self.cfg.agent_poll_interval);
            if due {
                *last = Some(std::time::Instant::now());
            }
            due
        };
        if read_agents {
            let lookback = jiff::SignedDuration::try_from(self.cfg.agent_lookback)
                .unwrap_or(jiff::SignedDuration::from_hours(24));
            let since = now.checked_sub(lookback).unwrap_or(now);
            self.app.import_firings(since, self.cfg.agent_rows).await;
        }
        fired
    }

    /// Runs until `shutdown` is cancelled. A restart looks at once: what came due while the process
    /// was away fires once, late.
    pub async fn run(self: Arc<Self>, shutdown: CancellationToken) {
        while !shutdown.is_cancelled() {
            if self.tick().await >= self.cfg.batch as usize {
                continue;
            }
            tokio::select! {
                () = shutdown.cancelled() => break,
                () = tokio::time::sleep(self.cfg.poll_interval) => {}
            }
        }
    }
}
