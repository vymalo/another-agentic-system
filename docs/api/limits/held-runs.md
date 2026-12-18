# Limits: a run a limit holds

Part of [Limits](../limits.md). A limit holds a run in two ways. Both log a `run_limited` event and tell the person.

![Refused, deferred or stopped](held-runs.svg)

## A run a limit holds

**Deferral (`pause`).** A message over a `pause` rule of `messages` or `tokens`, which starts a run, is accepted: it is written and the thread is `queued`. The log gets `run_limited` with `action: deferred`, the limit and `until`, the time the run starts.

The run starts when the window turns: the next UTC month for `tokens`, the moment the oldest message leaves the window for `messages`. The job keeps the turn, so a restart or a second replica changes nothing: the delegation waits in the outbox and is claimed once. Meanwhile the `STATE_SNAPSHOT` carries `deferredUntil` and a `vymalo.limit` activity says the same.

**Stop mid-run.** A run keeps the token allowance its person had when their last message was accepted: the lowest `tokens` rule that held, `refuse` or `pause`. After each model call the agent reports, the dispatcher reads the meter. When use reaches the allowance, it stops the run at that safe point, between two model calls.

The log gets `run_limited` with `action: stopped`, the limit, use, allowance and `until`. The task is asked once to cancel, as a Stop asks, and the thread ends `cancelled`. The run ends with a `RUN_ERROR` whose `code` is `allowance_spent` (`refuse`) or `over_limit` (`pause`).

The next message starts the next job under the same rules. Only `tokens` is read during a run. A Stop & send job keeps the allowance of the person's last message.
