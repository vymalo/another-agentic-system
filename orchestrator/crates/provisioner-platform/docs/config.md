# Configuration and credentials

`PlatformConfig::new(url, token)` presents a fixed token. `PlatformConfig::with_credentials(url, credentials)` presents what a [`PlatformCredentials`](../../ports/src/platform_credentials.rs) gives, **asked before every request and never kept**. Defaults: 5 s per request, 120 s to be ready, polled every 2 s. The token needs `platform:agents.own`.

A credentials error is `Refused` (the issuer refused the orchestrator) or `Unavailable` (unreachable); neither holds a token, secret or URL.

Adapters of the port here:

- `StaticCredentials`: one token.
- `OidcClientCredentials`: the development adapter. OAuth `client_credentials` against a token endpoint with the local stack's `mock-oidc` extension parameters (`user`, `audience`, `roles`); the token is cached until 30 s before expiry.

**Two modes, chosen when built, never switched, never a fallback** (`PlatformConfig.auth`, a `PlatformAuth`): `Bearer` (above) and `ClientCertificate`: see [certificate mode](cert-mode.md). `PlatformConfig.credentials` became `.auth`; `new` and `with_credentials` still build `Bearer`.

`with_server_ca_pem(pem)` adds the listener's private authority to the roots (both modes). An unreadable CA is `BuildError::BadServerCa`.
