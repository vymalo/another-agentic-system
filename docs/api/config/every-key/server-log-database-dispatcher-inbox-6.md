# The orchestrator's configuration file: Every key (7 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `server.internal.agents` | map from an agent id (`a-z`, `0-9`, `-`, at most 63) to a **secret**, at least 32 bytes each; none | — | now. Each agent's bearer on the internal listener, so an agent is told apart and refused: binding or unbinding is `403`, and it may not read a run's lease, its own run included (ADR 0084 decision 2, amended 2026-11-24). No two callers may share a token (exit 78 naming the second key) |
| `server.internal.injector` | **secret**, at least 32 bytes, not another caller's token; none | — | now; [ADR 0084](../../../architecture/09-architecture-decisions.md) decision 2, amended 2026-11-30. The model-credential injector's bearer on the run routes: the one caller besides the orchestrator and the run's own agent of `GET /internal/runs/{run}/lease`, and it may do nothing else. It needs no particular `auth.jwt.userClaim`: the lease carries the account id of the run's person as the file's claim gives it. Absent: no injector may ask, and its every lookup is a `401` |
