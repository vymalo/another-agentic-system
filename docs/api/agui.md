# AG-UI binding

How the orchestrator speaks [AG-UI 1.0](https://docs.ag-ui.com/spec/1.0/index.md) to people ([ADR 0012](../architecture/09-architecture-decisions.md)) and how generative UI travels ([ADR 0013](../architecture/09-architecture-decisions.md)). The event log is the only source of truth: every frame is a function of the log.

Status: **built**. The web runs on it and renders A2UI surfaces.

## Parts

- [Routes](agui/routes.md) and [the schema contract](agui/contract.md).
- Run input keys: [thread and run](agui/run-input-keys.md), [message](agui/run-input-message-keys.md).
- What the log projects to: [gate and subagents](agui/projections.md), [text, forks, stamps](agui/projections-text.md).
- [A2UI](agui/a2ui-generative-ui/a2ui-generative-ui.md#a2ui-generative-ui): surfaces from agents, actions from users.
- Log to AG-UI: [ids](agui/ids.md), [outbound](agui/outbound-log-event-ag-ui-continued.md), [inbound](agui/reasoning.md).
- [Words](agui/the-agent-s-words.md), [verification](agui/verification-the-gate.md), [checks artifact](agui/the-agent-s-checks-artifact.md), [asked agents](agui/asked-agents-as-subagents.md).
- [Sessions](agui/a-person-starts-sends-and-closes-a-session.md), [suggestions](agui/suggestions.md), [forks and mentions](agui/forks.md), [locale, model pick, commands](agui/locale.md).
