# What the log projects to: the gate and subagents

Part of the [AG-UI binding](../agui.md). Beyond messages and tool calls. Text, forks and stamps: [the words](projections-text.md).

| Frame or field | What it says |
|---|---|
| `vymalo.check`, `vymalo.rework`, `job` in `STATE_SNAPSHOT`, `RUN_ERROR` `checks_failed` | The verification gate. A run stays open while the work is verified ([ADR 0018](../../architecture/09-architecture-decisions.md), [gate](verification-the-gate/verification-the-gate.md#verification-the-gate)). |
| `vymalo.ci` activity | One CI report ([ADR 0017](../../architecture/09-architecture-decisions.md), [CI results](verification-the-gate/ci-results-vymaloci.md#ci-results-vymaloci)). |
| A verifier as a subagent | [The verifier as a subagent](the-agent-s-checks-artifact/the-agents-checks-artifact-3.md#the-verifier-as-a-subagent). |
| `SUBAGENT_STARTED` `sub-ask-<n>`, `vymalo.ask` | An agent asked with `ask_agent`, nested by `parentSubagentRunId` ([ADR 0026](../../architecture/09-architecture-decisions.md), [how](asked-agents-as-subagents/asked-agents-as-subagents.md#asked-agents-as-subagents)). |
