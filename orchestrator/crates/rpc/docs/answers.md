# Answers and errors

A 2xx JSON body is the output: `{}` for a 202 or 204, a JSON array for a list. A non-2xx Problem is the error of the same status class.

| Status | Error |
|---|---|
| 400, 413 | `BadRequest` |
| 401, 403 | refusals (the Problem's `code` is in `details.code`) |
| 404, 406, 409, 412 (and 426), 415, 429, 503, 504 | their own |
| 422 | `Validation` |
| 5xx | `Internal` |

The Problem's `code` leads the message as `<code>: <detail>`. Its other members are the error's `details`, whatever the status: `at`, `offset`, `question`, `rule`, `offered`, `limit`, `inUse`, `max`, `reason`, `minClientVersion` (CrateStack 0.23.1's `CratestackError::with_details`). An error a stream carries before its first frame has no details.

**Headers.** Every answer of the signed-in schema is `Cache-Control: private, no-store` and `X-Robots-Tag: noindex, nofollow`. A stream adds `no-transform` and `X-Accel-Buffering: no`.
