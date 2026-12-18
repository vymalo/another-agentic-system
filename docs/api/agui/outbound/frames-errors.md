# Frames: errors

| Log event | Context | Frames |
|---|---|---|
| `error{retryable:true}` + `thread_state{blocked}` | retryable delivery failure | `ACTIVITY_SNAPSHOT{activityType:"vymalo.error"}` → `SUBAGENT_ERROR{code:"delivery_failed"}` if open → `STATE_SNAPSHOT` → `RUN_ERROR{code:"delivery_failed"}`. The thread stays open; the next input is a new run, not a resume |
| `error{retryable:false}` + `thread_state{failed}` | permanent delivery failure | Error activity → `SUBAGENT_ERROR` if open → `RUN_ERROR{code:"delivery_failed"}` |
| `error{…}` | mid-run, no state change | Error activity only; the run continues. An A2UI part the orchestrator refused ([envelope](../a2ui/envelope.md)) is such an error: `retryable:false`, attributed to the agent |
| `error{retryable:false}` + `thread_state{failed}` | right after a failed `check_result`: the last attempt failed | Error activity → `STATE_SNAPSHOT{failed}` → `RUN_ERROR{code:"checks_failed", message}` with `metadata["vymalo.problem"].title` "Checks failed". The invocation had ended at its `completed`: no `SUBAGENT_ERROR` |
| `thread_state{done}` | after the `check_result` events that passed | `STATE_SNAPSHOT{done, job}` → `RUN_FINISHED{outcome:{type:"success"}}` |
