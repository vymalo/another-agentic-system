# A2A extension: model relay (v1): 4. The endpoint: 6. Usage and the budget

Part 8 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

## 6. Usage and the budget

**Usage.** The orchestrator sees the upstream's own `usage`, so the relay records each call itself as one `model_usage` event ([ADR 0056](../../architecture/09-architecture-decisions.md)). The job, the agent, the job's task for that agent (read from the ledger). A call id `relay-<jti>-<n>`, the path (empty for `main`, `["ask-<n>"]` for an asked agent). `model` (our id), `inputTokens`, `outputTokens`, `totalTokens`, `reasoningTokens`, `cachedInputTokens` and `contextWindow` when known (the configured one). The usual names map as `prompt_tokens`, `completion_tokens`, `total_tokens`, `completion_tokens_details.reasoning_tokens`. `prompt_tokens_details.cached_tokens` (*unverified*: the provider's API reference answered 403 on 2026-10-11, and a gateway may name them otherwise; a member that is absent is left out). The idempotency key is `relay:<jti>:<n>`; the 10,000-calls-a-job bound and the drop-and-count rule of ADR 0056 apply. A call with no `usage` at all is recorded as nothing, counted (`model_relay_calls_without_usage_total`). Charged against the budget as its request's `max_tokens` when it has one.

Next: [part 9](4-the-endpoint-9.md).
