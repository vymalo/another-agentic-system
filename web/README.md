# web — chat surface

Next.js (App Router, TypeScript strict), [shadcn/ui](https://ui.shadcn.com/) on Tailwind v4 and
[assistant-ui](https://www.assistant-ui.com/) on **AG-UI**: the conversation is the orchestrator's
[AG-UI 1.0](../docs/api/agui.md) projection of the event log, rendered by
`@assistant-ui/react-ag-ui`. It lets the owner pick an agent (and a release, when the agent offers
one), start threads, follow up, answer an interrupt, cancel and watch progress live (the agent's words as they are
written, [Live text](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#live-text); under a verification gate: the attempt it is on, each check and its findings, and the rework), see what the
agents shared (pull requests, branches, CI runs, files, links) in a panel beside the conversation, and it keeps
following a thread that another tab or the orchestrator itself moves. Decisions:
[ADR 0012](../docs/architecture/09-architecture-decisions.md) (AG-UI as the user-facing
protocol), [ADR 0006](../docs/architecture/09-architecture-decisions.md) (assistant-ui),
[ADR 0011](../docs/architecture/09-architecture-decisions.md) (UI kit and layout);
release picker: [ADR 0008](../docs/architecture/09-architecture-decisions.md).

Continued: [README-2](README-2.md).
