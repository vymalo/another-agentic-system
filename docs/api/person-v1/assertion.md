# Identity (v1): the assertion

Part of [A2A extension: identity (v1)](../person-v1.md). A compact JWS with header `{"alg":"EdDSA","typ":"person+jwt","kid":"<id>"}` and an Ed25519 signature. An agent refuses any other `alg` or `typ`, and any `kid` not in the keys.

| Claim | Meaning |
|---|---|
| `iss` | The orchestrator's address, `person.issuer`. Keys are at `{iss}/identity/v1/jwks.json` |
| `aud` | The agent's card URL. Refuse one made for another card |
| `sub` | The pseudonym, 43 characters of base64url |
| `thr`, `job` | The thread id and the job number in it |
| `caller`, `depth` | `main` and 0 for the addressed agent; `ask:<n>` and the ask depth for an agent asked by another |
| `jti` | The message id: one assertion per message |
| `iat`, `exp` | Seconds since the epoch. `exp - iat` is `person.assertionTtlSecs`, 300 by default |
| `links` | Optional: only `links.github` |
| `project` | Optional: [the project](project.md) the message belongs to |
| `memory` | Optional, never beside `project`: [what the run may do](../memory-v1/learning.md#the-claim) with the agent's memory of the person |

An agent accepts an assertion from 30 s before `iat` to 29 s after `exp`, remembers `jti` until then and refuses a second use.

`links.github` is `{"state":"linked","id":<number>,"login":"<name>"}` or `{"state":"needs_relink"}`. It is present only when four things hold. The person linked an account, the card asks for `github`, the deployment names the agent with `claims: [github]`, and the message carries a person. An agent never told "linked" or "needs_relink" must not assume "never linked".

The `sub` claim is [the pseudonym](pseudonym.md).
