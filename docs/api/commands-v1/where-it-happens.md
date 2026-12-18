# Commands: where the expansion happens

Part of [commands (v1)](../commands-v1.md), [the expansion](4-the-expansion.md).

**Where it happens.** In the request, right after the agent reads the inbound message. The expanded text is what the agent works on and stores as the message, with the invocation kept beside it. A replay never expands again, and editing the agent's folder later changes no old run.

**Remote commands.** A command's text may be asked of another party when the message arrives (an MCP server's prompt, say). It receives the trimmed argument text and maps it itself. Its answer gets the same size checks and `(typed)` marking. A party that cannot be asked is `unavailable`, not `invalid params`: asking later may work.
