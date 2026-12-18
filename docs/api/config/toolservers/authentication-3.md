# The orchestrator's configuration file: toolServers (11 of 15)

[All parts](../toolservers.md)

- **Rules** (exit 78, each naming its key):
  - `jwt` and `jwt_or_proxy_header` need `auth.jwt`, and `proxy_header` refuses it (a key that does nothing is an error).
  - `auth.devUser` goes only with `proxy_header`.
  - **A `production` process refuses `proxy_header`.**
  - A mode needs its Cargo feature. A process that serves no routes (`server.role: worker`) needs no authenticator.
  - **`internal` needs a loopback `server.listen`.** The message names the address and the missing authenticator, and
    never a value of a secret. **`server.internal.listen` and `server.agentListener.listen` must be loopback too** when
    their sections are there, so their defaults, `0.0.0.0:8081` and `0.0.0.0:8082`, are refused.
  - **A `production` process refuses `internal`.** The default of `server.environment` is `development`, so that key is
    what keeps a file copied into a deployment from starting an unauthenticated server. **Never set this mode in a
    deployment's file.** It is the only unauthenticated listener this process serves
    ([ADR 0099](../../../architecture/09-architecture-decisions.md) decision 6).
  - A file that lists `auth.roles` under `internal` must name one in `auth.defaultRole` (the `auth.roles` row of
    [Every key](../every-key/every-key.md#every-key)).
