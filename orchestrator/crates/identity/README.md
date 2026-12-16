# orch-identity

The signed assertion of who the person is ([`identity/v1`](../../../docs/api/person-v1.md), ADR 0064). It is an EdDSA JWS.
The A2A adapter mints it when it sends to an agent whose live card lists the extension. The crate also holds the JWKS
that publishes the keys and a reference verifier. **Pure**: no I/O, no async, no clock (every function that needs "now" takes it), so the
tests pin the exact bytes of an assertion.

## Where it sits

Depends on [`orch-core`](../core/README.md) for `IdentityGrant`, the non-secret part that travels on the send request. It also uses
`aws-lc-rs` (Ed25519, the one crypto backend of the process), `hmac` and `sha2` (the pseudonym), `base64`, `jiff`,
`secrecy`, `serde` and `url`. Used by [`orch-agent-a2a`](../agent-a2a/README.md) (it mints), by
[`orch-surface-thread-tools`](../surface-thread-tools/README.md) (it serves the JWKS) and by the binary (it builds the
issuer from the `person` section). The thread token's keys are **not** reused: that token is HS256, one shared secret,
and a JWKS cannot publish it.

The assertion never enters the event log, the outbox or a log line. `Assertion` prints `[redacted]`. `IdentityGrant`
prints neither the owner nor the link. The keys print only their `kid`.

## API at a glance

| Item | What |
|---|---|
| `SigningKey::from_pkcs8_pem(kid, pem)`, `from_seed(kid, seed)` | an Ed25519 key published as `kid` (1 to 64 characters of `A-Za-z0-9._-`). `KeyError` says which step failed and never shows the text |
| `IdentityKeys::new(current, previous)` | the signing key and the previous ones that stay published until the longest assertion they signed has expired; a repeated `kid` is refused. `.jwks_json()` is the public set, current key first |
| `SubjectKey::new(key)`, `.subject(agent, owner)` | the key of the pseudonym (at least 32 bytes) and `base64url(HMAC-SHA-256(key, "identity/v1" 0x00 agent 0x00 owner))`, 43 characters: per agent, never the e-mail |
| `IdentityIssuer::new(keys, subject, issuer, ttl)` | `issuer` is `iss` (http or https, a host, no credentials, query, fragment or trailing slash); `ttl` is whole seconds from `MIN_TTL_SECS` 60 to `MAX_TTL_SECS` 3,600 (`DEFAULT_TTL_SECS` is 300) |
| `issuer.assertion(&grant, audience, message_id, with_links, now)` | the `Assertion { token, expires_at }` of a message. `links` is written only when `with_links` and the grant carries a link. A grant whose fields disagree is never minted |
| `mint(&key, &claims)`, `Claims`, `Links`, `GithubLink` | the lower level: the claims in the contract's order, `Claims::is_well_formed` |
| `issuer.verify_own(token, now)`, `verify_as_issuer(&keys, token, issuer, now)` | the verifier for the orchestrator itself, which signed the assertion and does not know the card URL of the agent that presents it: the same checks in the same order, **but `aud`**. The lease route binds the assertion to the agent by the pseudonym `issuer.subject(agent, owner)` |
| `issuer.renewal(&claims)`, `issuer.verify_renewal(token, now)`, `RenewalClaims`, `mint_renewal`, `verify_renewal` | the renewal handle of a lease (draft ADR 0064 amendment): an EdDSA JWS signed with the same keys, `typ` `lease-renewal+jwt`, claims `iss sub thr job caller depth ori iat exp`. It is never read as an assertion, nor the reverse. `exp` is the end of its lease, with no skew |
| `PublicKeys::from_jwks(json)`, `verify(&keys, token, Expect { issuer, audience }, now)` | the reference verifier. Ed25519 keys only (any other type is left out of the set); the checks in the contract's order; `AssertionError` names the first that fails. It does not look at `jti` or `thr`: the agent compares them with the message |

## The assertion

```text
header  {"alg":"EdDSA","typ":"person+jwt","kid":"<kid>"}
claims  {"iss":"<issuer>","aud":"<card URL>","sub":"<pseudonym>","thr":"<thread>","job":<n>,
         "caller":"main"|"ask:<n>","depth":<0..255>,"jti":"<A2A message id>","iat":<s>,"exp":<s>,
         "links":{"github":{"state":"linked","id":<n>,"login":"<login>"}|{"state":"needs_relink"}}}
token   base64url(header) "." base64url(claims) "." base64url(Ed25519(first two segments))
```

`links` is left out unless the person linked an account, the agent's card asks for it and the deployment names the
agent. Base64url is the strict unpadded alphabet. An assertion is read from 30 seconds before `iat` to 29 after `exp`.

## Tests

`cargo test -p orch-identity`:

* `tests/vectors.rs` holds the **known-answer vectors**. A fixed seed, key, claims and time give an exact assertion and
  JWKS. Python (`cryptography` and `hmac`, 2026-12-10) computed them with no code shared with this crate. They are
  written in [`docs/api/person-v1.md`](../../../docs/api/person-v1.md#known-answer-vectors).
  The file also pins the pseudonym and refuses every header a forger could write. That covers `none`, `HS256`,
  another `typ`, extra members, a missing `kid` and a key outside the set.
  It checks the boundaries of the lifetime. It refuses claims that disagree or carry another member, even when signed.
  A JWKS with a key of another type leaves that key out. `Debug` never shows a key or a token.
* `tests/properties.rs` (proptest) checks four things. What is minted reads back. No one-character change is accepted.
  Another key never reads an assertion. Garbage is refused without a panic.
