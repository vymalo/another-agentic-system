# AG-UI binding: Outbound: log event → AG-UI (continued) (5 of 19)

[All parts](../outbound-log-event-ag-ui-continued.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `thread_state{blocked}` | After input or auth required | `STATE_SNAPSHOT` → `RUN_FINISHED{outcome:{type:"interrupt", interrupts:[{id:"int-n", reason:"input_required" \| "auth_required", message:detail, subagentRunId, responseSchema, metadata:{"vymalo.questions": set}}]}}`. The `metadata` holds the question set (`questions/v1`: the agent's own set from its `questions_asked`, or, for a wait with no set, one required `text` question whose `intro` is the agent's words and whose `askId` is the interrupt id), and `responseSchema` is generated from that set by `adam-questions` ([Questions](../../questions-v1/2-answers-and-helpers.md#8-the-orchestrator)). The old `{text}` schema is gone |
| `agent_status{completed, detail?}` + `thread_state{done}` | — | The [status words](../the-agent-s-words/outbound-log-event--ag-ui-continued.md#the-agents-words), if any → status activity without `detail` → `SUBAGENT_FINISHED{}` → `STATE_SNAPSHOT` → `RUN_FINISHED{outcome:{type:"success"}}` |
| `agent_status{failed, detail}` + `thread_state{failed}` | — | Status activity (with `detail`: a failure stays an error, not a message) → `SUBAGENT_ERROR{message:detail, code:"agent_failed"}` → `STATE_SNAPSHOT` → `RUN_ERROR{message, code:"agent_failed"}` |
