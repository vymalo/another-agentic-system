# AG-UI binding: The agent's checks artifact (11 of 14)

[All parts](../the-agent-s-checks-artifact.md)

| Log event | Frames |
|---|---|
| `agent_step{end, completed}` of a sub-agent step | The snapshot → every open step subagent that runs under it, **deepest first**, `SUBAGENT_FINISHED{result:{status:"canceled"}}` → `SUBAGENT_FINISHED{subagentRunId}` |
| `agent_step{end, failed}` of a sub-agent step | The snapshot → the descendants as above → `SUBAGENT_ERROR{message: detail ?? "<label> failed", code:"step_failed"}`. The run goes on |
| `agent_step{end, canceled}` of a sub-agent step | The snapshot → the descendants → `SUBAGENT_FINISHED{result:{status:"canceled"}}` |
| A failed `tool` or `command` step | The snapshot only (state `failed`): the run goes on |
| The agent's invocation closes while steps have not ended (`completed`, `failed`, `canceled`, a delivery failure) | Deepest first, each step the snapshot with `state:"canceled"` (no spinner stays) and, for a sub-agent step, `SUBAGENT_FINISHED{result:{status:"canceled"}}`, then the invocation's own closing frames. The core forgot them when the task ended |
