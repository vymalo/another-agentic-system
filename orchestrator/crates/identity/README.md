# orch-identity

The signed assertion of who the person is ([`identity/v1`](../../../docs/api/person-v1.md), ADR 0064): an EdDSA JWS. The A2A adapter mints it when it sends to an agent whose live card lists the extension. The crate also holds the JWKS that publishes the keys and a reference verifier. **Pure**: no I/O, no async, no clock (every function needing "now" takes it), so tests pin the exact bytes.

Depends on [`orch-core`](../core/README.md) for `IdentityGrant`, `aws-lc-rs` (Ed25519, the process's one crypto backend), `hmac`, `sha2` (the pseudonym), `base64`, `jiff`, `secrecy`, `serde`, `url`. Used by [`orch-agent-a2a`](../agent-a2a/README.md) (mints), [`orch-surface-thread-tools`](../surface-thread-tools/README.md) (JWKS) and the binary (builds the issuer from `person`). The thread token's keys are not reused (HS256, a shared secret a JWKS cannot publish).

The assertion never enters the event log, the outbox or a log line. `Assertion` prints `[redacted]`; `IdentityGrant` prints neither owner nor link; keys print only their `kid`.

- [The assertion's format](docs/format.md)
- [API at a glance](docs/api.md), [verifiers and renewal](docs/verify.md)
- [Tests](docs/tests.md)
