//! The model call the utility tasks share (ADR 0035, ADR 0123): the title, description and
//! suggestions workers ask a model the same way, and none fails a thread when it cannot be had.
//!
//! **The call carries the person's signed prompt, and the orchestrator holds nothing else to pay
//! with** (ADR 0123). The model endpoint is the model gateway, and the orchestrator signs each call in
//! process with its own leaf (ADR 0126); the gateway checks the signature and the envelope and bills its person.
//! The envelope and binding are those of the thread's latest message, read when the row is worked
//! ([`App::thread_signed_prompt`](crate::App::thread_signed_prompt)) and never remembered.
//!
//! * **No envelope, no call.** A thread whose latest message carried none (a webhook, a schedule,
//!   a message from before envelopes) asks nothing: one line at debug, without the envelope, and
//!   the row is declined like any call that cannot be had.
//! * **An expired envelope waits.** `403 prompt_expired` skips the call, silently: the next signed
//!   message of the person brings a fresh envelope, and the next row uses it.
//! * **A refused envelope is a warning**, without its value.

use std::time::Duration;

use orch_core::{Classify, ErrorClass, TaskKind, report};
use orch_ports::{ChatModel, ChatRequest, ModelError, OutboxItem, Ports, RunBindings};

use super::{DispatchError, Dispatcher};
use crate::TaskSettings;

/// How many times a model that stumbles is asked before the request is declined.
const ATTEMPTS: u32 = 3;

impl<P: Ports, B: RunBindings> Dispatcher<P, B> {
    /// The model's answer to `request`, or `None` when it cannot be had (said in the log of the
    /// process, as `failure`, never in the thread), carrying the signed prompt of `row`'s thread.
    ///
    /// A transient failure (a timeout, a 5xx, a rate limit with its `Retry-After`) is tried up to
    /// three times with the dispatcher's backoff; a refusal for good, a credential the endpoint
    /// does not take, and an endpoint the model does not hold (a bug: the configuration checks
    /// that every task names one) are given up at once. Each try is bounded by the task's timeout
    /// whatever the adapter does.
    ///
    /// # Errors
    /// [`DispatchError`] when the thread's signed prompt cannot be read.
    pub(super) async fn ask_model(
        &self,
        row: &OutboxItem,
        kind: TaskKind,
        task: &TaskSettings,
        request: &ChatRequest,
        failure: &str,
    ) -> Result<Option<String>, DispatchError> {
        let Some(signed) = self.app.thread_signed_prompt(row.thread_id).await? else {
            // Never the envelope: it is a credential-shaped string.
            tracing::debug!(
                id = %row.id,
                thread = %row.thread_id,
                task = kind.as_str(),
                "the thread has no signed prompt; no utility call is made"
            );
            return Ok(None);
        };
        let request = ChatRequest {
            signed_prompt: Some(signed),
            ..request.clone()
        };
        Ok(self.ask_under(row, task, &request, failure).await)
    }

    /// The attempts of [`Self::ask_model`] with the signed prompt `request` already carries.
    async fn ask_under(
        &self,
        row: &OutboxItem,
        task: &TaskSettings,
        request: &ChatRequest,
        failure: &str,
    ) -> Option<String> {
        for attempt in 1..=ATTEMPTS {
            let outcome =
                tokio::time::timeout(task.timeout, self.app.ports().model().complete(request))
                    .await
                    .unwrap_or_else(|_| {
                        Err(ModelError::unreachable("the model did not answer in time"))
                    });
            let err = match outcome {
                Ok(text) => return Some(text),
                Err(err) => err,
            };
            match err {
                // Skipped until the person's next signed message, which has a fresh envelope.
                ModelError::PromptExpired => return None,
                ModelError::PromptInvalid => {
                    tracing::warn!(
                        id = %row.id,
                        thread = %row.thread_id,
                        endpoint = %request.endpoint,
                        "the model endpoint refused the thread's signed prompt; no utility call is made"
                    );
                    return None;
                }
                _ => {}
            }
            let retry = matches!(err.class(), ErrorClass::Transient | ErrorClass::RateLimited);
            if !retry || attempt == ATTEMPTS {
                tracing::warn!(
                    id = %row.id,
                    attempt,
                    endpoint = %request.endpoint,
                    error = %report(&err),
                    "{failure}"
                );
                return None;
            }
            let wait = err
                .retry_after()
                .unwrap_or_else(|| self.backoff(attempt))
                .min(self.cfg.backoff_max);
            tracing::debug!(id = %row.id, attempt, error = %report(&err), "asking the model again");
            tokio::time::sleep(wait.max(Duration::from_millis(1))).await;
        }
        None
    }
}
