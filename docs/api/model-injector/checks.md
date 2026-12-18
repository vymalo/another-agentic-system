# The injector's checks, in order

Part of [the model-credential injector](../model-injector.md).

![Request flow through the injector](checks.svg)

1. **Authentication.** The bearer is the pod's projected service-account token. A `TokenReview` must accept it for one of `injector.authorino.audiences` (empty: Authorino's default, the service's host name). Failure is `401` at the authorizer. Nothing else is identity.
2. **A run id.** `X-Run-Id` (the root run's id) must be non-empty, else `403`.
3. **The lease.** Authorino calls `GET {broker}/internal/runs/{X-Run-Id}/lease` with the injector's token, which the orchestrator knows as `server.internal.injector`. Without it every lookup is `401`. The answer is cached per run id for at most `injector.broker.cacheTtlSecs` (30 s, the lease's ceiling). A refusal is `401 unauthenticated`, `404 run_not_bound`, `410 lease_expired` or an unreachable broker.
4. **Token and account.** `authorization.lease` denies a lease with no token. `authorization.account-id` denies one with no account.
5. **The balance.** [The balance read](balance.md) for that account.
6. **Headers from the lease and ledger only.** `response.success.headers` sets `Authorization: Bearer {lease.token}`, `x-account-id` and `x-budget-remaining` as `plain.selector`s, never `plain.value`: Authorino v0.26.4 prints a static `plain.value` as a Go struct dump.
7. **A spent balance is `402`.** The Lua filter reads `x-budget-remaining` after ext-auth and answers `402 {"error":"model_locked"}` (the slug ADR 0084 gives a run parked for balance). It removes the header, so the balance never reaches the model endpoint.
