# Model relay: budgets

Part of [6. Usage](usage.md).

Tokens (input plus output), never money. Two bounds apply:

- **The thread:** `modelRelay.threadTokenBudget`, all callers of a thread, for as long as [the usage ledger](usage.md) keeps their rows. A fork is a new thread and has its own.
- **The person:** the `tokens` rules of [`limits`](../config/roles/gates.md), which every agent's tokens count against. The relay has no second budget for a person.

Before each call the relay reads the usage ledger and refuses with `429` `budget_exhausted` when a bound is used up. A call that starts under the budget may end over it. So may the other calls that run at the same time, at most `modelRelay.maxConcurrentPerThread` on each replica.

When the thread's budget is used the relay also writes one `error` event for the job (retryable: false, "this thread's model budget is used up"), so the person sees why. A person over their limits has the job stopped, as for any other agent. While the job waits for the person nothing is stopped, and the relay still refuses.

There is no table of counters: the ledger rows of a thread's relayed calls are the count.
