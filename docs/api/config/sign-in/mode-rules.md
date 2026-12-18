# Authentication rules and the token

**Rules** (exit 78, each naming its key):

- `jwt` and `jwt_or_proxy_header` need `auth.jwt`; `proxy_header` refuses it. `auth.devUser` goes only with `proxy_header`.
- **A `production` process refuses `proxy_header` and `internal`.** The default of `server.environment` is `development`. That keeps a file copied into a deployment from starting an unauthenticated server. **Never set `internal` in a deployment's file** ([ADR 0099](../../../architecture/09-architecture-decisions.md) decision 6).
- **`internal` needs a loopback `server.listen`**, and loopback `server.internal.listen` and `server.agentListener.listen` when those sections are there (their defaults `0.0.0.0:8081` and `0.0.0.0:8082` are refused). A file that lists `auth.roles` under `internal` must name one in `auth.defaultRole`.
- A mode needs its Cargo feature. A process that serves no routes (`server.role: worker`) needs no authenticator.
