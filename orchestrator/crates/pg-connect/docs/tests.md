# Tests

- **Unit, `sqlstate`:** every `OR` code gets its class (five characters, not ending in `000`). An unknown `OR` code and adam-rs's class are internal. PostgreSQL's transient and internal codes and the two retried at connect are covered.
- **Unit, parsing:** a fake environment and file system test the defaults, the OS user, the URL's parts and the query keys. Also the password file, `sslrootcert` as a path or PEM, and each `sslmode`, which `config_mut` cannot change. Every refusal is checked and none shows the password, and so is `left_to_the_environment`.
- **`tests/parse.rs`:** 21 URLs yield the host, port, user, password, database, `application_name`, `options` and `sslmode` that sqlx 0.9 read, with no `PG*` variable. Six more URLs are tried in seven environments with their own `PG*` variables and password files. Each case runs in a child process with a cleared environment. What sqlx read is recorded in `tests/sqlx-0.9-reads.tsv` (2026-11-21) and never edited.

With a server: [`tls.rs` and `pool.rs`](tests-server.md).
