# Attaching MCP servers

A person attaches servers from the deployment's list (`toolServers` of [`config.md`](../../config/tools/tool-servers.md), read with `GET /api/tool-servers`) to a conversation and detaches them again (ADR 0024). The relay of the attached servers' tools is [`thread-tools-v1.md`](../../thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8). Two doors, one event each way:

- **When the thread is created:** `forwardedProps["vymalo.tools"]: ["websearch"]` on the run that creates it, an array of ids (`[]`, `null` or no member attach none). It is read on every run, so a value that is not an array of strings is **400**. An id that is not a server the deployment offers for the target agent, or more than 16 distinct ones, is **422** and nothing is created. The creation commit holds the `user_message`, then `tools_attached`, so the first message sent to the agent already has the set. On a run that continues a thread the member is ignored with a warning.
- **Afterwards**, in any state: `PUT /api/threads/{threadId}/tools` with `{"servers": [ids]}` (`putThreadTools`, the whole set wanted; the same set writes nothing). What differs from the thread's set is one `tools_attached` and one `tools_detached`.

