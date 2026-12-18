# The `person` section (ADR 0064)

`Config.person` holds the issuer, the subject key, the signing keys (1 to 8, one current), the lifetime (60 to 3600 s) and each agent's claims. Rules: `Checker::person`. It needs `threadTools`.

- The issuer is a base URL with no trailing slash. Key ids are unique.
- The subject key is at least 32 bytes and not another purpose's key. Each signing key is a PKCS#8 PEM block. `Secrets.person_subject_key` and `person_signing_keys` hold the resolved values.
- An agent may have a `leaseKey`: a secret of at least 32 bytes, never equal to another key of the file or another agent's. It needs `links.github`. `Secrets.person_lease_keys` holds them by agent id.

## `links.github` lease settings

| Key | Range (default) |
|---|---|
| `leaseTtlSecs` | 60 to 3600 (600) |
| `leaseRenewMaxSecs` | 0 to 86400 (14400); 0 turns renewal off |
| `leaseRatePerMinute` | 1 to 600 (30) |
| `leaseRateLimit.backend` | `memory` (default), `postgres` or `redis` |
| `leaseRateLimit.redis` | only with `redis`: a URL by reference, `cluster`, `caFile`, `prefix` (`Secrets.lease_rate_limit_redis_url`) |

Tests: `tests/person.rs` lists each refusal.
