# How steps end

| Log event | Frames |
|---|---|
| `agent_step{end, completed}` of a sub-agent step | The snapshot → every open step subagent running under it, **deepest first**, `SUBAGENT_FINISHED{result:{status:"canceled"}}` → `SUBAGENT_FINISHED{subagentRunId}` |
| `agent_step{end, failed}` of a sub-agent step | The snapshot → the descendants as above → `SUBAGENT_ERROR{message: detail ?? "<label> failed", code:"step_failed"}`. The run goes on |
| `agent_step{end, canceled}` of a sub-agent step | The snapshot → the descendants → `SUBAGENT_FINISHED{result:{status:"canceled"}}` |
| A failed `tool` or `command` step | The snapshot only (state `failed`): the run goes on |
| The invocation closes with steps not ended (`completed`, `failed`, `canceled`, a delivery failure) | Deepest first, each step's snapshot with `state:"canceled"` (no spinner stays) and, for a sub-agent step, `SUBAGENT_FINISHED{result:{status:"canceled"}}`; then the invocation's own closing frames. |
| The invocation suspends (`input_required`, `auth_required`) | Each open step subagent, deepest first, `SUBAGENT_FINISHED{outcome:{type:"suspended"}}` with **no** `interruptIds` (the interrupt is the invocation's); then the invocation's. On resume the step subagents are **not** started again: later step events only say their activities again, attributed to the invocation |
| `job_started`, or a user message that starts the next job | The projection forgets every step |

A suspended step subagent ends in a later run with the activity only, or is canceled when the invocation closes for good.
