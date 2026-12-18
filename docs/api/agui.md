# AG-UI binding

How the orchestrator speaks [AG-UI 1.0](https://docs.ag-ui.com/spec/1.0/index.md) to people ([ADR 0012](../architecture/09-architecture-decisions.md)) and how generative UI travels ([ADR 0013](../architecture/09-architecture-decisions.md)). The event log is the only source of truth: every frame is a function of the log. The resource API (agents, threads, cancel, health) stays in [`chat.cstack`](../../orchestrator/schema/chat.cstack). Spec facts were *verified 2026-09-29* against the pages linked.

Status: **built** (2026-09-29). The legacy chat API was removed on 2026-09-30.

- [What is built](agui/overview/built.md), [the web and A2UI](agui/overview/web.md), [the contract](agui/overview/contract.md)
- [Endpoints](agui/overview/endpoints.md), [surfaces and aliases](agui/overview/surfaces.md)
- [Activities and gates](agui/overview/activities.md), [live text, forks, servers](agui/overview/activities-text.md)
- [What a message carries](agui/overview/message-members.md), [mentions, parts, tier](agui/overview/message-members-requests.md)
- [Subagents](agui/overview/agents-and-headers.md), [locale, model pick, commands](agui/overview/locale-model-commands.md)
- [The parts of the binding](agui/overview/parts-binding.md) and [the parts by feature](agui/overview/parts-features.md)
