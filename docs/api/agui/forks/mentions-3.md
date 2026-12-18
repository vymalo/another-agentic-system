# AG-UI binding: Forks (11 of 13)

[All parts](../forks.md)

```
POST /agui/agents/plain   forwardedProps: {"vymalo.mentions": [{"agentId": "coder", "label": "@coder", "start": 3, "end": 9}]}
                          messages: [{role: "user", content: "😄 @coder look at the build"}]      # the emoji is 2 UTF-16 code units
TEXT_MESSAGE_START {messageId, role: "user", metadata: {"vymalo.actor": {...},
                    "vymalo.mentions": [{"agentId": "coder", "label": "@coder", "start": 3, "end": 9}]}}
```

## Access tier

**Built** (2026-10-11, [ADR 0061](../../../architecture/09-architecture-decisions.md),
orchestrator and web). The contract, with the card, the activation, the agent's duties and the refusals, is
[`access-tier-v1.md`](../../access-tier-v1.md); this section says what the AG-UI binding does with it.

- **In:** `forwardedProps["vymalo.tier"]` on the run that carries the message (the [inbound table](../reasoning/inbound-ag-ui--core-input.md#inbound-ag-ui--core-input)).
  The person picks it for each message; the web remembers the pick in the browser and sends it with every message of the thread.
