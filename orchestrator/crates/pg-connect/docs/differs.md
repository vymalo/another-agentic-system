# What differs from sqlx

| | sqlx 0.9 | here |
|---|---|---|
| Session parameters at startup | `TimeZone=UTC`, `DateStyle=ISO, MDY`, `extra_float_digits=2` | the server's defaults (`tokio-postgres` decodes typed values in binary; text a query formats follows the server) |
| A connection's life | closed after 10 idle minutes and 30 in all | kept until it fails its check |
| `sslrootcert` | read for every connection | read once per pool |
| A connection the pool closes | `Terminate`, then stream shut down | the same, within `LINGER` |
| The refusals in [the connection string](connection-string.md) | done | refused |
