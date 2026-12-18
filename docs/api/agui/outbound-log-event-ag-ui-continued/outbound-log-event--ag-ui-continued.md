# AG-UI binding: Outbound: log event → AG-UI (continued) (1 of 19)

[All parts](../outbound-log-event-ag-ui-continued.md)

## Outbound: log event → AG-UI (continued)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `user_message{text, mentions?, parts?}` | No run open | Open a run. Viewer: `TEXT_MESSAGE_START{messageId, role:"user", metadata:{"vymalo.actor", "vymalo.at", "vymalo.mentions"?}}` → `TEXT_MESSAGE_CONTENT{delta:text}` → `TEXT_MESSAGE_END` |
| `user_message` | Run open (a person sent while the agent works, [ADR 0036](../../../architecture/09-architecture-decisions.md)) | The open run ends and the message opens its own: any open text message ends (a live draft as abandoned), `SUBAGENT_FINISHED{outcome:{type:"suspended"}}` (no `interruptIds`: nobody is asked) for the open invocation, `STATE_SNAPSHOT` (the thread's state, unchanged), `RUN_FINISHED{outcome:{type:"success"}}`; then `RUN_STARTED{runId: the message's, else "run-<seq>"}` → `STATE_SNAPSHOT` → the user triad, with `vymalo.delivery` (when the log says how it was delivered) and `vymalo.mentions` (when the message mentions agents) in the `START`'s metadata. The agent's next event re-opens the same invocation (`SUBAGENT_STARTED` under the same id), as after an answered question. See [Sending while an agent works](../inbound-ag-ui-core-input-continued-2/sending-while-an-agent-works.md#sending-while-an-agent-works) |
