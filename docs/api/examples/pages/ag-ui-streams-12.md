# Golden event transcripts: AG-UI streams, part 12

Part 12 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

The `reasoning.agui.json` golden is what a viewer reads of a model's reasoning that only the log says ([`../agui.md`](../../agui/reasoning.md#reasoning), ADR 0044): inside
the open invocation and before the reply, the five events of one span, `REASONING_START` (the actor's metadata), `REASONING_MESSAGE_START{role: "reasoning"}`,
`REASONING_MESSAGE_CONTENT`, `REASONING_MESSAGE_END` and `REASONING_END`, the last with the event's `id:`. `reasoning-live.agui.json` is the same reasoning
heard live: `REASONING_START` and `REASONING_MESSAGE_START` with `metadata["vymalo.live"]`, `REASONING_MESSAGE_CONTENT` with the `offset` of what was said
before, and then the log's reasoning **continues** it (no second `START`, `CONTENT` with the rest and `{offset, final: true}`, both ends `{final: true}`), before the reply's live frames. The reference
client reads both as one message of `role: "reasoning"` and one assistant message (`expected/reasoning.json`, `expected/reasoning-live.json`).

Next: [part 13](ag-ui-streams-13.md).
