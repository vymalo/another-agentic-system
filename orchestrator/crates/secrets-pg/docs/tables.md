# The table

`migrations/0001_user_secrets.sql`: one table, one sequence.

| Column | |
|---|---|
| `owner`, `server` | the key: the person (`UserId`, a lower-cased e-mail) and the `SecretServer` text (`u-abcdefghij`; `link:github` for a link (ADR 0064); either with `#flow` for a pending flow). Primary key `(owner, server)` |
| `version` | the last version given, from the sequence `user_secret_versions` |
| `v`, `kid`, `nonce`, `ciphertext` | the envelope: format (1), the sealing key's id, 96 random bits, ciphertext plus 128-bit tag. Checks: `nonce` 12 bytes, `ciphertext` at least 16 |
| `updated` | when the material last changed (`clock_timestamp()`); `rewrap` does not touch it |

An index on `kid` serves `rewrap` and `SELECT kid, count(*) FROM user_secrets GROUP BY kid`, which shows how far a rotation is.
