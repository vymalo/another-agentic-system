# Model relay: 8. The orchestrator and the web

Part of [model relay (v1)](../model-relay-v1.md).

The web sends the pick on the run that carries the message: `forwardedProps["vymalo.model"] = "deep"` ([`agui.md`](../agui/reasoning/inbound-ag-ui--core-input.md#inbound-ag-ui--core-input)); `null` or absent is no pick. Before anything is written:

| Check | Refused as |
|---|---|
| The member is a string of at most 64 bytes | **400** |
| The person's roles allow the model (`auth.roles.<role>.models`, absent: all) | **422** "the model 'deep' is not allowed for your role" |
| The agent's live card lists the extension and a relay serves that id | **422** "this agent does not take a model from the orchestrator" |
| The card cannot be read | **503**, retryable; nothing written |

A pick is never silently dropped. It is stored as sent in `user_message.model` and projected as `TEXT_MESSAGE_START.metadata["vymalo.model"]`. At the send the dispatcher reads the card again and, if it no longer lists the extension, the job fails and nothing is sent. A change applies from the next message's token.

**The web** draws a model chip in the composer only when the agent's capabilities document has `custom[<uri>] = {models: [{id, label, contextWindow?}], default}`, already cut to the person's roles. Otherwise nothing.

- It shows the default until a pick, then sends the pick with every message of the thread.
- The pick is kept in the browser. The orchestrator stores it only on messages.
- A pick no longer offered is forgotten. Read-only threads have no chip, and a message shows its model.
