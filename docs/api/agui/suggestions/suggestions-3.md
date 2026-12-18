# AG-UI binding: Suggestions (3 of 8)

[All parts](../suggestions.md)

`GET /api/config` does not mention the task; `tasks.suggestions` in the configuration is what turns it on
([`config.md`](../../config.md)), and no `tasks.suggestions` means no row, no model call and no event.

Goldens: `suggestions.events.json` (a job's `done`, then the model's `thread_suggested`) and
`agui/suggestions.agui.json` (what a live viewer reads for it).

## Attaching MCP servers

*Built 2026-10-02 ([ADR 0024](../../../architecture/09-architecture-decisions.md), slice 8; the relay of the attached
servers' tools is built too, [`thread-tools-v1.md`](../../thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8), and its calls are
[tool steps](attaching-mcp-servers-4.md#a-relayed-call-is-a-step) below).* A person attaches servers from the
deployment's list (`toolServers` of [`config.md`](../../config/toolservers/every-key-continued.md#toolservers), read with `GET /api/tool-servers`) to a conversation and
detaches them again. Two doors, one event each way:
