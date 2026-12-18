# Model relay: answers and errors

Part of [4. The endpoint](endpoint.md).

The answer is the upstream's status and body byte for byte. A streamed answer goes chunk by chunk, with no buffering beyond a chunk. The headers are `Content-Type: text/event-stream`, `Cache-Control: no-store` and `X-Accel-Buffering: no`. Of the upstream's headers only `Content-Type` and `Retry-After` pass, and the relay adds one `X-Request-Id`. `data: [DONE]` passes.

| Upstream or relay | The agent gets |
|---|---|
| 2xx | The same; a tee reads `usage` |
| 400, 404, 409, 413, 422, 429 | The same status, body and `Retry-After` (a too-long context, a rate limit: the agent must see them) |
| 401 or 403 (the orchestrator's key refused) | `502` `upstream_auth`, generic: an upstream error body is never forwarded here, it may echo part of a key |
| 5xx | The same status, a generic `upstream_error` body |
| A redirect, a connect or first-byte timeout | `502`, or `504` `upstream_timeout` |

Errors the relay makes use `{"error": {"message", "type", "code"}}` (unverified as the exact OpenAI shape):

| Status | `code` | When |
|---|---|---|
| 400 | `invalid_request` | Body not a JSON object, or `model` not a string |
| 401 | `invalid_token` | The token fails a check |
| 403 | | `Host` or `Origin` refused |
| 404 | `model_not_found`, `unsupported_endpoint` | Model not in `mdls`; any other route |
| 413 | `request_too_large` | Over `maxRequestBytes` |
| 429 | `budget_exhausted` | A budget is used (`Retry-After` for a window) |
| 429 | `too_many_requests` | Over `maxConcurrentPerThread` (8) calls at once |
