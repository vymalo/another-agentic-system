# Database behind a pooler

With many replicas each holds a pool, and Postgres has a fixed number of connections. A pooler in front of it (PgBouncer, which CloudNativePG runs as a `Pooler`) lets every replica keep a small pool. Then `database.url` is **the pooler's address** and `database.directUrl` is **the database itself**. Without `directUrl` nothing changes.

| Used for | Connection | Why |
|---|---|---|
| Migrations at boot (the thread store's, the secret store's, the in-process agents' journal's) | `directUrl` | the migrator takes a **session** advisory lock (`pg_advisory_lock`) and holds it across statements; a transaction-mode pooler hands the server connection to someone else between transactions |
| The `LISTEN` connection of the wakeup, and the in-process agents' notifier | `directUrl` | `LISTEN` is session state |
| `orchestrator usage backfill` and `orchestrator secrets rewrap` | `directUrl` | a command holds a session across statements |
| Everything else: the request pool, dispatcher, inbox, purge and sweep workers, the agents' journal, `NOTIFY` | `url` | each is a statement or a transaction |
