# Run leases: the orchestrator's client (ADR 0084)

`RunBindingClient` (`src/run_client.rs`) implements the `RunBindings` port.

- `bind` sends `POST /internal/runs` with `{run, agent, person, model?, expiresAt}` (camelCase, RFC 3339). `unbind` sends `DELETE /internal/runs/{run}` (the id percent-encoded).
- Both send `Authorization: Bearer <orchestrator token>` and expect `204`. `409` is `RunBindingError::Conflict`, any other status `Refused(u16)`, no answer `Unreachable`.
- No redirect, 5 s timeout by default, reads nothing of the answer; `Debug` shows the base URL, never the token.
- It deliberately skips the egress guard: the broker is ours, on the cluster's internal listener, named by configuration. The address must be an `http(s)` URL with a host and no query, fragment or user information (`BuildError::BrokerUrl`).
- With no broker, `NoRunBindings` accepts every call and does nothing.

**The dispatcher calls it.** `orch-app`'s `Dispatcher` binds a run when its stream first names the A2A task id (person, agent, no model endpoint, `expiresAt` 24 h, the cap) and unbinds, idempotently, once the thread is `done`, `failed` or `cancelled`. The binary builds the client when `RUN_BINDING_URL` is set (`RUN_BINDING_TOKEN`, `RUN_BINDING_TIMEOUT_SECS`).
