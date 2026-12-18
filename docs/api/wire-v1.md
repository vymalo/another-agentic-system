---
sidebarTitle: "Wire: standard and compact"
---

# The wire (v1): standard for every client, compact for first-party clients

- **Status:** 🚧 planned. Design accepted ([ADR 0130](../architecture/09-architecture-decisions.md)). "Today" columns describe the code at `5207166d`; nothing under "Target" is built.
- **Builds on:** ADR 0102 (CBOR beside JSON), 0118 (CBOR sequence beside SSE), 0121 (body limits), 0125 (procedures), 0126 (signed wire to agents), 0128 (parts).
- **For agents:** inventory, counts, phases and guardrails: [the agents' page](../../.agents/docs/api/wire-v1.md).

Every endpoint serves two kinds of client.

- A **third-party client** speaks the endpoint's standard protocol: A2A JSON-RPC or HTTP+JSON, MCP over Streamable HTTP, JSON, SSE, or OpenAPI. Nothing here changes what it sends or reads.
- A **first-party client** is built by the same project as the server. That covers the web, the desktop and mobile apps, the orchestrator, the adam agents, and the platform's services and CLI. It uses the compact signed wire for requests and CBOR for answers. **It never sends a JSON request body.**

Both reach the same handlers. The format is a layer in front, never a second implementation.

## More

- [Words](wire-v1/words.md) and [rules](wire-v1/rules.md)
- [The orchestrator's endpoints](wire-v1/endpoints.md)
- [What the orchestrator sends](wire-v1/sends.md), and the web
- [Phases](wire-v1/phases.md)
- [Processes, large bodies and protocol limits](wire-v1/2-processes-and-limits.md)
