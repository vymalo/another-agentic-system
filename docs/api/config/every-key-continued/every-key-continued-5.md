# The orchestrator's configuration file: Every key (continued) (5 of 13)

[All parts](../every-key-continued.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `auth.mode` | `proxy_header` \| `jwt` \| `jwt_or_proxy_header` \| `internal` \| `edge` \| `jwt_or_edge`, `proxy_header` (nothing changes); a mode whose Cargo feature (`auth-jwt`, `auth-header`) is not in the build is refused (78). `internal` authenticates nobody (every request is the one local user, `local@localhost`): it is refused (78, naming the address and the missing authenticator) unless `server.listen` — and `server.internal.listen` and `server.agentListener.listen`, when their sections are there — is a loopback address, refused when `server.environment` is `production`, and it refuses a request whose `Host` is not the address it was bound to or `127.0.0.1`, `[::1]` or `localhost` on its port (**421** `host_not_allowed`: DNS rebinding is what a browser of the same machine can do that a `Host` check stops) | — | now; `internal` and its rules 2026-11-29 ([ADR 0099](../../../architecture/09-architecture-decisions.md) decision 6; the `Host` guard and the second listener by its review) |
