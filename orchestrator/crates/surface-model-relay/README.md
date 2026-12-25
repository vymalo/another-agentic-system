# orch-surface-model-relay

The model relay ([`model-relay/v1`](../../../docs/api/model-relay-v1.md), [ADR 0063](../../../docs/architecture/09-architecture-decisions.md)): one OpenAI-compatible chat endpoint per thread at `/model-relay/{threadId}/v1`, for an agent that takes its model from the orchestrator. It is off unless the configuration has a `modelRelay` section.

An adapter over [`orch-app`](../app/README.md)'s `App`. It is a [machine route](../api/README.md): the token is its only check, and no person's identity is read.

| File | Holds |
|---|---|
| `guard.rs` | The token, the path's thread, the caller, the host |
| `call.rs` | The body of a call: what is read, changed and refused |
| `relay.rs` | The two routes, the checks before a call, the timeouts |
| `passing.rs` | A stream on its way: read by a task of its own, so a slow or gone agent holds nothing |
| `meter.rs` | The usage an answer says, and the estimate when it says none |
| `record.rs` | One record per call, however it ends |
| `error.rs` | The closed list of answers the relay makes itself |

`routes(app, config, forwarder)` takes a `ModelRelayConfig` and any [`ModelForwarder`](../ports/README.md). What a call may do is `App::relay_seat`'s to say, read on every call. Two counts live in memory, for this replica alone. One is the open calls of each thread. The other is the bytes of all calls it holds.

## Tests

`cargo test -p orch-surface-model-relay`: the real router over the in-memory stack and a scripted endpoint. `guard.rs` holds who may call and `calls.rs` what is sent and answered. `budgets.rs` holds what may be spent. `logs.rs` checks that no word of a call is logged or kept.
