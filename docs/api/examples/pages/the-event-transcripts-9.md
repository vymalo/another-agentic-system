# Golden event transcripts: The event transcripts, part 9

Part 9 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `tools-attach.events.json` | `echo hi` on a thread **created with one MCP server attached** (the run's `forwardedProps["vymalo.tools"]: ["websearch"]`: `tools_attached` follows the `user_message` in the creation commit, attributed to the person), finished; then one `PUT /api/threads/{id}/tools` that adds `docs` and drops `websearch` (`tools_attached` and `tools_detached`, one event each way) after a `PUT` that asked for a server only the coder may have (422) and one with an id that is not one (400), neither of which wrote anything ([ADR 0024](../../../architecture/09-architecture-decisions.md)) | `done` |

Next: [part 10](the-event-transcripts-10.md).
