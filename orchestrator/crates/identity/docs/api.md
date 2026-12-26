# API at a glance

| Item | What |
|---|---|
| `SigningKey::from_pkcs8_pem(kid, pem)`, `from_seed(kid, seed)` | an Ed25519 key published as `kid` (1 to 64 characters of `A-Za-z0-9._-`). `KeyError` names the failed step, never the text |
| `IdentityKeys::new(current, previous)` | the signing key and previous ones that stay published until the longest assertion they signed has expired; a repeated `kid` is refused. `.jwks_json()` is the public set, current first |
| `SubjectKey::new(key)`, `.subject(agent, owner)` | the pseudonym key (at least 32 bytes); `base64url(HMAC-SHA-256(key, "identity/v1" 0x00 agent 0x00 owner))`, 43 characters: per agent, never the e-mail |
| `IdentityIssuer::new(keys, subject, issuer, ttl)` | `issuer` is `iss` (http or https, a host, no credentials, query, fragment or trailing slash); `ttl` whole seconds from `MIN_TTL_SECS` 60 to `MAX_TTL_SECS` 3600 (`DEFAULT_TTL_SECS` 300) |
| `issuer.assertion(&grant, audience, message_id, with_links, now)` | the `Assertion { token, expires_at }`. `links` only when `with_links` and the grant carries a link; `project` whenever the grant carries one. A grant whose fields disagree is never minted |

Verifiers and renewal: [verify](verify.md).
