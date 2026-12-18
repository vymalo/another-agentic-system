# One file, one process

`open` takes an exclusive `flock` on `<path>.lock` (named after the file's real path, so a symlink and its target share it) and refuses a second process with `StoreError::Refused("already_open")`. The OS releases the lock when the process exits, `SIGKILL` included. A `:memory:` database is not offered: it has no lock and no WAL.

The file opens in WAL with `foreign_keys=ON`, a five-second busy timeout and `synchronous=NORMAL`: an application crash loses nothing, a power loss may lose the last transactions.

## Concurrency

- `rusqlite` is synchronous. Every call runs on a blocking thread (`spawn_blocking`) behind one connection in a `tokio::sync::Mutex` (ADR 0115). The lock is taken on the runtime before the blocking task starts, fairly, so a queued call holds no pool worker.
- Each change is one `BEGIN IMMEDIATE` transaction: version check, outbox and inbox fences, events, job, binding, watches, timers, ledger rows and index keys. A crash leaves none. `FOR UPDATE`, `FOR SHARE` and `SKIP LOCKED` are not written: one writer needs none. A SQLite transaction takes the place of Postgres's owner advisory lock.

## Errors

The driver's error is the `source` of `StoreError` (ADR 0009).

| SQLite | `StoreError` |
|---|---|
| `SQLITE_BUSY`, `SQLITE_LOCKED` (a lock outlived the timeout: retry) | `Unavailable` |
| a row not reading as the port's type, a file that is no database | `Corrupt` |
| a rejected statement | `Internal` |

A unique-constraint failure is read by the statement that can hit one, since its meaning depends on the index.
