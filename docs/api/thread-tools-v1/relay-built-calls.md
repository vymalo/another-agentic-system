# Thread tools: the relay as built, calls and wording

Part of [the relay as built](as-built.md).

- **A call the agent drops.** A closed connection drops the call's future and a guard records the `canceled` end from its own task. A cancellation notification ends it the same way. The upstream request is dropped either way (the server may run it to the end).
- **Wording.** A server not answering as MCP is "the MCP server '<name>' did not answer as MCP"; an unusable endpoint "... is not set up for use" (both `failed`). A result over 256 KiB gets `[the result is longer than 256 KiB and was cut here]`; the step's `output` is the text cut to 8 KiB with `truncated`.
- **Bounds.** A call is also bounded by the server's `timeoutSecs` plus 5 s, whatever the client does, so the tool's `_meta` `timeoutSecs` is an upper bound to wait for.
- **No credential** is in a step, event, frame, the export, any table or a log line: tests search all for the bearer, a header value (`tables_mentioning`) and the thread token.

More: [signed servers](relay-built-signing.md).
