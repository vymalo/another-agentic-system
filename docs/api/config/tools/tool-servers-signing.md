# toolServers: signed requests, and what is public

| Key | Type, default |
|---|---|
| `toolServers[].signing` | none. Sign **every** request to the server instead of presenting a bearer: [signed tool requests](../../signed-tool-requests-v1.md) is the contract the tool server is written against. **Refused with `bearer`** (a signed server is sent none) and with a `headers` entry named `Tool-Request-Claims`. Each HTTP request, the handshake and the listing included, carries one header binding it to its method, path and body, the thread and the **thread's owner**. Closed: `key`, `audience`, `ttlSecs`, [`perAgent`](tool-servers-signed-per-agent.md) ([ADR 0080](../../../architecture/09-architecture-decisions.md)) |
| `toolServers[].signing.key` | **secret**, required with `signing`: the Ed25519 private key, a PKCS#8 PEM block (`openssl genpkey -algorithm ed25519`), by reference. A value that is not one stops the process (exit 78) naming `toolServers[i].signing.key`, never its text. **One key per server**: the server pins its public half (`kid`: the first 8 bytes of its RFC 9679 thumbprint) |
| `toolServers[].signing.audience` | 1 to 256 bytes of one line, required with `signing`: the name the tool server calls itself, the `aud` of every signed request, compared by exact string equality; by convention its MCP endpoint URL |
| `toolServers[].signing.ttlSecs` | 1 to 60, `30`; how long a signed request lives (`exp - iat`); the contract allows 60 at most and a tool server refuses a longer one |
