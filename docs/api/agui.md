# AG-UI binding

How the orchestrator speaks [AG-UI 1.0](https://docs.ag-ui.com/spec/1.0/index.md) to people (ADR 0012) and how generative UI travels (ADR 0013). The event log is the only source of truth: every frame is a function of the log.

Status: **built**. The web runs on it and renders A2UI surfaces.

- [Routes](agui/routes.md), [the schema contract](agui/contract.md), [ids](agui/ids.md)
- [Run: `POST /agui/agents/{agentId}`](agui/run.md)
- [Run input keys (`forwardedProps`)](agui/props.md)
- [Connect stream](agui/connect.md)
- [Shared threads and capabilities](agui/share.md)
- [Log event to frames](agui/outbound.md)
- [The agent's words](agui/words.md)
- [Verification gate](agui/gate.md)
- [Steps, asks, sessions, usage](agui/steps.md)
- [A2UI](agui/a2ui.md)
- [Forks, titles, suggestions, MCP servers](agui/thread.md)
- [`vymalo.*` schemas](agui/schemas.md)
- [Goldens](agui/goldens.md)
