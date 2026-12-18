# Model relay: 6. Usage

Part of [model relay (v1)](../model-relay-v1.md).

The orchestrator sees the upstream's own `usage`, so the relay records each call as one `model_usage` event ([ADR 0056](../../architecture/09-architecture-decisions.md)). It holds:

- the job, the agent, the job's task for that agent (from the ledger) and a call id `relay-<jti>-<n>`.
- the path (empty for `main`, `["ask-<n>"]` for an asked agent) and `model` (our id).
- `inputTokens`, `outputTokens`, `totalTokens`.
- `reasoningTokens`, `cachedInputTokens` and `contextWindow` (the configured one) when known.

The usual names map as `prompt_tokens`, `completion_tokens`, `total_tokens`, `completion_tokens_details.reasoning_tokens`, `prompt_tokens_details.cached_tokens`. Unverified: the provider's API reference answered 403 on 2026-10-11 and a gateway may name them otherwise; an absent member is left out.

The idempotency key is `relay:<jti>:<n>`. ADR 0056's bound of 10,000 calls a job and its drop-and-count rule apply. A call with no `usage` records nothing, is counted (`model_relay_calls_without_usage_total`) and is charged against the budget as its request's `max_tokens` when it has one.

The agent does not report a relayed call in `usage/v1`, in a call report or its totals.

[Budgets](budgets.md).
