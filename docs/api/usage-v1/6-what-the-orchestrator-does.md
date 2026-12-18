# Usage: 6. What the orchestrator does

Part of [usage (v1)](../usage-v1.md).

| Input | Event logged | AG-UI |
|---|---|---|
| a valid call report | `model_usage` {job, agent, task, call, path, the counts, `contextWindow`, `billingId`, `responseId`, `toolsBytes`, `toolsTokens`} | `CUSTOM` `vymalo.usage` with the same members plus `by` (`{kind: agent, subagent or ask, name}`) and `at`, under the run (or the sub-agent's run when `path` names an open one) |
| a valid `totals` on a task that ended or paused | `model_usage_total` {job, agent, task, path (for an ask only), totals, sandbox (only when valid)} | `CUSTOM` `vymalo.usage_total` whose `value` holds the event's data, and `RUN_FINISHED.usage` or `RUN_ERROR.usage`: the task's latest totals, tokens alone (AG-UI's `TokenUsage` has no sandbox member). A run that resumes a task says only what the task added since an earlier run said it. |
| valid `totals` beside an invalid `sandbox` | `model_usage_total` without `sandbox`, counted in `usage_reports_dropped_total{reason="sandbox_invalid"}` | the same without `sandbox` |
| an asked agent's (ADR 0026) reports and totals | the same, on the ask's task, with path `["ask-<n>"]` | under the ask's sub-run (`sub-ask-<n>`), and left out of the asking run's `RUN_FINISHED.usage` |

The orchestrator's own model calls (titles, descriptions) are not reported by an agent here. [Small jobs](7-small-jobs.md) counts them.

What becomes of the figures: [the usage ledger](usage-ledger.md) and [the breakdown route](usage-breakdown.md).
