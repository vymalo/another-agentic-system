# A connection the pool drops

`deadpool-postgres`' own connector aborts the task that drives a connection when the pool drops it. The server then reads an end of stream with no `Terminate` and, under TLS, no `close_notify`, and logs `could not receive data from client: Connection reset by peer` (verified 2026-11-21, PostgreSQL 16.16, `ssl=on`).

This crate's connector drives each connection in its own task. When `deadpool-postgres` aborts it, the task only learns the client is gone. It reads the answers it still owes and sends `Terminate` (and the TLS `close_notify`) within `LINGER` (1 s), or is cut.

- `pool_tracked(max_size, wait, &tasks)` is `pool` with those tasks in a `ConnectionTasks`. A caller that closes the pool waits with `ended_within(LINGER)`: a task the runtime drops at process exit says nothing to the server.
- `ConnectionTasks::spawn` counts another task (a `LISTEN` connection the caller drives); `running()` says how many run.
- `wire_config()` is the configuration a connection is made with (its `sslmode` the one TLS needs), for a connection the caller drives with `tls_connector()`.
