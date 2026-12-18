# The orchestrator's configuration file: The internal listener (the run routes) (16 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

`database.pool.maxConnections` (alias `database.maxConnections`) stays the size of the request pool. With `directUrl` the wakeup's listener is no longer taken from it, so the pool of at least 2 is for the requests alone; the listener, the migrations and a command's session are extra connections to the database itself (one each, per process).

The chart can deploy one: a CloudNativePG `Pooler` in transaction mode with `max_prepared_statements` set, the orchestrator's `url` the pooler and its `directUrl` the cluster's `-rw` Service ([`deploy/chart/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#scaling-the-database-issue-290), off by default; its kind end-to-end had not run when this was written).
