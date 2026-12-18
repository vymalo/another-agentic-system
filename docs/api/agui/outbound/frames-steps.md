# Frames: steps

| Log event | Context | Frames |
|---|---|---|
| `agent_step{id, path, kind, label, state, phase, icon?, detail?, input?, output?, ioDropped?}` | a step of the agent's work, a report that passed the core's door and its coalescing | `ACTIVITY_SNAPSHOT{messageId:"step-<seq>", activityType:"vymalo.step", replace:true, content:{…, startedAt, at}, subagentRunId:<the subagent that encloses it>}`. For a sub-agent step also `SUBAGENT_STARTED{subagentRunId:"sub-step-<seq>", parentSubagentRunId}` before its first snapshot and the end of that subagent after its last. A step opens the run and the agent's invocation as `agent_status` does, and moves a `queued` thread to `working` with a `STATE_SNAPSHOT` ([steps](../steps/nested-steps.md)) |
