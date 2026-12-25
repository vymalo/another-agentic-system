# Signed requests: the payload

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

The request binding: a UTF-8 JSON object with exactly these five members, written in this order with no whitespace. The signature covers the bytes, so a receiver parses what was signed and needs no canonical form (order is not checked). It must refuse another member, a missing one, a member twice, or a member of another type.

| Member | Type | Value |
|---|---|---|
| `method` | string | `POST`, `GET` or `DELETE` (upper case) |
| `path` | string | The path of the request target as sent: the path of `toolServers[].url`, with a `/` and [the agent's own segment](../config/tools/tool-servers-signed-per-agent.md) after it under `signing.perAgent`, starting with `/`, percent-encoding as sent, no query or fragment (empty is `/`). At most 512 bytes |
| `body_sha256` | string | SHA-256 of the exact body bytes, 64 lower-case hex characters ([the digest](body-digest.md)) |
| `thread` | string | The thread's id: a lower-case hyphenated UUID, 36 characters |
| `owner` | string | The thread's owner: the identity the orchestrator holds (`ToolCtx.owner`, the trimmed, lower-cased e-mail it authenticated), 1 to 320 bytes, compared byte for byte |

`owner` is the person on whose behalf the tool runs, as the orchestrator knows them. It is the orchestrator's assertion, trusted exactly as far as its key ([security](security.md)). It is not the agent, nor whoever asked an agent to ask another: the relay always signs the thread's owner. `thread` identifies the conversation for audit and scoped tools; it is no authorisation input by itself.
