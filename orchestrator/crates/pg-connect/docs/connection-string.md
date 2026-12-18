# The connection string

Read as sqlx's `PgConnectOptions::from_str` did, in three layers.

1. **The environment.**
   - Host: `PGHOSTADDR`, else `PGHOST`, else the first of `/var/run/postgresql`, `/private/tmp`, `/tmp` holding the server's socket, else `localhost`.
   - `PGPORT` (5432); `PGUSER`, else the OS user, else `unknown`; `PGPASSWORD`, `PGDATABASE`, `PGAPPNAME`, `PGOPTIONS`, `PGSSLMODE` (`prefer`), `PGSSLROOTCERT`.
2. **The URL**, `postgres://` or `postgresql://`. Host (one decoding to a `/...` path is a socket directory), port, user, password and database, percent-decoded. Then the query, form-decoded (`+` is a space), key by key, the last winning:
   - `sslmode` (`ssl-mode`), `sslrootcert` (`ssl-root-cert`, `ssl-ca`), `host` (a `/...` value is a socket and wins over any host), `hostaddr`, `port`, `dbname`, `user`, `password`, `application_name`;
   - `options` (each appended) and `options[name]=value` (appended as `-c name=value`, a space or backslash escaped);
   - `statement-cache-capacity` (checked, unused).
   - Every other key is ignored, as sqlx did: `connect_timeout` and other libpq parameters do nothing.
3. **The password file**, for a password neither gave: `PGPASSFILE`, then `~/.pgpass`; the first matching `host:port:database:user` line (`*` any, `\` escapes, `#` comment). On Linux a file the group or others can read is skipped.

Next: [Refused](refused.md).
