# Signed requests to a tool server (v1): Time, part 3

Part 3 of [Signed requests to a tool server (v1): Time](time.md).

| # | Check | Detail |
|---|---|---|
| 1 | The header | present exactly once; at most 4096 characters; base64url without padding decodes; the request has no query string and no `Content-Encoding` |
| 2 | The object | `open_claims(resolver, bytes, "application/vnd.vymalo.tool-request.v1+cwt", b"")`: the strict parse, the `typ`, the `kid` found among the **pinned** keys, the Ed25519 signature. The pinned keys are Ed25519 only (`alg` -19) |
| 3 | The audience | `aud` equals the server's own audience string |
| 4 | The time | `iat`, `exp` and `cti` are all present; `exp - iat <= 60`; `iat <= now + skew`; `now <= exp + skew` |
| 5 | The request | the payload is the five members of [the payload](../signed-tool-requests-v1.md#the-payload-the-request-binding); `method` equals the request's method; `path` equals the request's path (against the path the server publishes, which is the path in the URL it gave the orchestrator, however a proxy in front of it rewrites); `body_sha256` equals the SHA-256 of the body bytes received |
| 6 | The `cti` | not seen before for this `kid`; recorded with the expiry `exp + skew` ([Replay](time-2.md#replay)) |

Next: [part 4](time-4.md).
