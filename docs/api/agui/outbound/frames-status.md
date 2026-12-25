# Frames: status and interrupts

| Log event | Context | Frames |
|---|---|---|
| `agent_status{working, detail?}` | | `ACTIVITY_SNAPSHOT{messageId:"evt-n", activityType:"vymalo.status", content:{status, detail?}, subagentRunId}`, then a `STATE_SNAPSHOT` if the thread moved to `working` (a run this event opens already says `working`) |
| `agent_status{input_required \| auth_required, detail}` | followed by `thread_state{blocked}` | The [status words](../words/answer.md), then the status activity **without** `detail`, then `SUBAGENT_FINISHED{outcome:{type:"suspended", interruptIds:["int-n"]}}` |
| `thread_state{blocked}` | after input or auth required | `STATE_SNAPSHOT` → `RUN_FINISHED{outcome:{type:"interrupt", interrupts:[{id:"int-n", reason:"input_required" \| "auth_required", message:detail, subagentRunId, responseSchema, metadata:{"vymalo.questions": set}}]}}`. `metadata` holds the question set (`questions/v1`: the agent's own from `questions_asked`, or, for a wait with no set, one required `text` question whose `intro` is the agent's words and whose `askId` is the interrupt id). When an option has a `code`, `metadata["vymalo.questionsWithCode"]` holds the set with it. `responseSchema` is generated from the set by `adam-questions` ([questions](../../questions-v1/8-the-orchestrator.md)) |
