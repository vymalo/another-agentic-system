# Refused

What sqlx did that no deployment asks for: a client certificate (`sslcert`, `ssl-cert`, `sslkey`, `ssl-key`, `sslpassword`, `PGSSLCERT`, `PGSSLKEY`). A `PGSSLMODE` that is not a mode (sqlx fell back to `prefer`). An `sslrootcert` with no certificate (sqlx trusted the Mozilla roots alone).

Next: [What the URL leaves to the environment](left-to-env.md).

Next: [what the URL leaves to the environment](left-to-env.md).
