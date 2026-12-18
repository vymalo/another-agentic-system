# Frames: agent messages and reasoning

| Log event | Context | Frames |
|---|---|---|
| `agent_message{messageId, text, final:true, purpose?, via?}` | | `SUBAGENT_STARTED{subagentRunId, name:agentId, metadata:{"vymalo.actor", "vymalo.at"}}` if none is open; then `TEXT_MESSAGE_START{messageId, role:"assistant", name:agentId, subagentRunId, metadata:{"vymalo.actor", "vymalo.purpose"?, "vymalo.via"?}}` → `CONTENT` → `END`. `purpose` and `via` are [what the words are for](../words/answer.md), each a member when the event says |
| `agent_message{messageId, text, final:true}` of a stream whose [live text](../words/live-text.md) is open | | No `START`: `TEXT_MESSAGE_CONTENT{delta: what was not said yet, metadata:{"vymalo.live":{offset, final:true}}}` → `TEXT_MESSAGE_END{metadata:{"vymalo.live":{final:true}}}`, which keeps the resume point |
| `agent_message{final:false}` (cumulative partial) — **legacy** | | First partial: `START` + `CONTENT(text)`. A later partial or final that extends the text: `CONTENT(suffix)`, plus `END` on final. One that does not extend it: a new message `<id>~<seq>`. |
| `agent_reasoning{messageId, text, truncated?}` | | `SUBAGENT_STARTED` if the invocation is not open, any open text message ends, then the five [reasoning](../words/reasoning.md) events of `messageId` (`REASONING_START` → `REASONING_MESSAGE_START{role:"reasoning"}` → `REASONING_MESSAGE_CONTENT{delta:text}` → `REASONING_MESSAGE_END` → `REASONING_END`), each with `subagentRunId`, before the turn's words. `truncated` text ends with `[the rest of the reasoning was not kept]` |
