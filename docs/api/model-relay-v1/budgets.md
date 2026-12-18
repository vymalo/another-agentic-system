# Model relay: budgets

Part of [6. Usage](usage.md).

Tokens (input plus output), never money. Two optional scopes, each a count:

- `modelRelay.budgets.thread.tokens`: all callers of a thread, for its life.
- `modelRelay.budgets.person.tokens` with `windowHours`: all of a person's threads in a fixed window, default 24 hours aligned to the epoch.

Before each call the relay refuses with `429` `budget_exhausted` when a scope is used up. A call that starts under the budget may end over it, by at most one call. When a budget is used the relay also writes one `error` event for the job (retryable: false, "this thread's model budget is used up") so the person sees why.

The counters derive from the `model_usage` events. They sit in a small table written in the same transaction, a cache of the log that can be rebuilt from it. With no budget configured there is none.
