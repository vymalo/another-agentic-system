# A person's files by id (v1)

- **Status:** ⚠️ partial · The adapter sends the parts on a new message and on a steer, tested against a fake agent. No remote agent lists the extension yet. The application sends them behind `chat.parts`, on by default ([`message-parts-v1.md`](message-parts-v1.md)).
- **Decided in:** [ADR 0128](../architecture/09-architecture-decisions.md), amended.

A person may attach a small piece of JSON or a file to a message. The orchestrator sends the agent **the id of each file**, never a link or the bytes. The agent names the id to the model gateway, which reads the file for the person's account.

## The card

An agent that takes files lists the extension, with no `params`:

```json
{
  "capabilities": {
    "extensions": [{ "uri": "https://agents.vymalo.com/a2a/extensions/file-refs/v1" }]
  },
  "defaultInputModes": ["text/plain", "image/*", "application/pdf"]
}
```

The card is read for every message, never cached ([ADR 0008](../architecture/09-architecture-decisions.md)).

What the card must list is in [the message](file-refs-v1/message.md#what-the-card-must-list).

## Parts

- [The message and its file reference](file-refs-v1/message.md)
- [Refusals and what the orchestrator does not do](file-refs-v1/refusals.md)

Code: `orchestrator/crates/agent-a2a/src/parts.rs`. See also [Attachments](attachments/the-message-side-planned.md) and [the extensions index](extensions.md).
