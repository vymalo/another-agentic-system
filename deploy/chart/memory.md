# Memory in the chart

| Value | Renders | Default |
|---|---|---|
| `orchestrator.memory.enabled` | `memory: {}`: [a person's notes](../../docs/api/memory-v1.md) and [what agents learned](../../docs/api/memory-v1/lessons.md) | off, every call answers 404 |
| `mcp` in `orchestrator.surfaces` | [`/mcp`](../../orchestrator/crates/surface-mcp/README.md), for a person's own [API key](../../docs/api/api-keys.md) | not served |
| `orchestrator.mcp.allowedHosts` | `mcp.allowedHosts`, required with it | none |

Agents list what they learned only with [the person section](person.md) on. Each agent has switches of its own.

This chart's edge has no route to `/mcp`. Add one to yours. Anybody with a key that has a memory scope can then read that memory from outside.

An older image exits with 78 on a key it does not know. Turn `memory` on when every replica runs an image that knows it.
