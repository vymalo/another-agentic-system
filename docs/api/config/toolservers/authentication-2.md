# The orchestrator's configuration file: toolServers (10 of 15)

[All parts](../toolservers.md)

- **`proxy_header`** (the default) trusts `X-Auth-Request-Email` and `auth.devUser`: safe only behind a proxy that strips
  client-supplied copies. **`jwt`** validates the `Authorization: Bearer` token oauth2-proxy forwards (the ID token by
  default; its `aud` is oauth2-proxy's client id) or a client's own token, and reads no header. **`jwt_or_proxy_header`**
  takes the token when the request has one (and a refused token is never reconsidered as the header) and the header when
  it has not: one release of migration. **`internal`** authenticates nobody: every request — with a token, with the
  identity header, with nothing — is the one local user, `local@localhost`, with the default role. It is the mode of the
  local profile (`--profile local`, above) and of nothing else, and because the loopback socket is not a credential (a
  browser on the same machine reaches it from a page of a foreign origin through DNS rebinding) the API also refuses a
  request whose `Host` is not the address it was bound to or a loopback name of its port: `421 host_not_allowed`.
