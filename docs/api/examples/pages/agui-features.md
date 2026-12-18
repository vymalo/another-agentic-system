# AG-UI streams: text, reasoning, usage and UI

Part of [AG-UI streams](ag-ui-streams.md).

- **`working`** ([`agui.md`](../../agui/the-agent-s-words/outbound-log-event--ag-ui-continued.md#the-agents-words), ADR 0031): the turn's two assistant messages say their purpose on `START`: `msg-3` `metadata["vymalo.purpose"]: "working"` (the sentence before the command) and `msg-5` `"answer"`. The status repeating the answer says no more. An unmarked message has no member. The reference client reads plain assistant messages.
- **`stream`** ([`agui.md`](../../agui/the-agent-s-words/the-agents-words-6.md#live-text), ADR 0027): reply `msg-3` is live text.
  - It opens on its first piece (`TEXT_MESSAGE_START` with `metadata["vymalo.live"]`).
  - It grows by two pieces (`CONTENT` with the `offset`, in UTF-16 code units, of what was said before).
  - The log's message completes it: `CONTENT ""` with `{offset: 18, final: true}`, then `END` with `{final: true}` and `id: 3`.
  - No live frame has an `id:`. `expected/stream.json` has one message with the whole text.

More: [reasoning, usage and A2UI](agui-reasoning-usage.md).
