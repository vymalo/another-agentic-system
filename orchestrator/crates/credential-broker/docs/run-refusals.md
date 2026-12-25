# Run leases: refusals

## Refusals

Slugs with a `{"code"}` body: `run_not_bound` 404, `lease_expired` 410, `account_not_opaque` 422, `unavailable` 503, `invalid_binding` 422 (not JSON, id over 256 characters, deadline not RFC 3339). The door answers `401 unauthenticated` (`WWW-Authenticate: Bearer`) and `403 not_allowed` (an agent, the injector, the meter, the eraser, the blocker or the report reader binding or unbinding).

**The run id alone is never enough.** The caller comes from `RunCallerAuth`; a caller that is neither the orchestrator nor the injector gets `run_not_bound`. An agent is refused its own run's lease (ADR 0084 decision 2, amended 2026-11-24): the binding names the agent, it does not authorise it. The lease value and `accountId` go to the response and nowhere else (no log, error or `Debug`).
