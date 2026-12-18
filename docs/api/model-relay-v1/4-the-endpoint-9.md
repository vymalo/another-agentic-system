# A2A extension: model relay (v1): 4. The endpoint, part 9

Part 9 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

**The agent does not report a call it made through the relay** in `usage/v1` (neither a call report nor in its totals). The orchestrator cannot match them, so a report of both is counted twice.

**Budgets.** Tokens (input plus output), never money. Two optional scopes, each a count: `modelRelay.budgets.thread.tokens` (all callers of a thread, for its life). `modelRelay.budgets.person.tokens` with `windowHours` (all of a person's threads in a fixed window, default 24 hours aligned to the epoch). **Before** each call the relay refuses with `429` `budget_exhausted` when a scope is used up. A call that starts under the budget may end over it, by at most one call. When a budget is used the relay also writes one `error` event for the job (retryable: false, "this thread's model budget is used up") so the person sees why. The counters are derived from the `model_usage` events. Kept in a small table written in the same transaction (a cache of the log, rebuildable from it). With no budget configured there is none.

Next: [7. What is logged](4-the-endpoint-10.md).
