# Event transcripts: turn output, reasoning and usage

Part of [golden event transcripts](../README.md).

| File | Script | Ends in |
|---|---|---|
| `turn-output.events.json` | `turn-output go` with `thread-tools/v1`, `text-stream/v1`, `steps/v1` and a minted grant (ADR 0031 amendment): a sentence before a tool call (`purpose: working`), a command, the `turn_output` call (`purpose: answer, via: turn_output`, id `out-<jti>-1`), the closing line on `completed` written as working text ahead of the status that keeps it as `detail`. The fake waits half a second before the call so the transcript is stable | `done` |
| `reasoning.events.json` | `reasoning go` with `text-stream/v1` ([ADR 0044](../../../architecture/09-architecture-decisions.md)): reasoning as chunks of its own stream (`kind: "reasoning"`) that the adapter collects and the log keeps once as `agent_reasoning`, then the reply as one `agent_message` and the status that repeats it | `done` |
| `usage.events.json` | `usage go` with `usage/v1` and `steps/v1` ([ADR 0056](../../../architecture/09-architecture-decisions.md)): three `model_usage` (the agent's `c1`; `c2` under sub-agent step `Researcher`, its `path` naming the step; `c3`; doubles logged as integers), the agent's message, and the totals as one `model_usage_total` before `completed` (read with `GetTask`, as the update that ended the turn carried none) | `done` |
