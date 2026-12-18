# The `testkit` feature

| Feature | Default | Effect |
|---|---|---|
| `testkit` | no | `testkit::TestIdp`: a token issuer on `127.0.0.1:<port>` serving its discovery document and JWKS, with RSA 2048, P-256 and Ed25519 keys made once per process (twice: one set published, one not until `publish_unpublished_keys()`); `mint(claims, Signing)` for the tokens the cases need (right ones, `alg: none`, HS256 with a public key as secret, an unpublished key); `set_jwks_down`, `set_discovery_down`; fetch counters. `DpopKey` (P-256 or Ed25519): `jwk()`, `jkt()`, `proof(method, htu, token)`, and `header()`, `claims()`, `sign()` for bad proofs; `TestIdp::bound_token` and `bound_claims` (`cnf.jkt`). For this crate's tests and those of crates authenticating with it |
