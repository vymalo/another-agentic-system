# Limits: a run a limit holds

Part of [Limits](../limits.md). A limit holds a run in two ways. Both log a `run_limited` event and tell the person. A third case is not a limit of the person's: the model is busy, and the run waits in its queue ([below](#a-run-that-waits-for-the-model)).

![Refused, deferred or stopped](held-runs.svg)

## A run a limit holds

**Deferral (`pause`).** A message over a `pause` rule of `messages` or `tokens`, which starts a run, is accepted: it is written and the thread is `queued`. The log gets `run_limited` with `action: deferred`, the limit and `until`, the time the run starts.

The run starts when the window turns: the next UTC month for `tokens`, the moment the oldest message leaves the window for `messages`. The job keeps the turn, so a restart or a second replica changes nothing: the delegation waits in the outbox and is claimed once. Meanwhile the `STATE_SNAPSHOT` carries `deferredUntil` and a `vymalo.limit` activity says the same.

**Stop mid-run.** A run keeps the token allowance its person had when their last message was accepted: the lowest `tokens` rule that held, `refuse` or `pause`. After each model call the agent reports, the dispatcher reads the meter. When use reaches the allowance, it stops the run at that safe point, between two model calls. A helper session's thread takes its parent's allowance when it opens.

The log gets `run_limited` with `action: stopped`, the limit, use, allowance and `until`. The task is asked once to cancel, as a Stop asks, and the thread ends `cancelled`. The run ends with a `RUN_ERROR` whose `code` is `allowance_spent` (`refuse`) or `over_limit` (`pause`).

The next message starts the next job under the same rules. [A safety stop](../safety-stops.md) logs the same event with the code `safety_stop`; it is no limit of the person's. Only `tokens` is read during a run. A Stop & send job keeps the allowance of the person's last message.

## A run that waits for the model

The model gateway answers a call `429` when it is busy (`model_busy`) or when the person already has the most calls in flight (`too_many_in_flight`), with the wait it asks for. The agent does not fail the run: it parks for exactly that wait, shows `working`, and says so on its status message (`adam.wait: "model_busy"`, `adam.retry_after_secs`).

The orchestrator reads that and logs `run_limited` with `action: waiting`, `code` and `limit` `model_busy`, `inUse` and `max` 0, and `retryAfterSecs` as the agent said (at most a day, absent when it said none). The client shows "busy, you're in the queue" from the `vymalo.limit` activity, and counts down to its `until`, which is the event's time plus `retryAfterSecs`.

Nothing else changes: the thread stays `working` (or `queued`), the snapshot carries no `deferredUntil`, the run stays open, and the agent's own retries keep their backoff. It is written once for each turn, however many times the agent waits in it. A team member's turn and an asked agent's run say nothing of it. Once the model answers, the agent's work goes on and the card is simply the history of the wait.
