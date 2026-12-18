# A2A extension: thread tools (v1): As built, part 3

Part 3 of [A2A extension: thread tools (v1): As built](as-built.md).

- **A call the agent drops.** A connection that closes drops the call's future: a guard records the `canceled` end from a
  task of its own. A cancellation notification ends the call the same way. The upstream request is dropped either way (the
  server may run it to the end).
- **Wording.** Beyond the table: a server that does not answer as MCP is "the MCP server '<name>' did not answer as MCP", an
  endpoint that cannot be used "... is not set up for use" (both `failed`). A result over 256 KiB has a text block appended:
  `[the result is longer than 256 KiB and was cut here]`; the step's `output` is the text, cut to 8 KiB with `truncated`.
- **Bounds.** A call is also bounded by the server's `timeoutSecs` plus 5 s, whatever the client does, so the
  `timeoutSecs` of the tool's `_meta` (the server's plus 5) is an upper bound the agent can wait for.
- **No credential** is in a step, an event, a frame, the export, any table of the database or a log line: the tests search
  all of them for the bearer and a header value (`tables_mentioning`), and for the thread token.

Next: [part 4](as-built-4.md).
