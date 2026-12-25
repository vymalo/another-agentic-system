# API at a glance

| Item | What |
|---|---|
| `ThreadToolsKeys::new(current, previous?)` | keys as `SecretString`s of at least `MIN_KEY_BYTES` (32) bytes. The previous key verifies only (rotation) and may not equal the current. `KeyError` says which. `.current_kid()`, `.previous_kid()`; `Debug` shows `kid`s only |
| `Claims { thread, job, agent, caller, depth, message_id, issued_at, expires_at }` | wire names `sub`, `job`, `agt`, `caller`, `depth`, `jti`, `iat`, `exp`, plus `iss` = `orch` and `aud` = `thread-tools`. `.is_well_formed()`: job from 1; `depth` 0 exactly for `main`; `ask:<n>` from 1 at depth 1 or more; non-empty `agt` and `jti` of at most 256 bytes; whole seconds; `exp` not before `iat` |
| `mint(&keys, &claims) -> Result<SecretString, MintError>` | writes the token with the current key |
| `verify(&keys, token, now) -> Result<Claims, TokenError>` | in the contract's order: at most `MAX_TOKEN_BYTES` (2048), three strict base64url segments; header exactly `{alg: HS256, typ: JWT, kid}` (`none` and others refused), `kid` current or previous; the signature in constant time; every claim present, well formed, no other; `iss`, `aud`; `exp` later than now minus `SKEW_SECS` (30), `iat` not later than now plus 30. `TokenError` names the first failure; the endpoint answers all with one `401` |

The issuer: [issuer](issuer.md).

**The model relay** (`relay.rs`, [`model-relay/v1`](../../../../docs/api/model-relay-v1/token.md)). `mint_relay` and `verify_relay` write and read a second kind of token with the same keys. Its audience is `model-relay`, so neither endpoint takes the other's token.
