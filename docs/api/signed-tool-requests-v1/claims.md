# Signed tool requests (v1): the claims

Part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md); the layout is on [the header page](header.md).

| Claim | Where | Value |
|---|---|---|
| `iss` | `kid` (label 4), 8 bytes | The first 8 bytes of the [RFC 9679](https://www.rfc-editor.org/rfc/rfc9679) SHA-256 thumbprint of the orchestrator's Ed25519 public key. The server **pins the key**; `kid` finds it |
| `aud` | CWT 3, text 1 to 256 bytes | `toolServers[].signing.audience`, compared byte for byte. By convention the URL of the server's MCP endpoint |
| `iat` | CWT 6, uint | The orchestrator's clock when it signed, whole seconds since the epoch |
| `exp` | CWT 4, uint | `iat` plus `toolServers[].signing.ttlSecs`: **at most 60 s**, 30 by default |
| `cti` | CWT 7, 16 bytes | Fresh random, unique per HTTP request |
| `typ` | label 16, text | Exactly `application/vnd.vymalo.tool-request.v1+cwt`. An incompatible change is a new `typ` (`…v2+cwt`), never an edit |

**There is no separate `iss` claim, on purpose.** `cratestack-cose` accepts only `aud`, `exp`, `iat` and `cti` as CWT claims and refuses any other label, so an `iss` would make every object `Malformed`. The issuer *is* the key: a signature that verifies under a pinned key is a statement by its holder. Put no second issuer name in the payload.
