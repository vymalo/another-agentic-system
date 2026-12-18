# A2A extension: model relay (v1): 4. The endpoint, part 5

Part 5 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

| Status | `code` | When |
|---|---|---|
| 400 | `invalid_request` | the body is not a JSON object, `model` is not a string |
| 401 | `invalid_token` | the token fails a check |
| 404 | `model_not_found` / `unsupported_endpoint` | the model is not in `mdls` / any other route |
| 413 | `request_too_large` | over `maxRequestBytes` |
| 429 | `budget_exhausted` | the thread's or the person's budget is used (`Retry-After` for a window) |
| 429 | `too_many_requests` | over `modelRelay.maxConcurrentPerThread` (8) calls at once |

Next: [Timeouts, retries, hang-ups](4-the-endpoint-6.md).
