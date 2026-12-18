# orch-secrets-openbao

`SecretStore` (ADR 0046, ADR 0009) in a self-hosted OpenBao or Vault KV v2 mount. The Postgres sealed store (`orch-secrets-pg`) stays the local and test adapter.

| Call | Does |
|---|---|
| `put` | plain KV write; KV numbers writers of a path as they land |
| `get` | read; 404 or a tombstone is `None` |
| `delete` | writes a tombstone version, then destroys the older ones; idempotent |
| `rotate` | KV write with `cas` = expected version; a moved path is `Conflict` |

Versions are KV's own and never reset (the adapter never deletes a path's metadata), so a version is not given twice across a `delete`. A path is named `sha256(owner, server)`; the same hash is stored in the secret and checked on read. Errors hold a status code at most: no URL, path, token, owner or material.

`OpenBaoConfig` has `address`, `mount`, `prefix`, `token`, `timeout` and `ca_pem`. `ca_pem` adds PEM certificates to the system roots; a non-PEM bundle is `Unavailable` with no text of it. The binary builds it from `secrets.store: openbao` ([config](../../../docs/api/config/every-key-continued-2/every-key-continued-11.md#secrets)), the prefix fixed to `orchestrator` and the timeout to 10 s.

- [Tests and status](docs/tests.md)
