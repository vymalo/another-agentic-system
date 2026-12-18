# The orchestrator's configuration file: agents (6 of 15)

[All parts](../agents.md)

### `steps`, `asks`, `models`, `tasks`, `ui`

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `steps.recordToolIo` | boolean, `true` | `ORCH_STEPS_RECORD_IO` (which also takes `1`/`0`, `yes`/`no`, `on`/`off`; the file takes YAML's `true`/`false` only) | now. The bounds (4 KiB, 8 KiB, 2 MiB per job) stay the core's constants ([ADR 0030](../../../architecture/09-architecture-decisions.md)); they are not keys |
| `asks.maxDepth` | 1 to 4, `2`; the addressed agent's ask is depth 1, so with the default an asked agent may ask once more and that one cannot ask | `ORCH_ASK_MAX_DEPTH` | now ([`ask_agent`](../../thread-tools-v1/ask-agent.md#ask_agent), owner decision 6 of plan 11) |
| `asks.maxPerJob` | 1 to 64, `16`; the asks of one job, those that ended included | `ORCH_ASK_MAX_PER_JOB` | now |
| `asks.maxRunning` | 1 to 16, `4`; the asks of one thread that may run at once | `ORCH_ASK_MAX_RUNNING` | now |
| `asks.timeoutSecs` | 10 to 7200, `1800`; an ask that runs this long ends `timed_out` and its asked agent is told to stop. A call may ask for less (`timeout_secs`), never for more | `ORCH_ASK_TIMEOUT_SECS` | now |
