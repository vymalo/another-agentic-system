# A2A extension: model relay (v1): 4. The endpoint, part 4

Part 4 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

| Upstream or relay | The agent gets |
|---|---|
| 2xx | the same, a tee reads `usage` |
| 400, 404, 409, 413, 422, 429 from the upstream | the same status, body and `Retry-After` (a context that is too long, a rate limit: the agent must see them) |
| 401 or 403 from the upstream (the orchestrator's key was refused) | `502` `upstream_auth`, a generic message: **an upstream error body is never forwarded here**, it may echo part of a key |
| 5xx from the upstream | the same status, a generic `upstream_error` body |
| a redirect, a connect or first byte timeout | `502`, or `504` `upstream_timeout` |
| the relay's own refusals | the table below |

Errors the relay makes use the common envelope `{"error": {"message", "type", "code"}}` (*unverified* as the exact OpenAI shape, not re-read):

Next: [part 5](4-the-endpoint-5.md).
