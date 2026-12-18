# Mentions: a mention

Part of [A2A extension: mentions (v1)](../mentions-v1.md).

## 2. A mention

A **reference** is an object with exactly these members:

| Member | Required | Meaning |
|---|---|---|
| `agentId` | yes | The registry's id ([ADR 0022](../../architecture/09-architecture-decisions.md)). **The label is never read as an identity.** An **alias** ([ADR 0049](../../architecture/09-architecture-decisions.md)) is accepted and written as the agent's own id; the label stays what was typed. |
| `label` | yes | The text as it stands in the message: `@` and 1 to 63 more characters, at most 64 UTF-16 code units. |
| `start`, `end` | yes | Where the label sits in `text`, in **UTF-16 code units**, `start` inclusive, `end` exclusive, `0 <= start < end <= length`. |
| `cardUrl` | no | The agent's card URL as the composer saw it. It must equal the registry's, which catches an agent that moved between the list and the send. |

## Offsets are UTF-16 code units

`text[start:end]` in UTF-16 code units is the label. That is what a JavaScript string indexes, and the web composer is the only producer. Code points would need a conversion where a mistake is silent (an emoji before a mention shifts every later offset). Rust reads it with `str::encode_utf16`. It is also the Language Server Protocol's default ([verified](4-what-the-agent-receives.md#verified-and-unverified-2026-10-02)).

- An offset must not fall inside a surrogate pair: refused (422).
- `text-stream/v1` counts UTF-8 bytes because its producers are Rust agents: a different contract for different producers.
