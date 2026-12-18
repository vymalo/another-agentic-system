# Golden event transcripts: Connect streams

This page is part of [Golden event transcripts](../README.md).

## AG-UI streams (continued)

### Connect streams

[`agui/connect-<name>.agui.json`](../agui/) is what the **connect stream** (`GET /agui/threads/{threadId}/connect`,
see [`../agui.md`](../../agui/connect-binding.md#connect-binding)) sent a **viewer**, over real HTTP, in the same frame format:
everything, including the user messages the requester holds already. The consumer's thread id is
`<thread-id>`.

Next: [part 2](connect-streams-2.md).
