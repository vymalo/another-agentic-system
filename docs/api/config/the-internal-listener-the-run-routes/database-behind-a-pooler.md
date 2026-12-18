# The orchestrator's configuration file: The internal listener (the run routes) (10 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

### Database behind a pooler

With many replicas, each holds a pool, and Postgres has a fixed number of connections: a connection pooler in front of it (PgBouncer, which CloudNativePG runs as a `Pooler`) lets every replica keep a small pool. Then `database.url` is **the pooler's address** and `database.directUrl` is **the database itself**. Without `directUrl` nothing changes: every connection uses `database.url`, as it always did.
