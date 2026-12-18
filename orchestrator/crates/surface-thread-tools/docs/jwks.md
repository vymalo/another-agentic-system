# The keys of `identity/v1` (ADR 0064)

`ThreadToolsConfig::with_identity_jwks` mounts `GET /identity/v1/jwks.json` on the machine router: no token; a `Host` that must be on the allowed list (else `421`); `Cache-Control: public, max-age=300`; `application/jwk-set+json`. Without the call the route does not exist. Test: `tests/jwks.rs`.
