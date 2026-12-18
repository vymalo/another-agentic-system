# Thread tools: `ask_agent` limits and dedupe

Part of [`ask_agent`](ask-agent.md).

| Limit | Default | Range | Key |
|---|---|---|---|
| Depth (the asked agent's is its asker's plus 1; the addressed agent is 0) | 2 | 1 to 4 | `asks.maxDepth` |
| Asks per job | 16 | 1 to 64 | `asks.maxPerJob` |
| Asks running at once per thread | 4 | 1 to 16 | `asks.maxRunning` |
| Timeout of an ask | 1800 s | 10 to 7200 | `asks.timeoutSecs` |
| `message` | 16,000 characters | fixed | |

With the default depth the addressed agent asks A (depth 1), A may ask B (depth 2), B cannot ask. The keys are in the `asks` section ([`config.md`](../config/agents/steps-asks-models-tasks-ui.md#steps-asks-models-tasks-ui)), with `ORCH_ASK_MAX_DEPTH`, `ORCH_ASK_MAX_PER_JOB`, `ORCH_ASK_MAX_RUNNING`, `ORCH_ASK_TIMEOUT_SECS`, each range-checked at startup (exit 78). The core reads no configuration: limits are passed in the input that records the ask ([ADR 0004](../../architecture/09-architecture-decisions.md)).

More: [dedupe by call key](ask-agent-dedupe.md).
