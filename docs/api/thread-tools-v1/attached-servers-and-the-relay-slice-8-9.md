# A2A extension: thread tools (v1): Attached servers and the relay (slice 8), part 9

Part 9 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

The orchestrator says it on every tool of a server the deployment attaches to the calling agent's new threads by default ([`toolServers[].defaultFor`](../config/toolservers.md)). On no other tool: not on a person's own server, and not on the same server when another agent calls. Absent: the agent's own default; adam-rs puts the tool behind one searchable loader, `load__group__mine`. For an agent whose `tools_loading` is `lazy` (the default) or `searchable` (adam-rs ADR 0066, slice S2). The value changes when the agent's model sees the tool, never whether the agent may call it. An agent that does not read it offers the tool as before. *Built 2026-12-08* |

Next: [part 10](attached-servers-and-the-relay-slice-8-10.md).
