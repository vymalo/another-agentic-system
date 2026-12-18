# orch-pg-connect

Connects to Postgres on `tokio-postgres` as the orchestrator's crates connected through sqlx 0.9. So moving a crate off sqlx (ADR 0076, E1) changes no deployment's connection string. The same URL means the same server, TLS and certificate checks.

```rust
let options: orch_pg_connect::PgOptions = database_url.parse()?;
let pool = options.pool(4, Duration::from_secs(10))?;   // deadpool-postgres
let client = options.connect().await?;                   // one connection, e.g. for migrations
```

`ParseError` is `NotAUrl`, `Scheme`, `SslMode`, `ClientCertificate` or `Parameter(name)`; `ConnectError` is `RootCert`, `Tls`, `Pool` or `Database`. An error never holds the URL, which may carry a password.

- [The connection string](docs/connection-string.md), [refused](docs/refused.md), [left to the environment](docs/left-to-env.md)
- [TLS](docs/tls.md)
- [The pool](docs/pool.md), [connection close](docs/close.md)
- [What differs from sqlx](docs/differs.md)
- [SQLSTATEs](docs/sqlstate.md)
- [Tests](docs/tests.md)
