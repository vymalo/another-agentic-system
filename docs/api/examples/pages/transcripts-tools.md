# Event transcripts: tools and mentions

Part of [golden event transcripts](../README.md).

| File | Script | Ends in |
|---|---|---|
| `tools-attach.events.json` | `echo hi` on a thread created with one MCP server (`forwardedProps["vymalo.tools"]: ["websearch"]`: `tools_attached` after the `user_message`, by the person); then one `PUT /api/threads/{id}/tools` adds `docs` and drops `websearch` (one event each way), after a `PUT` for a server only the coder may have (422) and one with a bad id (400), which wrote nothing ([ADR 0024](../../../architecture/09-architecture-decisions.md)) | `done` |
| `tools-relay.events.json` | `tool websearch__echo {"text":"rust async"}` on a thread with a server attached, an agent with `thread-tools/v1` and the relay in front of a real MCP server wanting a bearer: `tools_attached`, the relayed call as one step (`agent_step` `start` `running` with `input`, `end` `completed` with `output`, `icon: mcp-server:websearch`, `label: Web search · echo`, id `tool-<call id>`), the artifact, `completed`. Half a second's wait keeps it stable. No credential is in it (the test searches for the bearer) | `done` |

More: [mentions and asked agents](transcripts-mentions.md).
