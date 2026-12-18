# Signed requests: what a tool server must check

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

In this order, each before the next. Failures of 1 to 6 are all `401`, saying nothing about which check failed (the log may). 7 is `403`.

| # | Check | Detail |
|---|---|---|
| 1 | The header | Present exactly once; at most 4096 characters; base64url without padding decodes; no query string and no `Content-Encoding` |
| 2 | The object | `open_claims(resolver, bytes, "application/vnd.vymalo.tool-request.v1+cwt", b"")`: strict parse, the `typ`, the `kid` among the pinned keys, the Ed25519 signature. Pinned keys are Ed25519 only (`alg` -19) |
| 3 | The audience | `aud` equals the server's own audience string |
| 4 | The time | `iat`, `exp`, `cti` all present; `exp - iat <= 60`; `iat <= now + skew`; `now <= exp + skew` |
| 5 | The request | The payload is the five members of [the payload](payload.md); `method` equals the request's; `path` equals the request's path (the server's published path, whatever a proxy rewrites); `body_sha256` equals the SHA-256 of the body received |
| 6 | The `cti` | Not seen before for this `kid`; recorded with expiry `exp + skew` ([replay](replay.md)) |
| 7 | The owner | Map `owner` to the server's own account for that person and apply its own policy. An owner it does not know or may not serve is `403` |

`thread` is available to the tool after 7. On cratestack: [the library calls](cratestack.md). A key holder can name any owner, so give its key no more reach than the orchestrator would get.
