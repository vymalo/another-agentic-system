# orch-store-postgres

The Postgres implementation of `ThreadStore` (with its prompt library and team presets), `Wakeup`, `UsageLedger`, `UserToolServerStore`, `PendingAuthorizations` and the stores below: `tokio-postgres` and `deadpool-postgres`, `LISTEN/NOTIFY`, embedded migrations.

An adapter of the ports in [`orch-ports`](../ports/README.md), checked by its conformance testkit ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). Postgres holds the orchestrator's only persistent state: the thread event log, the outbox and the inbox ([ADR 0001](../../../docs/architecture/09-architecture-decisions.md)), and the definitions of the MCP servers people add ([ADR 0046](../../../docs/architecture/09-architecture-decisions.md): no secret, no log event records them). Only the [binary](../../bin/orchestrator/README.md) depends on it.

No Cargo features; no environment variables of its own. `orch-pg-connect` completes a connection string from the `PG*` variables and the password file.

- [Migrations](docs/migrations.md): each number and what it adds.
- [Sweeps](docs/sweeps.md): file age, inbox. [Usage](docs/usage.md).
- [Schedules](docs/schedules.md)
- Stores over their own tables: [keys, roles, sign-up](docs/stores.md), [account links](docs/account-links.md), [rate limit, blocks, profiles, cloud agents](docs/stores-more.md).
- [Notifications](docs/notifications.md)

**`RunBindingStore` (ADR 0108, breaking):** `PgRunBindings` has `end(run, ended_at, sweep_before)` instead of `delete`, and `person_of(run, ended_after)`; `get` returns live bindings only. An ended run rebinds only to the same agent and person (the model may change); another bind drops the tombstone and is a `Conflict`.
