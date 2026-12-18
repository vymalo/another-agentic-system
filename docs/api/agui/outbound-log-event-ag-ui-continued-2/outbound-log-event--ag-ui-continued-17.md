# AG-UI binding: Outbound: log event → AG-UI (continued) (17 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `model_usage_total{job, agent, task, path?, totals, sandbox?}` (ADR 0056, `sandbox` since its amendment of 2026-10-27) | A task's totals when it ended or paused; a run is open | `CUSTOM{name:"vymalo.usage_total", value:{…the event's data, by, at}, subagentRunId, metadata:{"vymalo.actor"}}`, attributed as above (an asked agent's under its `sub-ask-<n>`), and folded into the run's `usage`. On a thread that waits or is finished, no frame. A total that names a `kind` (a small job of the orchestrator's own: ADR 0065, amended 2026-12-12) gets no frame at all |
| `error{retryable:false}` + `thread_state{failed}` | Right after a failed `check_result`: the last attempt failed | Error activity → `STATE_SNAPSHOT{failed}` → `RUN_ERROR{code:"checks_failed", message}` with `metadata["vymalo.problem"].title` "Checks failed". The agent's invocation had ended at its `completed`, so there is no `SUBAGENT_ERROR` |
| `thread_state{done}` | After the `check_result` events that passed | `STATE_SNAPSHOT{done, job}` → `RUN_FINISHED{outcome:{type:"success"}}` |
