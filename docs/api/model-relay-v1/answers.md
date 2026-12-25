# Model relay: answers and errors

Part of [4. The endpoint](endpoint.md).

The answer is the upstream's status and body byte for byte. A streamed answer goes chunk by chunk, with at most eight chunks waiting for a slow reader. One that is not a stream is read whole first, up to 32 MiB. The headers are `Content-Type: text/event-stream`, `Cache-Control: no-store` and `X-Accel-Buffering: no`. Of the upstream's headers only `Content-Type` and `Retry-After` pass, and the relay adds one `X-Request-Id`. `data: [DONE]` passes.

| Upstream or relay | The agent gets |
|---|---|
| 2xx | The same; a tee reads `usage` |
| 400, 404, 409, 413, 422, 429 | The same status, body and `Retry-After` (a too-long context, a rate limit: the agent must see them) |
| 401 or 403 (the orchestrator was refused) | `502` `upstream_auth`, generic: an upstream error body is never forwarded here, it may echo part of a credential |
| 5xx, and any other 4xx | The same status, a generic `upstream_error` body |
| A redirect, a connect or first-byte timeout | `502`, or `504` `upstream_timeout` |

Errors the relay makes use `{"error": {"message", "type", "code"}}` (unverified as the exact OpenAI shape):

| Status | `code` | When |
|---|---|---|
| 400 | `invalid_request` | Body not a JSON object, `model` not a string, or [a refused member](call.md) |
| 401 | `invalid_token` | The token fails a check |
| 403 | `forbidden` | `Host` or `Origin` refused, or the agent is no longer in `modelRelay.agents` |
| 403 | `task_over` | The job the token was made for has ended, or the ask has. In a running stream it is the last event |
| 403 | `prompt_not_signed` | The person's message carried no signed prompt, so nobody can be billed |
| 404 | `model_not_found`, `unsupported_endpoint` | Model not in `mdls`; any other route |
| 408 | `request_timeout` | The body took more than 60 seconds to arrive |
| 413 | `request_too_large` | Over `maxRequestBytes` |
| 429 | `budget_exhausted` | The thread's budget is used, the person is over [their limits](../config/roles/gates.md), or the job made 10,000 calls |
| 429 | `too_many_requests` | Over `maxConcurrentPerThread` (8) calls at once, or the replica holds 512 MiB of calls already |
| 503 | `unavailable` | The orchestrator cannot read the thread, or has no leaf yet |
