# Model relay (v1): the flow

Part of [A2A extension: model relay (v1)](../model-relay-v1.md).

![A call through the relay](flow.svg)

## Outcomes of a call

| Outcome | Cause |
|---|---|
| Refused | Bad token `401`, Host or Origin `403`, unknown model `404`, too large `413`, budget used or too many calls `429` |
| Upstream failed | Connect or first-byte timeout `504`, upstream 5xx, the orchestrator's key refused `502` |
| Finished | `DONE` and the usage recorded; or the body of a call that is not streamed |
| Cancelled | The agent hung up: the upstream request drops and the usage so far is recorded |
| Timed out | Idle or total limit: one error event, no `DONE` |

The card, activation and message are on [the card page](card.md) and [the message page](message.md).
