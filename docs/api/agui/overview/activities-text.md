# Live text, forks and attached servers

| Feature | What a client sees | Page |
|---|---|---|
| **Live text** ([ADR 0027](../../../architecture/09-architecture-decisions.md)) | frames of a reply still being written, not in the log, never resume points, merged by message id with the final message; carried by the run response and the connect stream | [live text](../the-agent-s-words/the-agents-words-6.md#live-text) |
| **Fork** ([ADR 0029](../../../architecture/09-architecture-decisions.md)) | `thread_forked` is a run of its own with a `vymalo.fork` activity; every later `STATE_SNAPSHOT` says `thread.forkedFrom`. A fork can be made by the run that sends its first message (`forwardedProps["vymalo.fork"]`, ADR 0042 decisions 8 and 9) | [forks](../forks/forks.md#forks), [with its first message](../forks/a-fork-made-with-its-first-message.md#a-fork-made-with-its-first-message) |
| **MCP servers on a thread** ([ADR 0024](../../../architecture/09-architecture-decisions.md)) | `forwardedProps["vymalo.tools"]` on the run that creates a thread; `tools_attached` and `tools_detached`; a `vymalo.tools` activity and `thread.tools` | [attaching](../suggestions/suggestions-3.md#attaching-mcp-servers) |
