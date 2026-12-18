# A2A extension: thread tools (v1): Attached servers and the relay (slice 8), part 4

Part 4 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

- **Who may attach:** anyone with `thread.write` on the thread, for the servers whose `agents` list includes the thread's
  agent. There is no per-role filter yet. The set is at most 16 servers; the thread records `tools_attached` and
  `tools_detached` ([ADR 0004](../../architecture/09-architecture-decisions.md)) and carries the set from job to job. An unknown server, one not allowed for the agent, or more than 16 is a **422**. *Built (2026-10-02):* a person attaches
  when the thread is created (`forwardedProps["vymalo.tools"]`, [`agui.md`](../agui/suggestions.md#attaching-mcp-servers)) and afterwards
  with [`PUT /api/threads/{threadId}/tools`](../../../orchestrator/schema/chat.cstack) (`putThreadTools`). *Built (2026-12-08):* a new thread whose agent a server's `defaultFor` names starts with that server attached too. It is in the same commit as the person's own choice and as their `tools_attached`. The person detaches it like any other. A fork
  keeps the set it copied and adds no default. `defaultFor: ["*"]` names every agent (those a registry adds later too), within the server's `agents`.

Next: [part 5](attached-servers-and-the-relay-slice-8-5.md).
