# AG-UI binding: The agent's words (11 of 11)

[All parts](../the-agent-s-words.md)

- **The web.** It reads a live frame the moment it arrives and keeps these words as drafts, out of its runtime (an
  unknown assistant message in `RunAgentInput.messages` is a 422); the log's message, in its group, becomes the one
  plain message the runtime reads, and a group it cannot tell whole (a final for a message this connection never saw
  start) is dropped and read again from the last `id:`. See [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#live-text).
