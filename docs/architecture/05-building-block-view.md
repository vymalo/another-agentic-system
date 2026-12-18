---
sidebarTitle: "5 · Building block view"
---

# Building block view

Level 2 of the C4 model: what runs, and what each part calls.

![The person reaches the web and the orchestrator through the edge proxy. The orchestrator uses Postgres, agents over A2A, tool servers over MCP and a signed model endpoint. A host application embeds orch-embed on SQLite with adam-rs agents.](05-building-block-view/containers.svg)

The orchestrator also builds as a library, `orch-embed`, that keeps threads in SQLite and serves no HTTP. The server and the library share the core, the ports and the dispatcher; they differ in the adapters the composition root wires in. `ORCH_ROLE` picks the control plane, a worker, or both.

- [The components](05-building-block-view/components.md): orchestrator, Postgres, web, desktop.
- [External components](05-building-block-view/external.md): agents, tools, the model endpoint.
- Crates: [core and edge](05-orchestrator-crates.md), [adapters](05-orchestrator-adapters.md).
- Behaviour: [How the orchestrator works](../orchestrator.md).
