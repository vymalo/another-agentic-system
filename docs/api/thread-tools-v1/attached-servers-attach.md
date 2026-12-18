# Thread tools: who may attach, defaults and credentials

Part of [attached servers](attached-servers-and-the-relay-slice-8.md).

**Who may attach:** anyone with `thread.write` on the thread, for servers whose `agents` include the thread's agent. At most 16; the thread records `tools_attached` and `tools_detached` and carries the set from job to job. An unknown or disallowed server, or more than 16, is **422**. A thread that is not the caller's is 404 whatever their roles ([ADR 0039](../../architecture/09-architecture-decisions.md)); a role without `thread.write` gets 403 `forbidden`.

- A person attaches at creation (`forwardedProps["vymalo.tools"]`, [`agui.md`](../agui/suggestions/suggestions-3.md#attaching-mcp-servers)) and later with `PUT /api/threads/{threadId}/tools` (`putThreadTools`, [`chat.cstack`](../../../orchestrator/schema/chat.cstack)).
- Since 2026-12-08 a new thread whose agent a server's `defaultFor` names starts with that server attached. It is in the same commit as the person's own choice and is detachable like any. A fork keeps its copied set and adds no default. `defaultFor: ["*"]` names every agent, later registry additions too, within the server's `agents`.
- The picker reads `GET /api/tool-servers` (`listToolServers`): id, name, description, icon, agents; never a URL or credential. A person's own server also has `status`, `reason`, `authKind`.
- A server the deployment stops listing stays attached to its threads, is not told to the agent, and can be detached.

More: [icons and credentials](attached-servers-secrets.md).
