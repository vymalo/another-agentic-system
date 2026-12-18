# Thread tools: the token

Part of [thread tools (v1)](../thread-tools-v1.md).

A JWS in compact form, HS256, three base64url segments without padding.

**Header** (exactly this; another `alg` or `typ`, `none` included, is refused): `{"alg": "HS256", "typ": "JWT", "kid": "<first 16 hex characters of SHA-256(the key)>"}`

| Claim | Value | Meaning |
|---|---|---|
| `iss` | `"orch"` | Checked |
| `aud` | `"thread-tools"` | Checked |
| `sub` | The thread id (UUID) | The one thread the token opens; equals `{threadId}` in the path |
| `job` | Integer, from 1 | The job the message belongs to ([ADR 0020](../../architecture/09-architecture-decisions.md)); `get_ui_catalog` does not read it |
| `agt` | String | The agent the token was minted for |
| `caller` | `"main"` or `"ask:<n>"` | The thread's addressed agent, or the n-th asked agent of the job, n from 1 ([ADR 0026](../../architecture/09-architecture-decisions.md)). A closed set |
| `depth` | Integer, 0 to 255 | 0 for `main`; for an asked agent, its depth in the chain of asks |
| `jti` | String | The A2A message id the token was minted for: one token per message |
| `iat`, `exp` | Seconds since the epoch | Minted by the orchestrator's clock; `iat` plus the lifetime |

More: [lifetime, minting and rotation](token-lifetime.md).

[Verification](token-verification.md) and [known-answer vectors](token-vectors.md).
