# What never goes through the pooler

Part of [Scale the database](../scale-the-database.md). The orchestrator takes **two** URLs, because a transaction-mode pooler cannot carry some connections ([observations](../../../api/config/the-internal-listener-the-run-routes/database-behind-a-pooler.md#database-behind-a-pooler)):

| Connection | URL | Why |
|---|---|---|
| Migrations at boot | `database.directUrl` | the migrator holds a **session** advisory lock across statements |
| The wakeup's `LISTEN`, the in-process agents' notifier | `database.directUrl` | `LISTEN` is session state; PgBouncer never supports it in transaction pooling |
| `orchestrator usage backfill`, `orchestrator secrets rewrap` | `database.directUrl` | a session across statements |
| Request pool, dispatcher, inbox, purge and sweep workers, agents' journal, `NOTIFY`s | `database.url` | statements or transactions |

**The agents' own databases are never pooled.** The chat agent's and each coder's keep URIs on the `-rw` Service, pooler on or off. Whether adam's run store could use a pooler was not examined. No NetworkPolicy changes: the chart's policies do not restrict the databases.
