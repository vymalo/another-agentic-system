# Rules

- **Never held across an await.** `with` takes a closure, so the state cannot leave it. Calling `with` on the same cell inside its own closure deadlocks, as locking a mutex twice does; two different cells are fine.
- **`T: Send + Sync`.** A `watch` channel lends `&T` to readers on any thread. A value that is only `Send` (a database connection, a boxed future) goes behind an awaited `tokio::sync::Mutex`.
- **No poisoning.** A panic in the closure leaves the state as the closure left it.
- **`get_or_init` runs `init` once.** When threads arrive together on an empty `OnceCell`, one runs `init` to completion and the others yield their thread until the value is there. `init` has no await and must not call `get_or_init` on the same cell, which would wait for itself. A side effect in `init`, such as a process-wide registration, happens once.
- **`get_or_init` may yield its thread, never block it.** Waiting threads call `yield_now` in a loop and take no lock.
- **No blocking.** There is no `blocking_lock` anywhere: `orchestrator/clippy.toml` refuses it.
