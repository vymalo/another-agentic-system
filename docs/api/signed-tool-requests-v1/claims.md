# Signed requests: the claims

Part of [the claim object](claim-object.md).

| Claim | Where | Type | Value |
|---|---|---|---|
| **`iss`** | Protected `kid` (label 4) | 8 bytes | The first 8 bytes of the [RFC 9679](https://www.rfc-editor.org/rfc/rfc9679) COSE key thumbprint (SHA-256) of the orchestrator's Ed25519 public key. The server pins the public key; `kid` is how it finds it |
| `aud` | CWT claim 3 | text, 1-256 bytes | The audience configured for this server (`toolServers[].signing.audience`), compared by exact equality. By convention the URL of its MCP endpoint |
| `iat` | CWT claim 6 | uint | The orchestrator's clock when it signed, whole seconds since the epoch |
| `exp` | CWT claim 4 | uint | `iat` plus the lifetime: at most 60 seconds, 30 by default (`toolServers[].signing.ttlSecs`) |
| `cti` | CWT claim 7 | 16 bytes | Fresh, random, unique per HTTP request (the OS random source) |
| `typ` | Protected label 16 | text | Exactly `application/vnd.vymalo.tool-request.v1+cwt`. An incompatible change is a new `typ` (`…v2+cwt`), never an edit |

**There is no separate `iss` claim, on purpose.** `cratestack-cose` accepts only `aud`, `exp`, `iat` and `cti` in the CWT claims and refuses any other label, so an `iss` would make every object `Malformed`. The issuer is the key: `kid` names the key the server pinned, and a signature that verifies under it is a statement by its holder. Put no second issuer name in the payload: two names for one thing can disagree.
