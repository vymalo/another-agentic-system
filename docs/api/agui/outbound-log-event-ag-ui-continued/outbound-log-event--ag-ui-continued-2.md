# AG-UI binding: Outbound: log event → AG-UI (continued) (2 of 19)

[All parts](../outbound-log-event-ag-ui-continued.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `agent_message{messageId, text, final:true, purpose?, via?}` | — | `SUBAGENT_STARTED{subagentRunId, name:agentId, metadata:{"vymalo.actor", "vymalo.at"}}` if no invocation is open; then `TEXT_MESSAGE_START{messageId, role:"assistant", name:agentId, subagentRunId, metadata:{"vymalo.actor", "vymalo.purpose"?, "vymalo.via"?}}` → `CONTENT` → `END`. `purpose` and `via` are [what the words are for](../the-agent-s-words/outbound-log-event--ag-ui-continued.md#the-agents-words): a member of the metadata each when the event says, none when it does not |
| `agent_message{messageId, text, final:true}` of a stream whose [live text](../the-agent-s-words/the-agents-words-6.md#live-text) is open | — | No `START`: the live message is already open. `TEXT_MESSAGE_CONTENT{delta: what was not said yet, metadata:{"vymalo.live":{offset, final:true}}}` → `TEXT_MESSAGE_END{metadata:{"vymalo.live":{final:true}}}`, which keeps the resume point |
