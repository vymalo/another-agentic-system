---
sidebarTitle: "3 · Context and scope"
---

# Context and scope

The system hosts no agents. It drives anything that speaks A2A, uses tools over MCP, reacts to webhooks, and can be driven the same way.

![The browser reaches the web and the orchestrator through the edge proxy. The orchestrator uses Postgres, delegates to A2A agents, calls MCP tools and a model endpoint, and is also driven by MCP clients, webhooks and timers.](03-context-and-scope/context.svg)

Everything drawn is built. The tools are the servers a deployment lists, relayed to agents. The model endpoint serves thread titles, descriptions and suggestions. The orchestrator signs each call with its own leaf, carrying the person's signed prompt, and holds no model key. The web serves the UI only.

Parts:

- [Protocols](03-context-and-scope/protocols.md): A2A, MCP and AG-UI, in and out.
- [Webhooks and timers](03-context-and-scope/webhooks-and-timers.md), and the retired chat API.
- [Mounted surfaces](03-context-and-scope/surfaces.md): what `ORCH_SURFACES` mounts.
- [Agent hosts](03-context-and-scope/agent-hosts.md): adam-coder, the platform, kagent.

Diagrams of components and states: [Architecture](../architecture.md).
