# Model relay (v1): the token

Part of [A2A extension: model relay (v1)](../model-relay-v1.md).

## 3. The token

A thread token as [`thread-tools/v1`](../thread-tools-v1/trying-it.md#the-token) mints it: a compact JWS, HS256, the same key (`THREAD_TOOLS_SECRET`, with `kid` and rotation). The A2A adapter mints it when it sends, and any replica verifies it with no table. Two claims differ:

| Claim | Value |
|---|---|
| `aud` | `"model-relay"`. A thread-tools token does not open the relay, and this one does not open thread-tools |
| `iss`, `sub`, `job`, `agt`, `caller`, `depth`, `jti`, `iat`, `exp` | As for thread-tools: one thread, one caller (`main` or `ask:<n>`), one message |
| `mdls` | Required. The allowed ids (1 to 16, each at most 64 bytes): the configured models the thread owner's roles may use |
| `mdl` | Optional. The person's pick, always one of `mdls`; only on a `main` token |

The token is at most 4 KiB. Its lifetime is `modelRelay.tokenTtlSecs`: default 7200, 60 to 86,400.

Verification follows thread-tools' order: size and shape, header, signature, claims, `iss` and `aud`, time with 30 s of skew. Then `sub` must equal the thread in the path, the thread must exist and the caller must be its agent. Any failure is `401` with `WWW-Authenticate: Bearer error="invalid_token"`, no detail, nothing written, nothing forwarded.
