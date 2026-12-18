# Tests

- **Unit, `sqlstate`:** every `OR` code with its class (five characters, not ending in `000`); an unknown `OR` code and adam-rs's class are internal; PostgreSQL's transient and internal codes; the two retried at connect.
- **Unit, parsing:** a fake environment and file system; defaults and the OS user; URL parts; query keys (aliases, last wins, `options` growing and escaped, socket apart from host); the password file (precedence, wildcards, escapes, comments, malformed lines); `sslrootcert` as path or PEM; each `sslmode` with the mode given to `tokio-postgres` and `config_mut` unable to change it; every refusal, none showing the password; `left_to_the_environment`.
- **`tests/parse.rs`:** 21 URLs yield the host, port, user, password, database, `application_name`, `options` and `sslmode` sqlx 0.9 read, with no `PG*` variable; six more URLs in seven environments with their own `PG*` variables and password files. Each runs in a child process with a cleared environment. What sqlx read is recorded in `tests/sqlx-0.9-reads.tsv` (2026-11-21), never edited.

With a server: [`tls.rs` and `pool.rs`](tests-server.md).
