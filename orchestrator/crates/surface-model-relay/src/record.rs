//! One forwarded call, from the moment it is sent until its cost is on record.

use std::sync::Arc;
use std::time::{Duration, Instant};

use orch_app::App;
use orch_core::{ModelId, RelayCall, TokenCounts, report};
use orch_ports::Ports;
use orch_thread_token::Claims;

use crate::meter::estimate;

/// How often a call that cannot be written is tried again, and the wait before the first retry,
/// doubled each time: the model server was paid, so the count is not given up at the first hiccup.
const ATTEMPTS: u32 = 5;
const FIRST_WAIT: Duration = Duration::from_millis(200);

/// How a call ended: the closed list of the contract, for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Finished,
    Failed,
    Cancelled,
    TimedOut,
}

impl Outcome {
    fn as_str(self) -> &'static str {
        match self {
            Outcome::Finished => "finished",
            Outcome::Failed => "failed",
            Outcome::Cancelled => "cancelled",
            Outcome::TimedOut => "timed_out",
        }
    }
}

/// A call on its way. It is recorded exactly once: by [`settle`](Self::settle) when it ends, or when
/// it is dropped, which is the agent hanging up.
pub(crate) struct Forwarded<P: Ports> {
    pub(crate) app: Arc<App<P>>,
    pub(crate) claims: Claims,
    pub(crate) id: String,
    pub(crate) model: ModelId,
    pub(crate) endpoint: String,
    pub(crate) context_window: Option<u64>,
    pub(crate) request_bytes: usize,
    pub(crate) max_output: Option<u64>,
    pub(crate) started: Instant,
    /// What the endpoint said the call cost.
    pub(crate) usage: Option<TokenCounts>,
    /// About how many tokens it answered, for an endpoint that says nothing. `None`: nothing came.
    pub(crate) answered: Option<u64>,
    /// The call was ended before the endpoint had said all: it may have written more than was read.
    pub(crate) cut: bool,
    pub(crate) recorded: bool,
}

/// The output a call is charged for when it was cut and says no limit of its own, and the most a cut
/// one is charged for beyond what was read. Without it an agent that hangs up before the last chunk
/// would pay for next to nothing.
const CUT_OUTPUT: u64 = 4096;

impl<P: Ports> Forwarded<P> {
    /// The record of the call: what the endpoint said, or an estimate that says it is one.
    fn call(&self) -> RelayCall {
        let most = self.max_output.unwrap_or(CUT_OUTPUT);
        let output = match self.answered {
            None => most,
            Some(read) if self.cut => read.max(most.min(CUT_OUTPUT)),
            Some(read) => read,
        };
        RelayCall {
            job: self.claims.job,
            agent: self.claims.agent.clone(),
            caller: self.claims.caller,
            call: self.id.clone(),
            model: self.model.clone(),
            tokens: self
                .usage
                .unwrap_or_else(|| estimate(self.request_bytes, output)),
            estimated: self.usage.is_none(),
            context_window: self.context_window,
        }
    }

    /// Writes what the call cost, once. A store that cannot answer now is asked again without the
    /// agent waiting for it.
    pub(crate) async fn settle(&mut self) {
        if std::mem::replace(&mut self.recorded, true) {
            return;
        }
        let (app, thread, call) = (Arc::clone(&self.app), self.claims.thread, self.call());
        if let Err(error) = app.record_relay_call(thread, call.clone()).await {
            tracing::warn!(%thread, call = %call.call, error = %report(&error), "a relayed call could not be recorded; trying again");
            tokio::spawn(retry(app, thread, call));
        }
    }

    /// The call cost nothing: the endpoint refused it or was never reached.
    pub(crate) fn costs_nothing(&mut self) {
        self.recorded = true;
    }

    /// One line per call: who, which model, how long, how much, and never a word of it.
    pub(crate) fn log(&self, outcome: Outcome, status: u16) {
        let call = self.call();
        tracing::info!(
            thread = %self.claims.thread,
            job = self.claims.job,
            agent = %self.claims.agent,
            caller = %self.claims.caller,
            call = %self.id,
            model = %self.model,
            endpoint = %self.endpoint,
            status,
            outcome = outcome.as_str(),
            duration_ms = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX),
            request_bytes = self.request_bytes,
            input_tokens = call.tokens.input_tokens,
            output_tokens = call.tokens.output_tokens,
            estimated = call.estimated,
            "a model call was relayed"
        );
    }
}

impl<P: Ports> Drop for Forwarded<P> {
    fn drop(&mut self) {
        if self.recorded {
            return;
        }
        self.cut = true;
        self.log(Outcome::Cancelled, 499);
        let (app, thread, call) = (Arc::clone(&self.app), self.claims.thread, self.call());
        // no runtime is a process that is ending: the call is lost with it, and the log line above
        // is what is left of it
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(retry(app, thread, call));
        }
    }
}

async fn retry<P: Ports>(app: Arc<App<P>>, thread: orch_core::ThreadId, call: RelayCall) {
    let mut wait = FIRST_WAIT;
    for attempt in 1..=ATTEMPTS {
        match app.record_relay_call(thread, call.clone()).await {
            Ok(()) => return,
            Err(error) => {
                tracing::error!(%thread, call = %call.call, attempt, error = %report(&error), "a relayed call could not be recorded");
            }
        }
        tokio::time::sleep(wait).await;
        wait *= 2;
    }
}
