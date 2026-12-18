# Reasoning while it is written

A lane of its own beside [live text](live-text.md), with the same rules and never a resume point.

| What happened | Frames |
|---|---|
| A piece of reasoning `R` at offset 0, invocation open | `REASONING_START{messageId:R, subagentRunId, metadata:{"vymalo.actor", "vymalo.live":{}}}` → `REASONING_MESSAGE_START{role:"reasoning", metadata:{"vymalo.live":{}}}` → `REASONING_MESSAGE_CONTENT{delta, metadata:{"vymalo.live":{offset}}}` |
| A later piece of `R` | `REASONING_MESSAGE_CONTENT{delta: the part beyond what was said, metadata:{"vymalo.live":{offset}}}`. An overlap is trimmed; a gap is ignored until the text is sent again from offset 0 |
| The log's `agent_reasoning` with the id `R` (`R` open) | **Continues it**: its two `START`s are dropped. `REASONING_MESSAGE_CONTENT{delta: the rest, metadata:{"vymalo.live":{offset, final:true}}}` (a text that does not start with what was said replaces it: `offset: 0`, the whole text) → `REASONING_MESSAGE_END{metadata:{"vymalo.live":{final:true}}}` → `REASONING_END{metadata:{"vymalo.live":{final:true}}}` with the event's `id:` |
| The stream gives up, another reasoning opens, or the invocation or run closes first | `REASONING_MESSAGE_END` and `REASONING_END`, both `{"vymalo.live":{abandoned:true}}`, before the frame that closes the invocation or run. The log's reasoning for that id is said later under `<id>~final` |
