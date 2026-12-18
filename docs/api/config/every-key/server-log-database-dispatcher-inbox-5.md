# The orchestrator's configuration file: Every key (6 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `server.history.maxTurns`, `.maxPageBytes` | `maxTurns` 1 to 1000, `100`: the largest `limit` of a page of a thread's history and the most a `since` read goes back; `maxPageBytes` 65 536 to 67 108 864, `4194304`: the frames of a page as JSON, the newest chain returned whole whatever its size | — | now; [ADR 0059](../../../architecture/09-architecture-decisions.md), [`history.md`](../../history.md) |
| `server.internal.listen` | socket address, `0.0.0.0:8081`; never `server.listen` on a port that is not 0 (exit 78 naming the key), **and a loopback address under `auth.mode: internal`** (exit 78 naming the key: a mode whose premise is "the loopback only" serves no run-routes port a network reaches) | — | now; [ADR 0084](../../../architecture/09-architecture-decisions.md), card ANR-578; the loopback rule 2026-11-29. The **internal listener** of the credential broker's run routes, below. Absent: no second listener |
| `server.internal.token` | **secret**, required, at least 32 bytes | — | now. The orchestrator's own bearer on the run routes: `POST /internal/runs` and `DELETE /internal/runs/{run}` |
