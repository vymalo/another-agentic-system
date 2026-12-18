# Signed tool requests (v1): the payload

Part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

## The request binding

A UTF-8 JSON object with **exactly these five members, in this order, no whitespace**. The signature covers the bytes, so a receiver parses what was signed and needs no canonical form. It **must** refuse another member, a missing one, a repeat, or a wrong type.

| Member | Value |
|---|---|
| `method` | `POST`, `GET` or `DELETE`, upper case |
| `path` | The request target's path as sent: that of `toolServers[].url`, starting `/`, percent-encoding as sent, no query or fragment (empty is `/`), at most 512 bytes |
| `body_sha256` | SHA-256 of the **exact body bytes**, 64 lower-case hex characters |
| `thread` | The thread id: a lower-case hyphenated UUID, 36 characters |
| `owner` | The thread's owner as the orchestrator holds it (`ToolCtx.owner`: the trimmed, lower-cased e-mail it authenticated), 1 to 320 bytes, compared byte for byte |

`owner` is the person the tool runs for, as the orchestrator asserts. The server trusts it exactly as far as it trusts the key. It is not the agent, nor whoever asked one agent to ask another: the relay always signs the thread's owner. `thread` serves audit and tools scoped to one conversation; it is not an authorisation input by itself.
