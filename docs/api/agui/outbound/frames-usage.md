# Frames: token usage

| Log event | Context | Frames |
|---|---|---|
| `model_usage{job, agent, task, call, path, model, …counts}` (ADR 0056, fields in [metadata keys](../schemas/metadata.md)) | a model call an agent reported (`usage/v1`); a run is open | `CUSTOM{name:"vymalo.usage", value:{…the event's data, by:{kind, name}, at}, subagentRunId:<the subagent the path names while open, else the agent's invocation>, metadata:{"vymalo.actor"}}`. No other frame. On a thread that waits or is finished, **no frame**: usage opens no run of its own ([usage](../steps/usage.md)) |
| `model_usage_total{job, agent, task, path?, totals, sandbox?}` (ADR 0056; `sandbox` since the amendment of 2026-10-27) | a task's totals when it ended or paused; a run is open | `CUSTOM{name:"vymalo.usage_total", value:{…the event's data, by, at}, subagentRunId, metadata:{"vymalo.actor"}}`, attributed as above (an asked agent's under its `sub-ask-<n>`), and folded into the run's `usage`. On a thread that waits or is finished, no frame. A total that names a `kind` (a small job of the orchestrator's own: ADR 0065, amended 2026-12-12) gets no frame at all |
