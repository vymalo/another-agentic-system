# TLS

rustls on aws-lc-rs, the Mozilla roots (`webpki-roots`) and `sslrootcert` (a PEM file, or the PEM itself), as sqlx's `tls-rustls-aws-lc-rs`. Every connection uses the mode below, whatever `config_mut` did to the configuration's `sslmode`.

| `sslmode` | TLS | The server's certificate |
|---|---|---|
| `disable`, `allow` | none | |
| `prefer` (default) | when offered | not checked (the handshake's signature is) |
| `require` | always | not checked |
| `verify-ca` | always | chain to a root, not name |
| `verify-full` | always | chain and name |

`sslrootcert` is read once per pool, so a rotated CA needs a restart.
