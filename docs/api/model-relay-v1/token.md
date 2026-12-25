# Model relay: 3. The token

Part of [model relay (v1)](../model-relay-v1.md).

A thread token as [`thread-tools/v1`](../thread-tools-v1/token.md) mints: a compact JWS, HS256, the same key (`THREAD_TOOLS_SECRET`, with `kid` and rotation). The A2A adapter mints it when it sends, and any replica verifies it with no table. The differences:

| Claim | Value |
|---|---|
| `aud` | `"model-relay"`. A thread-tools token does not open the relay and this one does not open thread-tools |
| `iss`, `sub`, `job`, `agt`, `caller`, `depth`, `jti`, `iat`, `exp` | As for thread-tools: one thread, one caller (`main` or `ask:<n>`), one message |
| `mdls` | Required: the ids the token allows (1 to 16, each at most 64 bytes): the configured models the person's roles allowed when they sent the message |
| `mdl` | Optional: the person's pick, one of `mdls`, only on a `main` token |

At most 4 KiB. Lifetime `threadTools.tokenTtlSecs`, default 7200, 60 to 86,400. Verification follows thread-tools' list in order:

1. size and shape, header, signature, claims.
2. `iss` and `aud`, and time with 30 s skew.
3. `sub` equals the path's thread, the thread exists and the caller is its agent.

Any failure is `401` with `WWW-Authenticate: Bearer error="invalid_token"`, no detail, nothing written or forwarded.
