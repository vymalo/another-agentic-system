# Reasoning from the log

What the agent's model *thought* before it answered (ADR 0044, fed by the `kind: "reasoning"` chunks of [`text-stream/v1`](../../text-stream-v1/6-reasoning.md)). The log holds it **once**, as an `agent_reasoning` event (at most 32 KiB, `truncated` when cut). AG-UI says it with the protocol's own reasoning events, which the reference client (`@ag-ui/client` 1.0.0, `tools/agui-conformance`) reads as a message of `role: "reasoning"`. It is **not** an assistant message, not the answer, not working text and not what a fork continues; it settles nothing.

The projection emits, in this order, inside the open invocation and **before** the text message of the turn (the agent ends its reasoning stream before its words begin):

`REASONING_START{messageId, subagentRunId, metadata:{"vymalo.actor"}}` → `REASONING_MESSAGE_START{messageId, role:"reasoning"}` → `REASONING_MESSAGE_CONTENT{messageId, delta: text}` → `REASONING_MESSAGE_END{messageId}` → `REASONING_END{messageId}`

- An open text message is closed first: a reasoning span never opens inside one.
- A cut reasoning ends with the line `[the rest of the reasoning was not kept]`, so a generic client shows it was cut.
- The event's `id:` is on the last of the five. The same `messageId` twice is said once.
