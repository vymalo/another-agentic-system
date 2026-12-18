# The orchestrator's configuration file: toolServers (6 of 15)

[All parts](../toolservers.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `toolServers[].signing` | none. Sign **every** request to the server instead of presenting a bearer: [`signed-tool-requests-v1.md`](../../signed-tool-requests-v1.md) is the contract the tool server is written against. **Refused together with `bearer`** (a signed server is sent none), and with a `headers` entry named `Tool-Request-Claims`. Each HTTP request, the handshake and the listing included, carries one header that binds it to its method, path and body, to the thread, and to the **thread's owner**. Closed: `key`, `audience`, `ttlSecs` | — | now (ADR 0080) |
| `toolServers[].signing.key` | **secret**, required with `signing`. The Ed25519 private key the requests are signed with, a PKCS#8 PEM block (`openssl genpkey -algorithm ed25519`), by reference. A value that is not one stops the process at startup (exit 78), naming `toolServers[i].signing.key` and never its text. **One key per server**: the server pins its public half (`kid`: the first 8 bytes of its RFC 9679 thumbprint) | — | now |
| `toolServers[].signing.audience` | 1 to 256 bytes of one line, required with `signing`. The name the tool server calls itself: the `aud` of every signed request, compared by exact string equality. By convention the URL of its MCP endpoint | — | now |
