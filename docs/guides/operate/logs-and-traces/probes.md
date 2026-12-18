# The probes and exit codes

Part of [Logs and traces](../logs-and-traces.md). Both probes answer on the orchestrator's own listener with no identity ([`routes.rs`](../../../../orchestrator/crates/api/src/routes.rs)):

| Path | Answer | Meaning |
|---|---|---|
| `GET /healthz` | `200 ok`, or `503 shutting down` | alive, not stopping; says nothing of the database |
| `GET /readyz` | `200 ready`, or `503 not ready` | can serve: the store answers and the issuer's keys were fetched |

`not ready` is the process's readiness (a worker is ready once the store is reachable and its dispatcher started). `not ready: cannot authenticate` means the issuer's keys were never fetched, so every request would be refused (ADR 0033).

| Probe | Path | Every | Fails after |
|---|---|---|---|
| startup | `/healthz` | 3 s | 40 tries (2 min) |
| liveness | `/healthz` | 15 s | 4 tries |
| readiness | `/readyz` | 5 s | Kubernetes' default |

**A 503 is not a crash.** Both go 503 while stopping, on purpose: streams end and clients reconnect elsewhere, and liveness must not kill a draining pod. `Running` but not `Ready` is normal at start and stop.

## Exit codes (`sysexits.h`)

| Code | Meaning |
|---|---|
| `78` | configuration: a refused key, or PostgreSQL below the floor |
| `69` | a needed service (Postgres) is unavailable |
| `71` | the listen address cannot be bound |
| `70` | a component stopped or panicked |
| `1` | anything else, including a mismatched migration history |
