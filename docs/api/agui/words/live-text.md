# Live text

The words of a reply still being written (ADR 0027, A2A `text-stream/v1`) are shown **while they are written**, and are in the log once, final. They are **not a fold of the log**: they are made per connection, beside the projection (`LiveOverlay`).

| What happened | Frames |
|---|---|
| A piece of reply `S` at offset 0, invocation open | `TEXT_MESSAGE_START{messageId:S, role:"assistant", name:agentId, subagentRunId, metadata:{"vymalo.actor", "vymalo.live":{}}}` → `TEXT_MESSAGE_CONTENT{delta, subagentRunId, metadata:{"vymalo.live":{offset}}}` |
| A later piece of `S` | `TEXT_MESSAGE_CONTENT{delta: the part beyond what was said, metadata:{"vymalo.live":{offset}}}`. An overlap is trimmed, a repeat says nothing, a gap is ignored until the text is sent again from offset 0 |
| The log's final `agent_message` with the id `S` (`S` open) | `TEXT_MESSAGE_CONTENT{delta: the rest, metadata:{"vymalo.live":{offset, final:true}}}` → `TEXT_MESSAGE_END{metadata:{"vymalo.live":{final:true}}}` with the event's `id:`. A final that does not start with what was said replaces it (`offset: 0`, the whole text) |
| The same, when the log marked `S` **working text** | The same frames; the `END` says `{final:true, purpose:"working"}`.  Where a screen learns they were not the answer |
| The stream gives up, another opens, or the invocation or run closes first | `TEXT_MESSAGE_END{metadata:{"vymalo.live":{abandoned:true}}}`, before the frame that closes the invocation or run. A reply the log says later under that id is said under `<id>~final` (an id is never reused on a stream) |

