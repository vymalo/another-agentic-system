# Stores

A thread has one home, fixed when it starts: Postgres for a deployment, SQLite for an embedding application. Back to [adapters](../05-orchestrator-adapters.md).

| Crate | What it is | Implements |
|---|---|---|
| `orch-store-postgres` | Threads, events, outbox, inbox, `LISTEN/NOTIFY`, embedded migrations. | `ThreadStore`, `Wakeup`, `UserToolServerStore`, `PendingAuthorizations`, `RunBindingStore`, the prompt, schedule, team, note, search and usage stores, and `RateLimiter` (migration 0071), and `ModelKeyStore` (the rows and the trail of a person's own model keys, migration 0088; no key is kept). |
| `orch-store-sqlite` | One file, one process, WAL, a lock file. For `orch-embed`, not the server. | `ThreadStore` and supertraits, `Wakeup`, `UserToolServerStore`, `PendingAuthorizations`, `ModelKeyStore` (migration 0041). |
| `orch-pg-connect` | Connects on `tokio-postgres`, with the same connection string and TLS checks as before sqlx. | None; used by the store, `orch-secrets-pg`, `orch-agent-adam`. |
| `orch-pg-migrate` | Applies a crate's migrations; continues the history sqlx kept. | None; used by the store, `orch-secrets-pg`, the binary. |
| `orch-rate-limit-redis` | A token bucket per key in a Redis hash, by one Lua script; one node or cluster. Chosen by `links.github.leaseRateLimit.backend: redis`. | `RateLimiter`. The memory adapter in `orch-ports` is the default. |
