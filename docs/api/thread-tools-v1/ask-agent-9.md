# A2A extension: thread tools (v1): ask_agent, part 9

Part 9 of [A2A extension: thread tools (v1): ask_agent](ask-agent.md).

An ask whose depth would pass `asks.maxDepth` is refused: with the default, the addressed agent asks A (depth 1), A may ask B
(depth 2), and B cannot ask. The keys belong to the `asks` section of the orchestrator's YAML ([`config.md`](../config/agents.md#steps-asks-models-tasks-ui),
beside the variables `ORCH_ASK_MAX_DEPTH`, `ORCH_ASK_MAX_PER_JOB`, `ORCH_ASK_MAX_RUNNING` and `ORCH_ASK_TIMEOUT_SECS`; each is
range-checked at startup, exit 78). The core never reads a configuration: the limits are passed in the input
that records the ask ([ADR 0004](../../architecture/09-architecture-decisions.md)).

Next: [part 10](ask-agent-10.md).
