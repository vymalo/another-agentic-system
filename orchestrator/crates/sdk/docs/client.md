# Client options

- **Signing in.** Attach a request authorizer to the `CratestackClient` before building the client (`with_request_authorizer`). `public::client::Client` needs none.
- **Where.** The server ([`orch-rpc`](../../rpc/README.md)) serves `chat` at `<origin>/rpc/...` and `public` at `<origin>/public/rpc/...`, so a `public` client's base URL is `<origin>/public`.
- **Compact keys.** `Client::with_compact_keys(runtime)` instead of `Client::new(runtime)` turns on compact field keys (smaller payloads). The schemas carry no switch: it is the caller's choice.
- **Another transport.** A host with its own transport (the embedded app, a test) can use it once CrateStack's transport seam is released ([ADR 0025](../../../../docs/architecture/09-architecture-decisions.md)). Until then the client sends over HTTP.
