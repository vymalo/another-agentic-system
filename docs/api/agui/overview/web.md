# The web and A2UI

- **The web runs on it** (2026-09-29): `@assistant-ui/react-ag-ui` over a `ThreadAgent` that follows the connect stream and sends runs to the run route ([`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#the-chat-layer)).
- **A2UI is relayed** by the orchestrator: surfaces from agents, actions from users, capability detection ([A2UI](../a2ui-generative-ui/a2ui-generative-ui.md#a2ui-generative-ui)). The web renders it with a validator, a shadcn vocabulary and actions on a user gesture only ([`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#a2ui-surfaces)).
- How it is served, as diagrams: [architecture](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/architecture.md#ag-ui-how-it-is-served) and [orchestrator: live updates](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/orchestrator.md#live-updates).
