# Errors

Every error enum implements `orch_core::Classify`: a variant says what happened, its `ErrorClass` says what to do. Retry decisions, HTTP statuses and exit codes match on the class, never on a variant.

A message describes its own layer. `orch_core::report` prints the whole chain (`a: b: c`) where an error is flattened (logs, the outbox `last_error`). Chat users see fixed text per class (`AgentError::public_detail`) plus the agent's own message about the request. Transport text stays in the log.

| Error | Class | HTTP (RFC 9457) |
|---|---|---|
| thread not found | `NotFound` | 404 |
| invalid request | `Invalid` | 400 |
| thread finished, input invalid in the state | `Rejected` | 409 |
| the optimistic commit loop lost every race | `Conflict` | 503, `Retry-After: 1` |
| store unreachable | `Transient` | 503, `Retry-After: 5` |
| an agent is rate limiting (card check) | `RateLimited` | 503, the agent's `Retry-After` |
| an agent failed (card unreachable, refused) | any | 502 |
| corrupt data, a rejected statement, a bug | `Corrupt`, `Internal` | 500 |

Exit codes (sysexits.h), found by walking the error chain:

| Code | Meaning |
|---|---|
| 78 | configuration |
| 69 | Postgres unreachable at boot |
| 71 | listen address unavailable |
| 70 | a component of the service stopped or panicked |
| 1 | anything else |
