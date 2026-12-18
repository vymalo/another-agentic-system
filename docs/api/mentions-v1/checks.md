# Mentions: where one enters and what is checked

Part of [A2A extension: mentions (v1)](../mentions-v1.md).

## 3. The checks

The web sends `forwardedProps["vymalo.mentions"]` on the run that carries the message ([run keys](../agui/run-input-message-keys.md)). Before **anything** is written:

| Check | Refused as |
|---|---|
| An array of at most 16 references, exactly the members above, right types | **400** |
| `label` begins with `@`, 2 to 64 UTF-16 units; `text[start:end]` equals it; `start < end`; no offset inside a surrogate pair | **422** |
| Sorted by `start`, not overlapping | **422** |
| Every `agentId` is known to the live registry | **422** "unknown agent '<id>' in mentions" |
| `cardUrl`, when given, equals the registry's | **422** "the card of '<id>' moved; refresh the agent list" |
| The person's role may invoke it (`agent.invoke`, [ADR 0033](../../architecture/09-architecture-decisions.md)) | **422** "you may not use '<id>'" |
| No reference names the thread's own agent | **422** "an agent cannot be mentioned in its own thread" |
| The registry cannot answer | **503**, retryable; nothing is written |

Checks run in table order, except that **roles are asked before the registry**. A role limited to some agents is told "you may not use" for any id outside them, and learns nothing of what the registry lists. An id that cannot be an agent's (`^[a-z0-9][a-z0-9-]{0,62}$`) is unknown unasked. A run with **no message** checks the shape (400) and ignores the references. `agent.invoke` is checked again at `ask_agent`.

[The mentioned set](mentioned-set.md).
