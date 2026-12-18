# orch-store-sqlite

The SQLite implementation of `ThreadStore` and its supertraits `UsageLedger` (ADR 0065) and `ThreadSearch` (ADR 0068): one file, one process, WAL, a lock file, every call on a blocking thread ([ADR 0076](../../../docs/architecture/09-architecture-decisions.md) decisions 3 and 6).

An adapter of the ports in [`orch-ports`](../ports/README.md), checked by its conformance testkit ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). It is the store of a thread whose home is an application (a desktop, later a phone) where the orchestrator runs as a library with adam beside it. A deployment's thread lives in [`orch-store-postgres`](../store-postgres/README.md) and never here: **a thread has one home, fixed when it starts, and nothing else writes its log** (ADR 0076 decision 6). No HTTP server, Postgres or `bin/orchestrator` depends on this crate.

```rust
use orch_store_sqlite::SqliteStore;

let store = SqliteStore::open("/home/me/.local/share/orch/orch.sqlite")?;
store.migrate().await?;
```

- [One file, one process](docs/one-file.md): the lock, WAL, concurrency, errors.
- [Ports built](docs/ports.md): every port, green on its conformance suite.
- [API at a glance](docs/api.md)
- [Migrations](docs/migrations.md): each one, and why SQLite rebuilds tables.
- [Test hooks](docs/hooks.md)
