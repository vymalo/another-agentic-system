# Model relay: 6. Usage

Part of [model relay (v1)](../model-relay-v1.md).

The orchestrator sees the upstream's own `usage`, so the relay records each call as one `model_usage` event ([ADR 0056](../../architecture/09-architecture-decisions.md)). It holds:

- the job, the agent, the task `relay:<job>` (`relay:<job>:ask-<n>` for an asked agent) and a call id `relay-<uuid>`.
- the path (empty for `main`, `["ask-<n>"]` for an asked agent) and `model` (our id).
- `inputTokens`, `outputTokens`, `totalTokens`.
- `reasoningTokens`, `cachedInputTokens` and `contextWindow` (the configured one) when known.

The usual names map as `prompt_tokens`, `completion_tokens`, `total_tokens`, `completion_tokens_details.reasoning_tokens`, `prompt_tokens_details.cached_tokens`. Unverified: the provider's API reference answered 403 on 2026-10-11 and a gateway may name them otherwise; an absent member is left out.

The idempotency key is `relay:<call id>`. ADR 0056's bound of 10,000 calls a job applies: past it the relay refuses.

A call whose answer names no `usage`, or that was cut, is recorded as an estimate, with the provider `relay-estimate`. It counts a token for four bytes of the request. For the answer it counts one per streamed event, or one for four bytes of a whole answer. When nothing was answered in time it counts the call's `max_tokens`, or 4,096. A cut call counts at least the smaller of its `max_tokens` and 4,096, because the endpoint may have written more than was read. A call the endpoint refused, or never got, costs nothing. One whose connection broke before an answer costs its request.

The agent does not report a relayed call in `usage/v1`, in a call report or its totals.

[Budgets](budgets.md).
