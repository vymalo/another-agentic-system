# The orchestrator's configuration file: toolServers

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### `toolServers`

*Built 2026-10-02 ([ADR 0024](../../architecture/09-architecture-decisions.md), slice 8).* The MCP servers a person may
attach to a conversation, **the deployment's own list**: a person cannot enter a URL here (with [`userToolServers`](usertoolservers.md#usertoolservers) on, a person with `tools.user.add` adds servers of their own on top, ADR 0046). A list of at most 64 servers, in the
order the web shows them; absent or empty, nothing is attachable. The orchestrator will call a server on the agent's behalf
and holds its credentials ([the relay](../thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8), built behind the binary's feature `tool-relay`, on by default); the
application, the API and the log hold only the part that is not secret. Replaces nothing: it has no variable.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `toolServers[].id` | `a-z`, `0-9`, `-`, starting with a letter or a digit, 1 to 31 characters, **unique**; required. What a thread records and the prefix of the server's tools on the thread's endpoint (`<id>__<tool>`): no `_`, so the first `__` is the split | — | now |
| `toolServers[].name` | 1 to 80 characters of one line, not blank; required | — | now |
| `toolServers[].description` | at most 500 characters of one line, none. Shown by the picker, and told to the agent (`attached` of its message) | — | now |
| `toolServers[].url` | `http(s)` URL with a host, **no user name, password, query or fragment** (a credential goes in `bearer` or `headers`); required. An `http` URL with a credential logs a warning at startup, naming the server | — | now |
| `toolServers[].icon` | a `data:` URI, `data:image/(svg+xml\|png\|webp);base64,…`, at most 8 KiB, none. The screen draws it as it is: an icon at a URL is never fetched (open question 38), and the icons the server offers itself are dropped | — | now |
| `toolServers[].bearer` | **secret**, none; sent as `Authorization: Bearer <value>` on the orchestrator's own requests | — | now |
| `toolServers[].headers` | map from a header name to a **secret**, none. A name is letters, digits and `-`; `Authorization` (use `bearer`), `Accept`, `Content-Type`, `Host`, `Mcp-Session-Id`, `Mcp-Protocol-Version` and `Last-Event-ID` are refused, whatever their case, and a name twice that differs only by case is too. A resolved value must be one a header can hold (visible ASCII, no line break) | — | now |
| `toolServers[].tools` | list of the server's own tool names, at least one, none (every tool the relay can expose). Each is `a-z A-Z 0-9 _ -`, not starting with `_`, and `<id>__<tool>` is at most 64 characters | — | now |
| `toolServers[].agents` | list of agent ids, at least one, none (every agent). The agents the server may be attached for: a thread whose agent is not listed cannot attach it (422). With no platform registry the ids must be agents of the agents file (exit 78 otherwise); with one they cannot all be known at startup, and an id that matches no agent is a server nobody is offered | — | now |
| `toolServers[].defaultFor` | list of agent ids, at least one, none (no thread). The agents whose **new threads start with the server attached**, in the first commit, as if the person had picked it: a fork keeps the set it copied and adds none, and the person detaches it like any server. Each id must be one `agents` allows when `agents` is set, without repeats, and with no platform registry an agent of the agents file (exit 78 otherwise). An alias names its agent. **`defaultFor: ["*"]` means every agent**, those a platform registry adds later and a person's own agent included, still only the ones `agents` allows (it can sit with `agents` and without it); `*` stands alone and is refused beside an id (exit 78), and it needs no agent of the agents file. A new thread of any agent that is allowed gets the server; a child session starts with no thread server of its own, and an agent asked from a thread is offered the servers attached to that thread that it may use, and its tools say `eager` when `defaultFor` covers it (the default is applied once, when a thread is created, and an explicit list of servers in the first message adds to it: it cannot cancel it, the person detaches afterwards). Each tool of the server says `loading: "eager"` to those agents (`thread-tools/v1`), so an agent that starts lean keeps it in its first request beside its tool loader ([the `_meta` table](../thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8)) | — | now |
| `toolServers[].timeoutSecs` | 1 to 600, `120`; the longest one call may take | — | now |
| `toolServers[].protocol` | `legacy` \| `2026-07-28`, `legacy`. The MCP revision the server speaks, which decides how a session opens. `legacy` opens with `initialize` and `notifications/initialized`, as every server did before. `2026-07-28` opens with **`server/discover`**, offers that revision only, and **never falls back to `initialize`**: a server that is not one is an error (`Protocol`), not a different conversation than the one configured. A server that speaks only `2026-07-28` (a cratestack MCP endpoint at 0.17) refuses `initialize`, so it needs this. Any other value is refused naming the key. *Verified 2026-11-29:* `rmcp` 3.9.0 has it (`ClientLifecycleMode::Discover`, `ClientServiceExt::serve_with_lifecycle`) | — | now ([ADR 0080](../../architecture/09-architecture-decisions.md)) |
| `toolServers[].signing` | none. Sign **every** request to the server instead of presenting a bearer: [`signed-tool-requests-v1.md`](../signed-tool-requests-v1.md) is the contract the tool server is written against. **Refused together with `bearer`** (a signed server is sent none), and with a `headers` entry named `Tool-Request-Claims`. Each HTTP request, the handshake and the listing included, carries one header that binds it to its method, path and body, to the thread, and to the **thread's owner**. Closed: `key`, `audience`, `ttlSecs` | — | now (ADR 0080) |
| `toolServers[].signing.key` | **secret**, required with `signing`. The Ed25519 private key the requests are signed with, a PKCS#8 PEM block (`openssl genpkey -algorithm ed25519`), by reference. A value that is not one stops the process at startup (exit 78), naming `toolServers[i].signing.key` and never its text. **One key per server**: the server pins its public half (`kid`: the first 8 bytes of its RFC 9679 thumbprint) | — | now |
| `toolServers[].signing.audience` | 1 to 256 bytes of one line, required with `signing`. The name the tool server calls itself: the `aud` of every signed request, compared by exact string equality. By convention the URL of its MCP endpoint | — | now |
| `toolServers[].signing.ttlSecs` | 1 to 60, `30`. How long a signed request lives (`exp - iat`). The contract allows 60 seconds at most, and a tool server refuses an object that lives longer | — | now |

A server's `signing.key` is a secret of the contract too, by the same rules.
It is a reference, resolved at startup, and `--print-config` prints it as the reference.
It is **the nineteenth in the schema**, counting the ones that later changes added:

* the run routes' `server.internal.token` and `server.internal.agents` (ADR 0084);
* `secrets.openbao.token`, the twentieth;
* `server.internal.meter` (ADR 0108), the twenty-first;
* `server.internal.injector` (ADR 0084, amended 2026-11-30), the twenty-second.

The test `the_secrets_are_the_thirty_the_contract_names` keeps the list, and it is the authority.
A server's `bearer` and each of its `headers` are two of the **fourteen** secrets of the contract.
They are the ten of ADR 0032, the two here and the two of `sharing`.
Each is a reference, resolved at startup. An error names the key and the variable or path, never a value. `--print-config` prints the reference.
The public part of each server is what reaches the application: `id`, `name`, `description`, `icon`, `tools`, `agents`, `defaultFor` and the timeout.
`GET /api/tool-servers` shows the first four and `agents`, never the URL, a header or a credential.
A server the deployment stops listing stays attached to the threads that have it, and the thread keeps its attachments.
Their agents are no longer told of it, and a person can detach it.

### Authentication

```yaml [orchestrator.yaml]
server:
  environment: production
auth:
  mode: jwt
  jwt:
    issuer: https://idp.example/realms/main
    audiences: [oauth2-proxy-client-id]
    userClaim: email                    # the default: keeps the threads that exist
    rolesClaim: realm_access.roles      # optional
```

A deployment whose own BFF authenticates to the orchestrator presents the BFF's token rather than oauth2-proxy's ID token: it
sets `userClaim: sub` — the person is the token's subject — and an audience that names this API, for example
`audiences: [orchestrator]`. The claim is read exactly as above: `sub` must be text that is not blank and has no control
character. The chart's `tests/bff-only.values.yaml` is such a deployment ([`deploy/chart/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/readme/bff-only.md)).

- **`proxy_header`** (the default) trusts `X-Auth-Request-Email` and `auth.devUser`: safe only behind a proxy that strips
  client-supplied copies. **`jwt`** validates the `Authorization: Bearer` token oauth2-proxy forwards (the ID token by
  default; its `aud` is oauth2-proxy's client id) or a client's own token, and reads no header. **`jwt_or_proxy_header`**
  takes the token when the request has one (and a refused token is never reconsidered as the header) and the header when
  it has not: one release of migration. **`internal`** authenticates nobody: every request — with a token, with the
  identity header, with nothing — is the one local user, `local@localhost`, with the default role. It is the mode of the
  local profile (`--profile local`, above) and of nothing else, and because the loopback socket is not a credential (a
  browser on the same machine reaches it from a page of a foreign origin through DNS rebinding) the API also refuses a
  request whose `Host` is not the address it was bound to or a loopback name of its port: `421 host_not_allowed`.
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
    ([ADR 0099](../../architecture/09-architecture-decisions.md) decision 6).
  - A file that lists `auth.roles` under `internal` must name one in `auth.defaultRole` (the `auth.roles` row of
    [Every key](every-key.md#every-key)).
- **The token** must be signed with RS256, RS384, ES256 or EdDSA by a key of the issuer's JWKS, and carry `iss` equal to
  `issuer` (one text, not a list), one of `audiences` in `aud`, `exp` and `iat`; 60 seconds of leeway; `email_verified`
  must not be `false`. The user is `userClaim`, trimmed and lower-cased; blank, or with a control character (Unicode Cc: U+0000–U+001F, U+007F–U+009F), it is no user.
  A token with several of these wrong is refused for the first in the order `exp`, `nbf`, `iss`, `aud`, `iat`, `email_verified`, the user. A
  key of the issuer is read as the numbers it holds (a leading zero cut or covered by a sign byte does not make it unusable),
  and every key under the token's `kid` is tried. See [ADR 0033](../../architecture/09-architecture-decisions.md)
  for the key cache (10 minutes; an unknown `kid` at most once in 30 seconds; an hour of grace) and what is bounded.
- **Responses:** 401 with `WWW-Authenticate: Bearer` for no token or a refused one; **503** with `Retry-After` while the
  issuer's keys cannot be fetched; `/readyz` is 503 until they have been fetched.
- **DPoP (`auth.dpop`, [ADR 0054](../../architecture/09-architecture-decisions.md), RFC 9449)**, off
  by default, and then the `DPoP` scheme is refused and a bearer is exactly what it was. When set, a request may carry
  `Authorization: DPoP <token>` and exactly one `DPoP` proof: `typ` `dpop+jwt`, `ES256` or `EdDSA`, signed by the public `jwk`
  of its header (a key with a private member is refused), `htm` the method, `htu` (without query and fragment) one of
  `publicOrigins` and the request's path, `iat` within `maxAgeSeconds` past and `futureSkewSeconds` ahead, a `jti` not seen
  within that window, and `ath` the token's hash. The token is validated as a bearer is **and** its `cnf.jkt` must be the
  RFC 7638 thumbprint of the proof's key. **A token that carries `cnf` sent as `Bearer` is refused**, and so is a `DPoP`
  request whose token has none. The `jti`s are remembered **in the memory of the process** (at most 100 000): a deployment
  of several processes accepts a replayed proof once per process within the window (the chart runs one). A refusal is 401
  with `WWW-Authenticate: DPoP error="invalid_dpop_proof", algs="ES256 EdDSA"` (the proof) or `DPoP error="invalid_token",
  algs="ES256 EdDSA"` (the token, its binding, a bound token sent as a bearer); with DPoP on, a request with no credential
  is told both `Bearer realm="orchestrator"` and `DPoP algs="ES256 EdDSA"`. The edge in front must pass `Authorization` and
  `DPoP` through unchanged; the stream of a DPoP request ends with its token as a bearer's does.
- **Browser sign-in (`auth.browser`, ADR 0054):** the web is a public OAuth client of the issuer and signs in itself; the
  orchestrator says how, at the public route `GET /api/public/auth`, `{ "issuer": <auth.jwt.issuer>, "clientId", "scope" }`
  (no identity, the public routes' rate limit, `Cache-Control: no-store`), and answers **404** when it is absent, which is
  the web of before (the edge's cookie).

```yaml [orchestrator.yaml]
auth:
  mode: jwt
  jwt: { issuer: https://idp.example/realms/main, audiences: [another-agentic], rolesClaim: agentic_roles }
  dpop:
    publicOrigins: [https://chat.example.com]
    maxAgeSeconds: 60                   # the default
    futureSkewSeconds: 5                # the default
  browser:
    clientId: another-agentic-web
    scope: openid email profile offline_access   # the default
```
- **A worked example** is the dev stack (S16): [`dev/orchestrator.yaml`](../../../dev/orchestrator.yaml) runs `jwt` against a mock issuer
  (`issuer: http://mock-oidc:8080`, `audiences: [dev-chat]`, `rolesClaim: roles`, `server.environment: development` because the issuer is plain http) behind a
  real oauth2-proxy, with the roles `user`, `admin` and `chat-only` ([`dev/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/dev/README.md#sign-in-a-mock-issuer-and-oauth2-proxy)).
