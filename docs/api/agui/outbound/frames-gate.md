# Frames: gated completion and checks

| Log event | Context | Frames |
|---|---|---|
| `agent_status{completed}` | the job is under a gate and the agent pushed, tried to push, or is being reworked | The status words, if any → status activity → `SUBAGENT_FINISHED{}` → `STATE_SNAPSHOT{thread.state:"verifying", job}`. **Not** `RUN_FINISHED`: the run stays open and no `thread_state` follows |
| `agent_status{completed}` | under a gate, and the agent pushed nothing (and no earlier attempt did): **an answer**, whatever `checks` it reported | The status words, if any → status activity → `SUBAGENT_FINISHED{}`. **No** `verifying` snapshot and no `vymalo.check`; the `thread_state{done}` that follows is `STATE_SNAPSHOT{done, job}` → `RUN_FINISHED` success |
| `check_result{source, attempt, status, commit?, summary?, findings?, stale?}` | | `ACTIVITY_SNAPSHOT{messageId:"check-<attempt>-<verification>-<source>", activityType:"vymalo.check", replace:true, content:{the event's data}}`, no `subagentRunId` (the orchestrator's). A `stale` answer (for a verification no longer current) is its own card `evt-<seq>` and changes nothing else |
| `rework{attempt, maxAttempts, findings}` | after a failed `check_result` | `ACTIVITY_SNAPSHOT{messageId:"rework-<attempt>", activityType:"vymalo.rework", replace:true, content:{the event's data}}` → `SUBAGENT_STARTED{subagentRunId:"sub-<seq>", name:agentId}` for the next attempt → `STATE_SNAPSHOT{thread.state:"queued", job.attempt}`. The agent's own events then continue that invocation |
