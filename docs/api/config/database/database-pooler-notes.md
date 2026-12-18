# Pooler: the in-process agents and the pool size

With the feature `agent-local`, the in-process agents' notifier listens on `url`, or on `directUrl` behind a pooler. That URL must name host, port, user, password, database and `sslmode` itself. It must also name `sslrootcert` when it verifies. adam-rs's listener reads the URL alone. A URL that leaves any of them to a `PG*` variable, the password file or the OS user is refused at startup ([`orch-agent-adam`](../../../../orchestrator/crates/agent-adam/README.md)).

`database.pool.maxConnections` stays the request pool's size. With `directUrl` the listener is no longer taken from it. The listener, the migrations and a command's session are extra connections to the database itself (one each, per process).
