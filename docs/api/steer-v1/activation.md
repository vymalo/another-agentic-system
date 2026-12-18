# Steer: the card and activation

## The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/steer/v1",
 "description": "Reads a message sent to its running task at its next step.",
 "required": false}
```

The orchestrator reads the card on **every send** (never cached) and fails closed: the URI must be listed exactly. There are no `params`. The AG-UI capabilities document lists the URI under `custom` ([`agui.md`](../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)), so the web can say "reads it at its next step" or "after this turn" before the person sends.

## Activation

The orchestrator names the URI in the `A2A-Extensions` header and in `message.extensions` of a `SendStreamingMessage` **only when** all hold:

- the live card lists the URI;
- the message's `taskId` is the thread's current task, last seen `submitted` or `working`;
- its `contextId` is that task's context ([ADR 0055](../../architecture/09-architecture-decisions.md)).

An agent MUST NOT take a message to a working task as a steer unless the request activated the extension.
