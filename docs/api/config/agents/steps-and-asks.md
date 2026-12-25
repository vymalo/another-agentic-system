# Every key: steps and asks

| Key | Type, default | Replaces |
|---|---|---|
| `steps.recordToolIo` | boolean, `true`; the bounds (4 KiB, 8 KiB, 2 MiB per job) stay the core's constants ([ADR 0030](../../../architecture/09-architecture-decisions.md)) | `ORCH_STEPS_RECORD_IO` (which also takes `1`/`0`, `yes`/`no`, `on`/`off`; the file takes `true`/`false` only) |
| `approvals.enabled` | boolean, `false`; whether an A2A agent that lists [`approvals/v1`](../../approvals-v1.md) may hold a tool call and ask in data. Set it only when every client draws the ask: while a call waits, a message is refused `409 approval_pending` | none |
| `asks.maxDepth` | 1 to 4, `2`; the addressed agent's ask is depth 1, so by default an asked agent may ask once more and that one cannot ask ([`ask_agent`](../../thread-tools-v1/ask-agent.md)) | `ORCH_ASK_MAX_DEPTH` |
| `asks.maxPerJob` | 1 to 64, `16`; the asks of one job, ended ones included | `ORCH_ASK_MAX_PER_JOB` |
| `asks.maxRunning` | 1 to 16, `4`; the asks of one thread that may run at once | `ORCH_ASK_MAX_RUNNING` |
| `asks.timeoutSecs` | 10 to 7200, `1800`; an ask that runs this long ends `timed_out` and its agent is told to stop. A call may ask for less (`timeout_secs`), never more | `ORCH_ASK_TIMEOUT_SECS` |
| `chat.parts` | boolean, `true`; whether a run may carry the typed parts of a message, `forwardedProps["vymalo.parts"]` ([ADR 0128](../../../architecture/09-architecture-decisions.md), [message parts](../../message-parts-v1.md)). While `false`, a run that names a part is refused `422 parts_unavailable` and nothing is written; `vymalo.partLimits` is in the capabilities only when `true`; not in `GET /api/config` | none |
