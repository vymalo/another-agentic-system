# The orchestrator's configuration file: Every key (13 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `database.statementTimeoutMs` | ≥ 0 (`0` is no limit), `30000` | `DATABASE_STATEMENT_TIMEOUT_MS` | now; card ANR-845. How long one statement of a request may run, in milliseconds: every transaction sets it as a `SET LOCAL statement_timeout`, so a statement the planner or a lock makes misbehave is canceled by the server (`57014`) and its pooled connection comes back instead of starving the pool. A transaction-mode pooler is unaffected (the setting ends with the transaction); the `LISTEN` connection and the migrations are exempt; `0` turns it off |
| `dispatcher.concurrency` | ≥ 1, `32` | `DISPATCHER_CONCURRENCY` | now |
| `dispatcher.outboxLeaseSecs` | ≥ 3, `30` | `OUTBOX_LEASE_SECS` | now |
| `dispatcher.order` | `fair` \| `fifo`, `fair` | — | now; [ADR 0066](../../../architecture/09-architecture-decisions.md). Which due rows a claim takes first when more are waiting than there are free slots. `fair`: the person (the owner of the row's thread) with the fewest jobs running gets the next free slot, and among equals the oldest row; with one person it is the oldest-first order, and a `cancel` row always goes first. `fifo`: the oldest row first, whoever it is for, as before the ADR; a switch to roll back to. A job that runs is never taken back. |
